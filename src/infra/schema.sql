CREATE TABLE audio_features (
                track_id           INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                analyzer_version   INTEGER NOT NULL,
                analyzed_secs      REAL NOT NULL,
                features           TEXT NOT NULL,  -- JSON: the full AudioFeatures record
                -- Columns duplicated out of the JSON so search can filter on
                -- them in SQL. NULL where the feature is undefined, which is
                -- what excludes a track from a filter rather than matching it
                -- against a substituted value.
                primary_bpm        REAL,
                beat_confidence    REAL NOT NULL,
                tempo_stability    REAL,
                onset_rate         REAL NOT NULL,
                hpss_ratio         REAL NOT NULL,
                attack_sharpness   REAL NOT NULL,
                decay_time         REAL,
                lufs               REAL NOT NULL,
                crest_factor       REAL NOT NULL,
                dynamic_range      REAL NOT NULL,
                key_confidence     REAL NOT NULL,
                camelot            TEXT,
                mode               TEXT,
                modulation_count   INTEGER NOT NULL,
                spectral_centroid  REAL NOT NULL,
                spectral_rolloff   REAL NOT NULL,
                spectral_flatness  REAL NOT NULL,
                spectral_bandwidth REAL NOT NULL,
                stereo_width       REAL NOT NULL,
                low_end_energy     REAL NOT NULL,
                -- Mean frame-to-frame centroid change. Nullable only because a
                -- row written by an older analyzer predates the column; every
                -- row at the current version carries a measured value.
                timbre_jitter      REAL,
                created_at         TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE audit_subset (
                track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                reserved_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE chosen_tempos (
                track_id  INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                bpm       INTEGER NOT NULL CHECK (bpm BETWEEN 30 AND 300),
                chosen_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE embeddings (
                track_id         INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                chunk_index      INTEGER NOT NULL,
                offset_secs      REAL NOT NULL,
                embedding        BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, chunk_index)
            );

CREATE TABLE fingerprints (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- Chromaprint items, little-endian u32s.
                fingerprint      BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL
            );

CREATE TABLE home (
                id        INTEGER PRIMARY KEY CHECK(id = 1),
                kind      TEXT NOT NULL,
                location  TEXT NOT NULL,  -- JSON, shaped by kind
                chosen_at TEXT NOT NULL DEFAULT (datetime('now'))
            , read_at TEXT, read_new INTEGER, read_retagged INTEGER, read_removed INTEGER);

CREATE TABLE ignored_genres (
                token_key  TEXT PRIMARY KEY,
                token      TEXT NOT NULL,
                ignored_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE intensity_curves (
                track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                version    INTEGER NOT NULL,
                curve      TEXT NOT NULL,  -- JSON: the parts in order, each 0 to 100
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            , percussive REAL, onsets REAL, crest_factor REAL);

CREATE TABLE "label_events" (
                id       INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label    TEXT NOT NULL,
                fit      INTEGER CHECK(fit BETWEEN 1 AND 5),
                source   TEXT NOT NULL CHECK(source IN ('seed', 'user', 'migration', 'sync')),
                at       TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE "label_readiness" (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                ready       INTEGER NOT NULL,
                verdict     TEXT NOT NULL,  -- JSON: ReadinessVerdict
                curve       TEXT,           -- JSON: LearningCurve, when measured
                measured_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(model_id, label)
            );

CREATE TABLE label_scores (
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                score       REAL NOT NULL,
                provisional INTEGER NOT NULL DEFAULT 0,
                scored_at   TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, label, model_id)
            );

CREATE TABLE match_checked (
                track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE
            );

CREATE TABLE measured_tempo (
                track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- NULL when the grade is 'none'.
                bpm      REAL,
                grade    TEXT NOT NULL CHECK (grade IN ('sure', 'estimate', 'none')),
                version  INTEGER NOT NULL
            );

CREATE TABLE models (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                label_map   TEXT NOT NULL,  -- JSON
                weights     BLOB NOT NULL,
                trained_at  TEXT NOT NULL DEFAULT (datetime('now'))
            , analyzer_version INTEGER, feature_stats TEXT, thresholds TEXT, feature_layout TEXT, trained_as_of TEXT, quick INTEGER NOT NULL DEFAULT 0);

CREATE TABLE muq_track_embeddings (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                embedding    BLOB NOT NULL,
                window_count INTEGER NOT NULL,
                muq_version  INTEGER NOT NULL,
                created_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE pending_genre_writes (
                track_id  INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                problem   TEXT,
                queued_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE playlist_members (
                home_playlist_id TEXT NOT NULL,
                home_track_id    TEXT NOT NULL,
                PRIMARY KEY (home_playlist_id, home_track_id)
            );

CREATE TABLE playlist_reviews (
                home_playlist_id TEXT PRIMARY KEY,
                choice           TEXT NOT NULL CHECK(choice IN ('tag', 'set', 'ignored')),
                reviewed_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE reanalysis_requests (
                kind         TEXT PRIMARY KEY CHECK (kind IN ('analysis', 'listening')),
                requested_at TEXT NOT NULL
            );

CREATE TABLE retired_tags (
                name       TEXT PRIMARY KEY COLLATE NOCASE,
                retired_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE set_folders (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                name        TEXT NOT NULL,
                parent_id   INTEGER REFERENCES set_folders(id) ON DELETE SET NULL,
                is_expanded INTEGER NOT NULL DEFAULT 0
            );

CREATE TABLE set_sections (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                name     TEXT NOT NULL,
                PRIMARY KEY (set_id, position)
            );

CREATE TABLE set_songs (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                section  INTEGER NOT NULL,
                position INTEGER NOT NULL,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (set_id, section, position),
                UNIQUE (set_id, track_id)
            );

CREATE TABLE sets (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            , folder_id INTEGER REFERENCES set_folders(id) ON DELETE SET NULL, updated_at TEXT);

CREATE TABLE sound_tag_members (
                term     TEXT NOT NULL REFERENCES sound_tags(term) ON DELETE CASCADE,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (term, track_id)
            );

CREATE TABLE sound_tag_switches (
                term     TEXT NOT NULL,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                is_on    INTEGER NOT NULL, switched_at TEXT,
                PRIMARY KEY (term, track_id)
            );

CREATE TABLE sound_tags (
                term     TEXT PRIMARY KEY,
                saved_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE sound_term_embeddings (
                term      TEXT PRIMARY KEY,
                version   INTEGER NOT NULL,
                embedding BLOB NOT NULL
            );

CREATE TABLE tempo_check (
                id         INTEGER PRIMARY KEY CHECK (id = 1),
                songs      INTEGER NOT NULL,
                agreeing   INTEGER NOT NULL,
                version    INTEGER NOT NULL,
                checked_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE tempo_reference (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- `TBPM` and friends, as imported into `tracks.bpm`. Written as
                -- a rounded integer in this library, so an agreement tolerance
                -- against it must allow at least ±0.5 BPM before any estimator
                -- error is counted.
                tag_bpm      REAL,
                -- Traktor's beatgrid tempo, a full f32 and therefore the
                -- stronger reference of the two.
                traktor_bpm  REAL,
                updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE track_embeddings (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                mean_embedding   BLOB NOT NULL,
                homogeneity      REAL,
                chunk_count      INTEGER NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE track_labels (
                track_id   INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label      TEXT NOT NULL,
                provenance TEXT NOT NULL CHECK(provenance IN ('original', 'suggested', 'assigned')),
                fit        INTEGER CHECK(fit BETWEEN 1 AND 5),
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, label)
            );

CREATE TABLE tracks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                path        TEXT NOT NULL UNIQUE,
                title       TEXT,
                artist      TEXT,
                album       TEXT,
                genre       TEXT,
                bpm         REAL,
                key         TEXT,
                rating      INTEGER,
                custom_tags TEXT,  -- JSON
                color_label TEXT,
                play_count  INTEGER,
                duration_secs REAL,
                file_hash   TEXT,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
            , album_artist TEXT, composer TEXT, year INTEGER, track_number INTEGER, disc_number INTEGER, home_track_id TEXT, present_in_home INTEGER NOT NULL DEFAULT 1, hidden_at TEXT);

CREATE TABLE training_playlists (
                label            TEXT PRIMARY KEY,
                home_playlist_id TEXT NOT NULL UNIQUE,
                orphaned         INTEGER NOT NULL DEFAULT 0,
                linked_at        TEXT NOT NULL DEFAULT (datetime('now'))
            , joined_at_last_read INTEGER NOT NULL DEFAULT 0);

CREATE TABLE unclear_matches (
                hidden_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                new_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (hidden_id, new_id)
            );

CREATE TABLE waiting_changes (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                change         TEXT NOT NULL,  -- JSON: HomeChange
                problem        TEXT,           -- why it could not be written, if tried
                partly_written INTEGER NOT NULL DEFAULT 0,
                queued_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );

CREATE TABLE written_bpms (
                track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                bpm        REAL NOT NULL,
                written_at TEXT NOT NULL DEFAULT (datetime('now'))
            , is_estimate INTEGER NOT NULL DEFAULT 0);

CREATE INDEX idx_audio_features_bpm
                ON audio_features(primary_bpm) WHERE primary_bpm IS NOT NULL;

CREATE INDEX idx_audio_features_camelot
                ON audio_features(camelot) WHERE camelot IS NOT NULL;

CREATE INDEX idx_label_events_pair
                ON label_events(track_id, label, at);

CREATE UNIQUE INDEX idx_tracks_home_track_id ON tracks(home_track_id);
