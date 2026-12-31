# curria

## Layout
- `src/`: the `curria` library. `curria-gui/`: the GPUI app (gpui_kit).
- There is no command-line client: build features in the library and the GUI.
- Feature changes (anything the user can see or do) go through OpenSpec (`openspec/changes/`). Backend-only work such as performance, refactors and build settings does not need one. Tick a task only when it is fully done.

## Building and testing
- Each home kind is a Cargo feature: `playlist-files`, `rekordbox`, `traktor`, `apple-music`.
- Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`.
- Gate tests that need a feature with `#![cfg(feature = "...")]`.
- Tests that write to Music are `#[ignore]`.
- Don't copy the codebase to build or test elsewhere: the build cache in `target/` is too big to copy (over 60 GB). Work in this checkout.

## Seeing the GUI
- `cargo run -p curria-gui --example screenshot -- LIBRARY.db OUT.png [WIDTH HEIGHT] [WORDS]` draws the window offscreen.
- Run it on a copy of `~/.curria/library.db`, because it may write to the library.
- WORDS open screens: `tags` (with `ignored`, its ignored genres unfolded), `rename` and `delete` (of the first tag), `tag`, `suggestions` (or `suggestions=TAG`), `soundtag` (the first sound tag), `soundsuggestions` (its Suggestions), `set`, `whole` (Whole library beside the set), `before` (Before this song), `choices` (the menu of what to list beside a set), `intensity=LEVEL` (1 to 10; selects a song and narrows its suggestions), `filter=NAME` (the open menu of a filter: `Key`, `BPM`, `Intensity`, `Length`, `Tags` or `More`), `key=8A` or `key=blends`, `bpm=95-105` or `bpm=close`, `length=under4`, `4to7` or `over7`, `personal=TAG`, `sound=TAG` and `notinset` (set filters, in the Library or with `set`), `sort=COLUMN` (sorts the songs beside a set: `Title`, `Intensity`, `BPM` or `Key`), `new`, `import`, `sounds` (the page for a new sound tag), `describe=PHRASE` (then lists its songs, or says why not; use with `sounds` or `importsounds`), `keepline` (then makes the sound tag), `nearmisses` (then its Suggestions), `adjust` (the line of the open sound tag; use with `soundtag` or `keepline`), `line=N` (then puts the line below the Nth song), `importsounds` (the last step of `import`), `sources`, `settings`, `hidden` (the hidden songs), `select`, `models`, `modelfail` (a made-up model download), `folder=NAME`, `artist=NAME`, `album=TITLE`, `tempo` (setting the selected song's tempo; use with `select` or `new`), `tempo=TYPED` (types it and presses Return), `original` (then takes it back), `play` (plays the first song without a sound), `playopen` (plays a song in the open set, or with `new` the open new song), `keys=musical` or `keys=both` (how song keys are written), `down=POINTS` (scrolls the middle of the window), `silent` (the volume at nothing), `outputs` (the player's menu of outputs; use with `play`), `find=WORDS`, `search=QUERY` and `scope=name|feel` (the box itself stays empty).
- Check layouts at the smallest window, 960×600, as well as the default size.
- Shell scripts cannot resize or capture real windows on this Mac.

## Product rules
- The UI never names 5Rhythms. Playlists are "sets". Tags are personal tags (user-made, trained) or sound tags (user-made from a phrase, untrained; only the user moves their line).
- Duplicate songs are expected. Account for them; don't clean them up.
- Nothing is written to the user's DJ app or to Music without asking. Apple Music reads use the iTunesLibrary framework; writes use JavaScript for Automation through osascript.

## Gotchas
- Song length is `track.source.duration_secs`.
- Schema: `src/infra/schema.sql` is the current schema; new libraries are built from it. A migration is one file in `src/infra/migrations/`, registered in `mod.rs` in version order; then run `UPDATE_SCHEMA=1 cargo test --lib schema_file` and commit `schema.sql` with it.
- In the GUI, `cx.new` and `focus_handle` need `AppContext as _` and `Focusable as _` from gpui_kit.
