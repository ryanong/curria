## Why

The interactive loop of curria (browsing tracks, reading predictions, labelling, and marking training playlists) is awkward from a CLI: every label is a separate command and the predictions scroll past. The library API restructure means use cases now return reports instead of printing, so a second client can sit on `Library` without touching domain code.

## What Changes

- Turn the repository into a Cargo workspace and add a `curria-gui` binary crate beside the `curria` library crate, so gpui's dependency tree never enters the CLI build.
- Build the GUI with gpui and gpui-component, pinned to exact versions because both are pre-1.0.
- Run use cases off the UI thread: a query worker owns one `Library` for fast reads and labelling, and a job worker owns a second `Library` for long-running operations. They talk to the UI through command and event channels.
- First version scope:
  - browse and search tracks in a virtualized table
  - see each track's predictions
  - label tracks
  - mark and unmark training playlists
  - run long jobs with a progress bar and a cancel button
- Set a SQLite busy timeout when opening the database, so two `Library` instances writing at the same time wait for each other instead of failing.
- Let a client pass an already-loaded text encoder to search, so a long-lived client doesn't reload CLAP's text branch on every query.
- Out of scope: audio preview, multiple windows, non-macOS packaging, and writes to the home library other than creating an empty playlist.

## Capabilities

### New Capabilities
- `desktop-app`: the gpui desktop client. Covers the track table, search, the predictions view, labelling, training playlist marking, the job progress and cancel controls, and keeping the UI responsive while use cases run.

### Modified Capabilities
- `library-api`: concurrent `Library` instances on the same database wait for each other's writes instead of failing with a busy error, and search can reuse a text encoder the client already loaded.

## Impact

- **Build**: a new workspace root `Cargo.toml`. The library and CLI stay in the `curria` package, and `curria-gui` is a new member. gpui needs the Xcode Metal toolchain on macOS.
- **Code**: `src/infra/db.rs` gains a busy timeout, and `SearchLibrary` gains `run_with_encoder`. Other use cases are unchanged, and the GUI uses only the library's public API.
- **Dependencies**: `gpui-kit` (GPUI and gpui-component), pinned exactly, plus `flume` for channels, in `curria-gui` only. `rust-toolchain.toml` pins Rust 1.99.1, which GPUI's macOS backend needs.
- **Licensing**: the GUI links rbox (GPL-3.0) through the default `rekordbox` feature, like the CLI.
