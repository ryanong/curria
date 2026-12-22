# Proposal

## Why

Curria runs only from a source checkout, and MuQ has to be exported by hand with a Python script first. Publishing it as a public project with a downloadable macOS app lets someone else install it and use it without a Rust or Python toolchain.

## What Changes

- The repository is licensed GPL-3.0-or-later. `rbox`, which the default `rekordbox` feature uses, is GPL-3.0, so the shipped app must be too.
- The release fails when a dependency's licence is not on an allowlist that is compatible with GPL-3.0.
- A third-party licence notice is generated and shipped inside the app and the disk image.
- `curria-gui` is packaged as `Curria.app`. The app is ad-hoc signed and not notarized, because there is no Apple Developer account. It is shipped in a drag-to-Applications `.dmg` for macOS arm64.
- A local script, run with a `v*` tag on a clean `main`, runs the checks and tests, builds the `.dmg`, tags, and publishes a GitHub Release with `gh`. There is no CI. The release notes explain how to open an app that is not notarized.
- The release fails when the tag does not match the workspace version.
- MuQ's exported ONNX files are hosted in a public Hugging Face repository with a model card. Like CLAP, they download on first use, pinned to a revision and checked by sha256. No model weights ship in the app.
- On first launch, the GUI shows the model download with its progress, and lets the user retry after a failure.

## Capabilities

### New Capabilities
- `app-release`: How Curria is licensed, packaged, versioned and published as a macOS app.
- `model-files`: How the app gets the model files it needs: pinned, verified, downloaded on first use, with visible progress.

### Modified Capabilities

## Impact

- New: `LICENSE`, `deny.toml`, `about.toml`, `scripts/bundle_macos.sh`, `scripts/release.sh`, `scripts/check_release_tag.sh`, and README sections on the licence and models.
- `Cargo.toml` and `curria-gui/Cargo.toml`: add the `license` field and the bundle metadata.
- `src/embedding/model_files.rs`: generalised to any repo and revision. `src/embedding/muq.rs` and `src/infra/paths.rs`: MuQ is found in the Hugging Face cache, not in `~/.curria/models`.
- `curria-gui`: a model download screen.
- External: a public GitHub repo and a public Hugging Face model repo, both created by the user.
