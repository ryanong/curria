//! Semantic search: rank the library against a natural-language query.

use anyhow::{Result, bail};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::catalog::{CatalogRepository, Label, LabelRepository, Track, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::embedding::text_encoder::{TextEncoder, UnreadableWords};
use crate::features::AudioFeatures;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::search::query::{ParsedQuery, Unwanted};
use crate::search::ranking::{
    Similarity, UnwantedSounds, WantedTag, best_section_similarities, rank_by_least_unwanted,
    rank_by_similarity, whole_track_similarities,
};
use crate::search::{RankMode, SearchFilters, SearchResult};
use crate::song_tempo::TempoRepository;
use crate::sound_tags::membership::SoundTags;

/// One ranked match, with what a client needs to show it.
#[derive(Debug)]
pub struct SearchHit {
    pub result: SearchResult,
    /// The track's computed features, when it has been analysed.
    pub computed: Option<AudioFeatures>,
    /// Every label the track belongs to, fully or partly.
    pub labels: Vec<Label>,
    /// Mean pairwise similarity between the track's chunks; `None` where
    /// undefined.
    pub homogeneity: Option<f32>,
    /// The saved sound tags the track has.
    pub sound_tags: Vec<String>,
}

/// What a search found.
#[derive(Debug)]
pub enum SearchOutcome {
    /// No stored embeddings survived the filters for this ranking mode.
    NoEmbeddings,
    /// The listening model cannot read the words, so no song was ranked.
    UnreadableWords,
    Ranked(Vec<SearchHit>),
}

/// What a search found, and how its query was read.
#[derive(Debug)]
pub struct SearchReport {
    /// How each unwanted term in the query was read.
    pub unwanted: Vec<Unwanted>,
    /// The songs an unwanted tag or sound tag leaves out, for name matches.
    pub unwanted_tracks: HashSet<TrackId>,
    pub outcome: SearchOutcome,
}

pub struct SearchLibrary<'a> {
    db: &'a Db,
}

