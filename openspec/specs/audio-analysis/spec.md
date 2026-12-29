# audio-analysis Specification

## Purpose

Define how a single analysis pass computes tempo, key, articulation, dynamics and
spectral features from decoded audio, sharing one STFT across all estimators;
how undefined values are represented without imputation; and how the tempo
estimator is validated against retained tag-derived reference data before it
reaches the classifier.

## Requirements

### Requirement: Single shared analysis pass
The system MUST compute all audio features for a track in a single analysis pass over that track's decoded audio, sharing one short-time Fourier transform across all estimators. The pass MUST reuse the decode performed during ingest rather than decoding the file a second time where the two run together. Every track with decodable audio MUST receive a feature record, so that feature coverage is complete by construction.

#### Scenario: Features computed for every track
- **WHEN** the analysis pass completes over a library
- **THEN** every track with decodable audio has exactly one `audio_features` record, regardless of which tags its file carried

#### Scenario: Shared transform
- **WHEN** tempo, key, articulation, dynamics and spectral features are computed for one track
- **THEN** a single STFT is computed and shared by all estimators

#### Scenario: Analysis is resumable and version-gated
- **WHEN** the analysis pass is interrupted and re-run
- **THEN** tracks already analysed at the current analyzer version are skipped, and tracks analysed at an older version are recomputed without requiring a flag

### Requirement: Tempo as ranked candidates
The system MUST produce tempo as an ordered list of candidate hypotheses, each with a BPM value and a strength, rather than a single value. Candidates MUST make octave relationships explicit rather than silently resolving them. The system MUST also produce `beat_confidence`, `tempo_stability` and `onset_rate`.

#### Scenario: Multiple tempo candidates reported
- **WHEN** a track has a pulse that is ambiguous between half and double time
- **THEN** both tempo hypotheses are stored as candidates with their respective strengths, and neither is silently discarded

#### Scenario: Polyrhythmic content
- **WHEN** a track carries simultaneously valid distinct tempos
- **THEN** multiple candidates are stored rather than one being chosen arbitrarily

#### Scenario: Grid-locked content
- **WHEN** a track has a strong, stable, unambiguous pulse
- **THEN** a single dominant candidate is stored with high strength, high `beat_confidence` and high `tempo_stability`

### Requirement: Pulse absence represented without imputation
Tracks with no detectable pulse MUST report a low `beat_confidence` and MUST have an empty tempo candidate list. The system MUST NOT assign a default, fallback, cohort-mean or otherwise fabricated tempo value to a track with no detectable pulse. No constant sentinel value may stand in for an absent tempo anywhere in the feature record or the classifier feature vector.

#### Scenario: Pulseless track
- **WHEN** a track consisting of sustained drone with no rhythmic onsets is analysed
- **THEN** its tempo candidate list is empty and its `beat_confidence` is low

#### Scenario: No sentinel imputation
- **WHEN** the classifier feature vector is constructed for a track with no detectable pulse
- **THEN** the vector contains no constant magic value standing in for tempo, and absence is conveyed through `beat_confidence` instead

#### Scenario: Consumers handle absent tempo
- **WHEN** a tempo filter is applied to a library containing pulseless tracks
- **THEN** pulseless tracks are excluded from tempo-filtered results rather than matching against a fabricated value

### Requirement: Key analysis with confidence
The system MUST compute a per-window chroma representation matched against the 24 major and minor key profiles, producing `key_sequence` (key over time), `key_confidence`, `mode`, and `modulation_count`. A Camelot/Open Key representation MUST be derivable for harmonic mixing. Tracks with no clear tonal centre MUST report low `key_confidence` rather than asserting a key.

#### Scenario: Stable single-key track
- **WHEN** a track remains in one key throughout
- **THEN** `key_sequence` reports that key, `modulation_count` is zero, and `key_confidence` is high

#### Scenario: Modulating track
- **WHEN** a track changes key partway through
- **THEN** `key_sequence` records both keys with their time positions and `modulation_count` reflects the change

#### Scenario: Atonal or percussion-only track
- **WHEN** a percussion-only or noise-based track is analysed
- **THEN** `key_confidence` is low and no key is asserted with high confidence

#### Scenario: Camelot representation
- **WHEN** a track has a confidently detected key
- **THEN** its Camelot/Open Key value is derivable for harmonic mixing

