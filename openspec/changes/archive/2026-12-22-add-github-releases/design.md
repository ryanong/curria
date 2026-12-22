# Design

## Context

- There is no remote, no CI and no tag yet. Both crates are at `0.1.0`. The toolchain is pinned in `rust-toolchain.toml`.
- `rbox` (GPL-3.0) is on by default, which makes the shipped binary GPL-3.0.
- CLAP files already come from Hugging Face through `src/embedding/model_files.rs`: pinned `REVISION`, sha256, and the HF cache layout.
- MuQ is read from `~/.curria/models/muq` (`infra::paths::muq_model_path`). Those files only exist after running `scripts/export_muq.py`.
- There is no Apple Developer account, so notarization is not possible.

## Goals / Non-Goals

**Goals:** a one-command local release; an app that installs and fetches its own models on a clean Mac; licence compliance checked automatically.

**Non-Goals:** CI or GitHub Actions (the user chose to release locally), notarization, Intel or Windows/Linux builds, auto-update (Sparkle), a Homebrew cask, a fancy DMG background.

## Decisions

- **Bundle with a shell script, not `cargo-bundle`.** `scripts/bundle_macos.sh` writes `Info.plist`, copies the binary, icon and notices, runs `codesign --force --deep -s -`, and runs `hdiutil create -format UDZO` from a staging folder that holds an `/Applications` symlink. The same script runs locally and in CI. `cargo-bundle` is barely maintained and doesn't handle signing or the DMG anyway.
- **ONNX Runtime linkage.** `ort` downloads prebuilt binaries and normally links them statically. The first task checks this with `otool -L`. If a dylib does show up, the script copies it to `Contents/Frameworks` and sets the rpath with `install_name_tool`.
- **Licences: `cargo-deny` + `cargo-about`.** `deny.toml` allows MIT, Apache-2.0, BSD-2/3, ISC, Zlib, MPL-2.0, Unicode-3.0, BSL-1.0, CC0-1.0, LGPL and GPL-3.0. `cargo deny --workspace check licenses` runs in the release script. `cargo about generate` renders `THIRD_PARTY_LICENSES.html` for the bundle. Checking by hand would not keep up with ~600 crates.
- **Version check.** `scripts/check_release_tag.sh` takes the `curria-gui` version from `cargo metadata` and compares it with `${GITHUB_REF_NAME#v}`, ignoring any `-suffix`, so `v0.1.0-rc1` matches `0.1.0`. A tag containing `-` marks the release as a pre-release.
- **Local releases, no CI.** `scripts/release.sh vX.Y.Z` refuses anything but a clean `main`. It runs the tag check, the licence check and both test suites, then builds the image, tags, pushes the tag and runs `gh release create --generate-notes --notes-file docs/release-notes.md`, with `--prerelease` for a `-` tag. Nothing is tagged until every check passes.
- **Model files for tests.** Some GUI tests read a library, which runs analysis and needs every model file. The ignored test `every_model_file_downloads` fills the cache. On a new machine, run it once before the suite.
- **Model hosting on Hugging Face.** A public repo of ours (name to be chosen by the user, e.g. `<user>/curria-muq-onnx`) holds `log_mel.onnx`, `encoder.onnx` and a model card. It is not a GitHub Release asset: model updates shouldn't follow app releases, and the HF cache is shared with CLAP.
- **Generalise `ModelFile`.** Each file gets `repo` and `revision` fields, so CLAP and MuQ are just two constant sets. MuQ is located through the same `locate()`. `muq_model_path` becomes the folder of the cached snapshot. `MuqModelMissing` stays for an explicitly given folder, but its message no longer points at the export script. `scripts/export_muq.py` stays as the way to produce the hosted files.
- **GUI download screen.** At start, a model download worker of its own fetches the missing files one after another. `locate` reports bytes read through a progress callback. A "Listening models" screen, opened at start and kept in the sidebar until every file is here, shows a bar for each file and, when the download stops, the error and a Retry button. Library browsing stays available while the download runs. Only analysis waits for it: the update skips listening while files are missing, and starts once the last file arrives. The download is not an update step, so only one thing ever downloads.

## Findings

- **MuQ licence (task 1.1).** `OpenMuQ/MuQ-large-msd-iter` weights are CC-BY-NC-4.0 (model card, https://huggingface.co/OpenMuQ/MuQ-large-msd-iter); the code is MIT. CC-BY-NC-4.0 §2(a)(1)(B) allows sharing adapted material for non-commercial purposes, provided it gives attribution, links the licence, says what was changed (exported to ONNX, cut after layer 8, layers 4–8 averaged) and adds no further restrictions. So the hosted repo is licensed `cc-by-nc-4.0` with that model card. Curria stays free, so the non-commercial condition is met. The "do not redistribute" note in `scripts/export_muq.py` was more cautious than the licence requires, and is updated to match.

- **ONNX Runtime linkage (task 3.1).** `otool -L target/release/curria-gui` lists only `/System` and `/usr/lib` libraries: `ort` links ONNX Runtime statically, so nothing needs copying into `Contents/Frameworks`.

## Risks / Trade-offs

- [MuQ licence turns out to forbid sharing a converted copy] → task 1.1 checks this before any upload. If sharing isn't allowed, keep the export script and show the user instructions instead of downloading.
- [Gatekeeper friction scares users] → clear release notes. Sequoia removed the right-click bypass for some cases, so the notes document System Settings → Privacy & Security → Open Anyway as well as `xattr`.
- [A dependency's licence is missing or unclear in its metadata] → add an explicit `[[licenses.clarify]]` entry in `deny.toml`. Don't widen the allowlist to get around it.

## Migration Plan

Users with existing MuQ files in `~/.curria/models/muq` get a one-off download into the HF cache. Their embeddings stay valid because the hosted files are the same export (the sha256 values are taken from the current local files). The old folder can be deleted by hand.
