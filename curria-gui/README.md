# curria-gui

The curria desktop app: browse and search the library, review predictions,
label tracks, and keep everything up to date with one update. Changes to the
home library wait on the Sources screen until the user approves them.

## Running

```sh
cargo run -p curria-gui            # the default library, ~/.curria/library.db
cargo run -p curria-gui -- path.db # another library
```

## Building

- **macOS with Xcode.** GPUI renders through Metal, so the Xcode toolchain
  (not just the Command Line Tools) must be installed and selected:
  `sudo xcode-select -s /Applications/Xcode.app`.
- **Rust 1.99.1**, pinned in the repository's `rust-toolchain.toml`. GPUI's
  macOS backend uses APIs newer than earlier toolchains offer, and rustup
  installs the pinned version on first build.
- `cargo build` at the repository root builds only the library. The GUI and GPUI
  compile only with `-p curria-gui` or `--workspace`.

## Layout

- `src/workers/`: threads that each own a `Library` and run use cases off
  the UI thread. Queries, long jobs and model updates run on separate workers.
  An update follows each pause in rating; a full check runs as part of
  an update from the Sources screen, or after five idle minutes when ratings are
  newer than the last one.
- `src/state/`: what the window shows, updated from worker events. No
  toolkit code, so it is unit-tested directly.
- `src/keyboard/`: which letters the user's keyboard layout has at the
  positions of the tag keys.
- `src/ui/`: the GPUI views. All toolkit code lives here.

`gpui-kit` is pinned exactly in `Cargo.toml`. GPUI is pre-1.0, so upgrade it
in a change of its own.