### Requirement: Articulation and dynamics features
The system MUST compute `hpss_ratio` (harmonic versus percussive energy balance), `attack_sharpness`, `lufs`, `crest_factor` and `dynamic_range` for every track. The system MUST compute `decay_time`, the characteristic time for energy to fall after an onset, for every track whose audio contains enough separable events to measure one.

#### Scenario: Percussive track
- **WHEN** a track dominated by sharp drum attacks is analysed
- **THEN** its `hpss_ratio` reflects percussive dominance and its `attack_sharpness` is high

#### Scenario: Sustained track
- **WHEN** a track of sustained tones with no attacks is analysed
- **THEN** its `hpss_ratio` reflects harmonic dominance and its `attack_sharpness` is low

#### Scenario: Reverberant track
- **WHEN** a track whose events ring on well after they are struck is analysed
- **THEN** its `decay_time` is longer than that of a dry track with the same events

#### Scenario: Decay not observable
- **WHEN** a track has too few separable events for a characteristic decay, or its events crowd each other so that no decay completes before the next begins
- **THEN** `decay_time` is undefined rather than being reported as the spacing between events

#### Scenario: Dynamics independent of tags
- **WHEN** loudness and crest factor are computed for an m4a file carrying an `iTunNORM` tag
- **THEN** the values are measured from the audio and the tag value is not consulted

### Requirement: Spectral features
The system MUST compute `spectral_centroid`, `spectral_rolloff`, `spectral_flatness`, `spectral_bandwidth`, `stereo_width` and `low_end_energy` for every track. The system MUST additionally compute `timbre_jitter`, a measure of how much the track's spectral shape changes from moment to moment, which the other spectral summaries average away.

#### Scenario: Spectral features computed
- **WHEN** a track is analysed
- **THEN** all spectral features are stored, with mono files reporting a stereo width of zero rather than null

#### Scenario: Timbral movement measured rather than averaged
- **WHEN** a track holding a steady timbre and a track whose timbre shifts constantly are analysed
- **THEN** the steady track reports a lower `timbre_jitter` than the shifting one

#### Scenario: Silence excluded from timbral movement
- **WHEN** a track contains passages too quiet for their spectral shape to be the music's rather than the noise floor's
- **THEN** those passages do not contribute to `timbre_jitter`

### Requirement: Estimator validation against retained reference data
Before any computed tempo feature is used as a classifier input, the system MUST report tempo estimator agreement against the retained tag-derived reference values. The report MUST include octave-corrected agreement, raw agreement, octave error rate, and a per-label breakdown. The report MUST state that the reference set is provenance-skewed and content-skewed, so that strong agreement is treated as necessary but not sufficient evidence of estimator quality.

#### Scenario: Validation report produced
- **WHEN** the tempo estimator is run against tracks carrying reference BPM values
- **THEN** octave-corrected agreement, raw agreement, octave error rate and a per-label breakdown are reported

#### Scenario: Reference set limitations stated
- **WHEN** the validation report is produced
- **THEN** it states that the reference set contains no m4a files and is weighted toward grid-locked material, and that agreement therefore does not demonstrate correctness on drone or polyrhythmic content

#### Scenario: Weak agreement blocks integration
- **WHEN** octave-corrected agreement on the reference set falls below the documented acceptance threshold
- **THEN** the tempo feature is not integrated into the classifier feature vector, and the feature remains available for search and display only

### Requirement: Intensity over the length of a track
Each track's intensity MUST be given in 60 equal parts, each from 0 to 100. Its shape MUST follow how percussive, bright, fluctuating and busy with onsets each part is, and its loudness against the rest of the track. Its level MUST follow the whole track's onsets, fullness, percussiveness and shown tempo. The scale MUST be the same for every track. The overall intensity MUST be the mean of the parts. It MUST NOT be an input to the classifier.

#### Scenario: A track that builds
- **WHEN** a track starts as quiet held notes and ends with loud drums
- **THEN** its last parts have higher intensity than its first parts

#### Scenario: A passage that gets louder
- **WHEN** the same sound plays quietly in the first half of a track and loudly in the second
- **THEN** the second half has higher intensity than the first

#### Scenario: Held notes against drums at the same loudness
- **WHEN** one track is held notes and another is drums, both at the same level
- **THEN** the held notes have lower intensity than the drums