impl<'a> SearchLibrary<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// The top `limit` tracks matching `filters`, ranked against `query`.
    ///
    /// Computed features are used for filtering whatever their version:
    /// search does not gate on version the way training does, since a stale
    /// feature is still a measurement.
    pub fn run(
        &self,
        query: &str,
        limit: usize,
        filters: &SearchFilters,
        mode: RankMode,
    ) -> Result<SearchReport> {
        let text_encoder = TextEncoder::load()?;
        let encode = |text: &str| text_encoder.encode_text(text);
        self.run_with_encoding(&encode, query, limit, filters, mode)
    }

    /// As [`run`](Self::run), with text encoded by `encode`.
    pub fn run_with_encoding(
        &self,
        encode: &dyn Fn(&str) -> Result<Vec<f32>>,
        query: &str,
        limit: usize,
        filters: &SearchFilters,
        mode: RankMode,
    ) -> Result<SearchReport> {
        let query = ParsedQuery::parse(query);
        let unwanted = query.interpret_unwanted(
            &self.labels().labels_in_creation_order()?,
            &self.sound_tags().saved()?,
        );
        let sounds = unwanted_sounds(&unwanted);
        let only_unwanted = query.wanted.is_empty() && !unwanted.is_empty();
        if only_unwanted && sounds.is_empty() {
            bail!("Describe the sound you want as well: an unwanted tag only excludes tracks.");
        }

        let mut computed = self.computed_features()?;
        let unwanted_tracks = self.tracks_with_unwanted_tags(&unwanted)?;
        let candidates = self.candidates(filters, &unwanted_tracks, &computed)?;
        let rank = || -> Result<Vec<SearchResult>> {
            let unwanted_sounds = self.unwanted_similarities(encode, &sounds)?;
            if only_unwanted {
                return Ok(rank_by_least_unwanted(&unwanted_sounds, &candidates, limit));
            }
            let wanted = self.similarities(&encode(&query.wanted)?, mode)?;
            let wanted_tag = self.wanted_tag(&query)?;
            Ok(rank_by_similarity(
                &wanted,
                &unwanted_sounds,
                &wanted_tag,
                &candidates,
                limit,
            ))
        };

        let outcome = match rank() {
            Ok(results) if results.is_empty() && limit > 0 => SearchOutcome::NoEmbeddings,
            Ok(results) => SearchOutcome::Ranked(self.hits(results, &mut computed)?),
            Err(error) if error.is::<UnreadableWords>() => SearchOutcome::UnreadableWords,
            Err(error) => return Err(error),
        };
        Ok(SearchReport {
            unwanted,
            unwanted_tracks,
            outcome,
        })
    }

    fn sound_tags(&self) -> SoundTags<'_> {
        SoundTags::new(self.db)
    }

    fn catalog(&self) -> CatalogRepository<'_> {
        CatalogRepository::new(self.db.conn())
    }

    fn labels(&self) -> LabelRepository<'_> {
        LabelRepository::new(self.db.conn())
    }

    fn embeddings(&self) -> EmbeddingRepository<'_> {
        EmbeddingRepository::new(self.db.conn())
    }

    fn computed_features(&self) -> Result<HashMap<TrackId, AudioFeatures>> {
        Ok(FeatureRepository::new(self.db.conn())
            .all()?
            .into_iter()
            .map(|(id, _version, features)| (id, features))
            .collect())
    }

    /// The shown tracks that pass the filters and hold no unwanted tag.
    fn candidates(
        &self,
        filters: &SearchFilters,
        excluded: &HashSet<TrackId>,
        computed: &HashMap<TrackId, AudioFeatures>,
    ) -> Result<Vec<Track>> {
        let tracks = match &filters.label {
            Some(label) => self.tracks_with_tag(label)?,
            None => self.catalog().shown_tracks()?,
        };
        let chosen_bpms = TempoRepository::new(self.db.conn()).chosen()?;
        Ok(tracks
            .into_iter()
            .filter(|track| !excluded.contains(&track.id()))
            .filter(|track| {
                let id = track.id();
                filters.matches(track, computed.get(&id), chosen_bpms.get(&id).copied())
            })
            .collect())
    }

    /// The shown tracks in a saved sound tag named `tag`, or else those that
    /// belong to the personal tag `tag`.
    fn tracks_with_tag(&self, tag: &str) -> Result<Vec<Track>> {
        let Some(term) = self.sound_tags().saved_named(tag)? else {
            return self.catalog().tracks_with_label(tag);
        };
        let members = self.sound_tags().members(&term)?;
        let mut tracks = self.catalog().shown_tracks()?;
        tracks.retain(|track| members.contains(&track.id()));
        Ok(tracks)
    }

    /// Only a positive fit excludes a track: a suggestion is a guess, and a
    /// guess should not hide it.
    fn tracks_with_unwanted_tags(&self, unwanted: &[Unwanted]) -> Result<HashSet<TrackId>> {
        let mut excluded = HashSet::new();
        for term in unwanted {
            match term {
                Unwanted::Tag(name) => excluded.extend(self.labels().positive_tracks(name)?),
                Unwanted::SoundTag(term) => excluded.extend(self.sound_tags().members(term)?),
                Unwanted::Sound(_) => {}
            }
        }
        Ok(excluded)
    }

    /// The tracks of the personal or saved sound tag the wanted words name.
    /// A suggestion nobody has rated is a guess, so it does not count.
    fn wanted_tag(&self, query: &ParsedQuery) -> Result<WantedTag> {
        let mut wanted = WantedTag::default();
        for name in query.wanted_tag_names(&self.labels().labels_in_creation_order()?) {
            wanted.fully.extend(self.labels().positive_tracks(name)?);
            wanted.partly.extend(self.labels().partly_tracks(name)?);
        }
        for term in query.wanted_tag_names(&self.sound_tags().saved()?) {
            wanted.fully.extend(self.sound_tags().members(term)?);
        }
        Ok(wanted)
    }

    /// The whole library's similarities to the wanted words.
    fn similarities(&self, text_embedding: &[f32], mode: RankMode) -> Result<Vec<Similarity>> {
        Ok(match mode {
            // Track-level means only: no per-chunk rows are read.
            RankMode::MeanPool => {
                whole_track_similarities(text_embedding, &self.embeddings().all_mean_embeddings()?)
            }
            RankMode::MaxPool => best_section_similarities(
                text_embedding,
                &self.embeddings().all_chunk_embeddings()?,
            ),
        })
    }

    /// Unwanted sounds are judged on the whole track in either ranking mode:
    /// one section without vocals does not make a track free of them.
    fn unwanted_similarities(
        &self,
        encode: &dyn Fn(&str) -> Result<Vec<f32>>,
        sounds: &[&str],
    ) -> Result<UnwantedSounds> {
        if sounds.is_empty() {
            return Ok(UnwantedSounds::default());
        }
        let means = self.embeddings().all_mean_embeddings()?;
        let similarities = sounds
            .iter()
            .map(|sound| Ok(whole_track_similarities(&encode(sound)?, &means)))
            .collect::<Result<Vec<_>>>()?;
        Ok(UnwantedSounds::from_similarities(&similarities))
    }

    /// Each saved sound tag with its songs.
    fn sound_tag_members(&self) -> Result<Vec<(String, BTreeSet<TrackId>)>> {
        let sound_tags = self.sound_tags();
        sound_tags
            .saved()?
            .into_iter()
            .map(|term| Ok((term.clone(), sound_tags.members(&term)?)))
            .collect()
    }

    fn hits(
        &self,
        results: Vec<SearchResult>,
        computed: &mut HashMap<TrackId, AudioFeatures>,
    ) -> Result<Vec<SearchHit>> {
        let sound_tag_members = self.sound_tag_members()?;
        results
            .into_iter()
            .map(|result| {
                let id = result.track.id();
                Ok(SearchHit {
                    sound_tags: sound_tag_members
                        .iter()
                        .filter(|(_, members)| members.contains(&id))
                        .map(|(term, _)| term.clone())
                        .collect(),
                    labels: belonging_labels(&self.labels(), id)?,
                    homogeneity: self
                        .embeddings()
                        .info(id)?
                        .and_then(|info| info.homogeneity),
                    computed: computed.remove(&id),
                    result,
                })
            })
            .collect()
    }
}