#### Scenario: Comparable between tracks
- **WHEN** the same audio is analyzed as a track of its own and as part of a library of louder tracks, and shows the same tempo in both
- **THEN** its intensity is the same in both

#### Scenario: Silence
- **WHEN** a part of a track is silent
- **THEN** that part's intensity is 0

#### Scenario: Sparse against full
- **WHEN** two tracks are alike in onsets, percussiveness and tempo, and one is sparse hits with space between them while the other is full
- **THEN** the sparse track has lower overall intensity

### Requirement: Intensity follows the shown tempo
A track's intensity level MUST use the tempo the app shows for it. A faster tempo MUST NOT lower it. A track with no shown tempo MUST be scored without tempo, not as a slow track. A change of the shown tempo MUST change the intensity without analyzing the track again.

#### Scenario: Slow against fast
- **WHEN** two tracks measure the same apart from tempo, one showing 75 BPM and the other 125
- **THEN** the slower one has lower overall intensity

#### Scenario: No tempo
- **WHEN** a track shows no tempo
- **THEN** its overall intensity is higher than if it showed 60 BPM

#### Scenario: BPM corrected
- **WHEN** a track's BPM is changed from 140 to 70
- **THEN** its intensity is lower the next time it is listed, and it is not waiting to be analyzed

### Requirement: Correcting the level keeps the shape
Moving a track to its level MUST keep the order of its parts: a part measured as more intense than another MUST NOT end up less intense. Parts that sound MUST stay above 0, and a raised track MUST keep its differences near the top.

#### Scenario: Ups and downs stay
- **WHEN** a track's graph is moved to a higher or lower level
- **THEN** its peaks and dips are in the same places

#### Scenario: A track lowered a long way
- **WHEN** a track is lowered by more than its quietest sounding part measured
- **THEN** that part is still above 0 and the parts above it still differ from it

### Requirement: Intensity ignores how loud a track is mastered
A track's overall volume MUST NOT change its intensity. The scale MUST leave headroom, so that the most intense tracks are not all at 100.

#### Scenario: Volume does not count
- **WHEN** the same track is analyzed as it is and turned down by 12 dB
- **THEN** both curves are the same, within 3 points in every part

#### Scenario: The most intense tracks
- **WHEN** a library holds several very intense tracks
- **THEN** none of them sits at 100 for most of its length

### Requirement: Intensity added to an analyzed library
Intensity MUST be versioned separately from the other audio features. The analysis pass MUST process a track that has no intensity at the current version, without requiring a flag, and MUST NOT change the track's other features when they are current. Training and classification MUST NOT depend on intensity being present. A client MUST be able to tell that a track has no intensity yet.

#### Scenario: Library analyzed before this change
- **WHEN** analysis runs on a library whose tracks have current features and no intensity
- **THEN** every decodable track gets an intensity, and the stored features are unchanged

#### Scenario: Training before analysis
- **WHEN** a model is trained before any track has an intensity
- **THEN** training runs as before

#### Scenario: Interrupted run
- **WHEN** analysis is interrupted and run again
- **THEN** tracks that already have a current intensity are skipped

### Requirement: Analyze every song again on request
A client MUST be able to request that every song be analyzed again. From then on the analysis pass MUST treat each song whose features or intensity were measured before the request as needing analysis, until it is measured again. Its old results MUST stay in use until then. The request MUST survive a stopped update and a restart.

#### Scenario: Request then update
- **WHEN** every song is analyzed, a re-analysis is requested, and the update runs
- **THEN** every song's features and intensity are measured again

#### Scenario: Stopped partway
- **WHEN** the update is stopped after half the songs are measured again, and runs again later
- **THEN** only the other half are measured

### Requirement: Audio fingerprint
Analysis MUST take an audio fingerprint of each song from its decoded audio, such that two files of the same recording match despite different formats, bitrates, tags or a few seconds of added or trimmed silence at the start. The fingerprint MUST be computed on this computer and MUST NOT be sent anywhere.

#### Scenario: Re-encoded copy
- **WHEN** a song and its 64 kbps AAC re-encode are analyzed
- **THEN** their fingerprints match over the whole song

#### Scenario: Different songs
- **WHEN** two different songs are analyzed
- **THEN** their fingerprints do not match