fn unwanted_sounds(unwanted: &[Unwanted]) -> Vec<&str> {
    unwanted
        .iter()
        .filter_map(|term| match term {
            Unwanted::Sound(sound) => Some(sound.as_str()),
            Unwanted::Tag(_) | Unwanted::SoundTag(_) => None,
        })
        .collect()
}

/// The labels a track belongs to: fits of 3 or more and unrated suggestions,
/// never a label the user judged it not to fit.
fn belonging_labels(labels: &LabelRepository, id: TrackId) -> Result<Vec<Label>> {
    Ok(labels
        .labels_for(id)?
        .into_iter()
        .filter(Label::belongs)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Fit, TrackMetadata};
    use crate::embedding::VERSION;
    use crate::embedding::repository::{ChunkEmbedding, TrackEmbedding};
    use crate::features::TempoCandidate;
    use crate::library::Library;

    /// Tiny embeddings whose axes are: piano, vocals, drums, anything else.
    fn encode(text: &str) -> Result<Vec<f32>> {
        Ok(match text {
            "piano" => vec![1.0, 0.0, 0.0, 0.0],
            "vocals" => vec![0.0, 1.0, 0.0, 0.0],
            "drums" => vec![0.0, 0.0, 1.0, 0.0],
            "ピアノ" => {
                return Err(UnreadableWords {
                    text: text.to_string(),
                }
                .into());
            }
            _ => panic!("unexpected text {text:?}"),
        })
    }

    fn add_track(library: &Library, name: &str, sections: &[[f32; 4]]) -> TrackId {
        let metadata = TrackMetadata {
            path: format!("/music/{name}.mp3"),
            ..Default::default()
        };
        let id = library.catalog().upsert_track(&metadata).unwrap();
        let chunks = sections
            .iter()
            .enumerate()
            .map(|(index, section)| ChunkEmbedding {
                chunk_index: index,
                offset_secs: index as f64 * 60.0,
                embedding: section.to_vec(),
                tagging: Vec::new(),
            })
            .collect();
        library
            .embeddings()
            .write(id, &TrackEmbedding::from_chunks(chunks), VERSION)
            .unwrap();
        id
    }

    fn search_in(
        library: &Library,
        query: &str,
        filters: &SearchFilters,
        mode: RankMode,
    ) -> SearchReport {
        library
            .search()
            .run_with_encoding(&encode, query, 10, filters, mode)
            .unwrap()
    }

    fn search(library: &Library, query: &str) -> SearchReport {
        search_in(
            library,
            query,
            &SearchFilters::default(),
            RankMode::MeanPool,
        )
    }

    fn results(report: SearchReport) -> Vec<(TrackId, Option<f32>)> {
        match report.outcome {
            SearchOutcome::Ranked(hits) => hits
                .iter()
                .map(|hit| (hit.result.track.id(), hit.result.score))
                .collect(),
            SearchOutcome::NoEmbeddings | SearchOutcome::UnreadableWords => Vec::new(),
        }
    }

    fn ids(report: SearchReport) -> Vec<TrackId> {
        results(report).into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn words_the_model_cannot_read_rank_no_song() {
        let library = Library::in_memory().unwrap();
        add_track(&library, "piano", &[[1.0, 0.0, 0.0, 0.0]]);

        let report = search(&library, "ピアノ");

        assert!(matches!(report.outcome, SearchOutcome::UnreadableWords));
    }

    #[test]
    fn a_song_missing_from_the_home_is_not_found() {
        let library = Library::in_memory().unwrap();
        let shown = add_track(&library, "shown", &[[1.0, 0.0, 0.0, 0.0]]);
        add_track(&library, "missing", &[[1.0, 0.0, 0.0, 0.0]]);
        library
            .catalog()
            .mark_absent_except(&[shown].into())
            .unwrap();

        assert_eq!(ids(search(&library, "piano")), vec![shown]);
    }

    #[test]
    fn an_unwanted_sound_ranks_an_equal_match_lower_without_removing_it() {
        let library = Library::in_memory().unwrap();
        let vocal = add_track(&library, "vocal", &[[0.6, 0.8, 0.0, 0.0]]);
        let instrumental = add_track(&library, "instrumental", &[[0.6, 0.0, 0.0, 0.8]]);
        add_track(&library, "other", &[[0.0, 0.0, 0.0, 1.0]]);

        let ranked = ids(search(&library, "piano -vocals"));

        assert_eq!(ranked[0], instrumental);
        assert!(ranked.contains(&vocal));
    }

    #[test]
    fn the_shown_score_is_the_similarity_to_the_wanted_words() {
        let library = Library::in_memory().unwrap();
        add_track(&library, "vocal", &[[0.6, 0.8, 0.0, 0.0]]);

        assert_eq!(
            results(search(&library, "piano -vocals")),
            results(search(&library, "piano"))
        );
    }

    #[test]
    fn a_track_is_judged_by_the_unwanted_sound_it_resembles_most() {
        let library = Library::in_memory().unwrap();
        let one_strongly = add_track(&library, "one strongly", &[[0.6, 0.8, 0.0, 0.0]]);
        let both_slightly = add_track(&library, "both slightly", &[[0.6, 0.5, 0.5, 0.374]]);
        add_track(&library, "drums", &[[0.0, 0.0, 1.0, 0.0]]);
        add_track(&library, "other", &[[0.0, 0.0, 0.0, 1.0]]);

        let ranked = ids(search(&library, "piano -vocals -drums"));

        assert_eq!(ranked[..2], [both_slightly, one_strongly]);
    }

    #[test]
    fn a_filter_does_not_change_the_order_of_the_tracks_it_keeps() {
        let library = Library::in_memory().unwrap();
        let vocal_match = add_track(&library, "vocal match", &[[0.62, 0.7, 0.0, 0.354]]);
        let instrumental_match = add_track(&library, "instrumental match", &[[0.6, 0.0, 0.0, 0.8]]);
        add_track(&library, "vocal", &[[0.0, 1.0, 0.0, 0.0]]);
        add_track(&library, "other", &[[0.1, 0.0, 0.0, 0.995]]);
        for id in [vocal_match, instrumental_match] {
            library.labels().assign(id, "KEPT", Fit::ASSIGNED).unwrap();
        }
        let filters = SearchFilters {
            label: Some("KEPT".into()),
            ..Default::default()
        };

        let filtered = ids(search_in(
            &library,
            "piano -vocals",
            &filters,
            RankMode::MeanPool,
        ));
        let mut unfiltered = ids(search(&library, "piano -vocals"));
        unfiltered.retain(|id| filtered.contains(id));

        assert_eq!(filtered, [instrumental_match, vocal_match]);
        assert_eq!(unfiltered, filtered);
    }

    #[test]
    fn section_search_judges_unwanted_sounds_on_the_whole_track() {
        let library = Library::in_memory().unwrap();
        let mostly_vocal = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
        ];
        let instrumental = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mostly_vocal = add_track(&library, "mostly vocal", &mostly_vocal);
        let instrumental = add_track(&library, "instrumental", &instrumental);

        let report = search_in(
            &library,
            "piano -vocals",
            &SearchFilters::default(),
            RankMode::MaxPool,
        );

        assert_eq!(
            results(report),
            [(instrumental, Some(1.0)), (mostly_vocal, Some(1.0))]
        );
    }

    #[test]
    fn only_unwanted_sounds_rank_the_least_similar_first_without_a_score() {
        let library = Library::in_memory().unwrap();
        let vocal = add_track(&library, "vocal", &[[0.0, 1.0, 0.0, 0.0]]);
        let instrumental = add_track(&library, "instrumental", &[[1.0, 0.0, 0.0, 0.0]]);

        let ranked = results(search(&library, "-vocals"));

        assert_eq!(ranked, [(instrumental, None), (vocal, None)]);
    }

    #[test]
    fn songs_with_the_searched_tag_come_before_songs_that_sound_more_like_its_name() {
        let library = Library::in_memory().unwrap();
        let untagged = add_track(&library, "untagged", &[[1.0, 0.0, 0.0, 0.0]]);
        let partly = add_track(&library, "partly", &[[0.8, 0.0, 0.0, 0.6]]);
        let less_alike = add_track(&library, "less alike", &[[0.0, 0.0, 0.0, 1.0]]);
        let more_alike = add_track(&library, "more alike", &[[0.6, 0.0, 0.0, 0.8]]);
        for (id, fit) in [(partly, 3), (less_alike, 5), (more_alike, 4)] {
            library
                .labels()
                .assign(id, "PIANO", Fit::new(fit).unwrap())
                .unwrap();
        }

        let ranked = ids(search(&library, "piano"));

        assert_eq!(ranked, [more_alike, less_alike, partly, untagged]);
    }

    #[test]
    fn a_rejected_or_suggested_tag_does_not_bring_a_song_forward() {
        let library = Library::in_memory().unwrap();
        let untagged = add_track(&library, "untagged", &[[1.0, 0.0, 0.0, 0.0]]);
        let suggested = add_track(&library, "suggested", &[[0.8, 0.0, 0.0, 0.6]]);
        let rejected = add_track(&library, "rejected", &[[0.6, 0.0, 0.0, 0.8]]);
        library.labels().suggest(suggested, "PIANO").unwrap();
        library
            .labels()
            .assign(rejected, "PIANO", Fit::new(1).unwrap())
            .unwrap();

        let ranked = ids(search(&library, "piano"));

        assert_eq!(ranked, [untagged, suggested, rejected]);
    }

    #[test]
    fn songs_switched_on_for_the_searched_sound_tag_come_first() {
        let library = Library::in_memory().unwrap();
        library
            .sound_tags()
            .cache_term_embeddings(&|text| {
                Ok(match text {
                    "piano" => vec![1.0, 0.0, 0.0, 0.0],
                    _ => vec![0.0, 1.0, 0.0, 0.0],
                })
            })
            .unwrap();
        let switched_off = add_track(&library, "switched off", &[[1.0, 0.0, 0.0, 0.0]]);
        let switched_on = add_track(&library, "switched on", &[[0.0, 0.0, 0.0, 1.0]]);
        library.sound_tags().save("piano").unwrap();
        library
            .sound_tags()
            .switch("piano", switched_off, false)
            .unwrap();
        library
            .sound_tags()
            .switch("piano", switched_on, true)
            .unwrap();

        let ranked = ids(search(&library, "piano"));

        assert_eq!(ranked, [switched_on, switched_off]);
    }

    #[test]
    fn an_unwanted_tag_excludes_only_tracks_the_user_placed_in_it() {
        let library = Library::in_memory().unwrap();
        let [perfect, belongs, partly, suggested] = ["perfect", "belongs", "partly", "suggested"]
            .map(|name| add_track(&library, name, &[[1.0, 0.0, 0.0, 0.0]]));
        library
            .labels()
            .assign(perfect, "STILL", Fit::new(5).unwrap())
            .unwrap();
        library
            .labels()
            .assign(belongs, "STILL", Fit::new(4).unwrap())
            .unwrap();
        library
            .labels()
            .assign(partly, "STILL", Fit::new(3).unwrap())
            .unwrap();
        library.labels().suggest(suggested, "STILL").unwrap();

        assert_eq!(ids(search(&library, "piano -still")), [partly, suggested]);
    }

    #[test]
    fn the_report_names_the_songs_an_unwanted_tag_leaves_out() {
        let library = Library::in_memory().unwrap();
        let [belongs, partly] =
            ["belongs", "partly"].map(|name| add_track(&library, name, &[[0.0, 0.0, 1.0, 0.0]]));
        library
            .labels()
            .assign(belongs, "STILL", Fit::new(4).unwrap())
            .unwrap();
        library
            .labels()
            .assign(partly, "STILL", Fit::new(3).unwrap())
            .unwrap();

        let report = search(&library, "drums -STILL");

        assert_eq!(report.unwanted_tracks, HashSet::from([belongs]));
    }

    #[test]
    fn a_bpm_filter_uses_the_tempo_the_user_set() {
        let library = Library::in_memory().unwrap();
        let corrected = add_track(&library, "corrected", &[[1.0, 0.0, 0.0, 0.0]]);
        let mut measured: AudioFeatures =
            serde_json::from_str(include_str!("../../tests/fixtures/tone.mp3.features.json"))
                .unwrap();
        measured.beat_confidence = 0.9;
        measured.tempo_candidates = vec![TempoCandidate {
            bpm: 142.0,
            strength: 1.0,
            octave_of_primary: None,
        }];
        library
            .features()
            .upsert(corrected, &measured, crate::features::VERSION)
            .unwrap();
        library.choose_tempo().set(corrected, 71).unwrap();
        let found_between = |min, max| {
            let filters = SearchFilters {
                bpm_min: Some(min),
                bpm_max: Some(max),
                ..Default::default()
            };
            ids(search_in(&library, "piano", &filters, RankMode::MeanPool))
        };

        assert_eq!(found_between(65.0, 75.0), [corrected]);
        assert_eq!(found_between(135.0, 150.0), []);
    }

    #[test]
    fn only_unwanted_tags_ask_for_a_description() {
        let library = Library::in_memory().unwrap();
        let track = add_track(&library, "still", &[[1.0, 0.0, 0.0, 0.0]]);
        library
            .labels()
            .assign(track, "STILL", Fit::ASSIGNED)
            .unwrap();

        let error = library
            .search()
            .run_with_encoding(
                &encode,
                "-STILL",
                10,
                &SearchFilters::default(),
                RankMode::MeanPool,
            )
            .unwrap_err();

        assert!(
            error.to_string().contains("Describe the sound you want"),
            "{error}"
        );
    }

    #[test]
    fn a_query_without_unwanted_terms_ranks_and_scores_by_plain_similarity() {
        let library = Library::in_memory().unwrap();
        let weak = add_track(&library, "weak", &[[0.6, 0.8, 0.0, 0.0]]);
        let strong = add_track(&library, "strong", &[[0.8, 0.6, 0.0, 0.0]]);

        for mode in [RankMode::MeanPool, RankMode::MaxPool] {
            let ranked = results(search_in(
                &library,
                "piano",
                &SearchFilters::default(),
                mode,
            ));
            let order: Vec<_> = ranked.iter().map(|(id, _)| *id).collect();
            let scores: Vec<_> = ranked.iter().map(|(_, score)| score.unwrap()).collect();

            assert_eq!(order, [strong, weak], "{mode:?}");
            assert!(
                (scores[0] - 0.8).abs() < 1e-6 && (scores[1] - 0.6).abs() < 1e-6,
                "{scores:?}"
            );
        }
    }

    #[test]
    fn the_report_says_how_each_unwanted_term_was_read() {
        let library = Library::in_memory().unwrap();
        let track = add_track(&library, "still", &[[1.0, 0.0, 0.0, 0.0]]);
        library
            .labels()
            .assign(track, "STILL", Fit::ASSIGNED)
            .unwrap();

        let report = search(&library, "piano -vocals -still");

        assert_eq!(
            report.unwanted,
            [
                Unwanted::Sound("vocals".into()),
                Unwanted::Tag("STILL".into())
            ]
        );
    }
}
