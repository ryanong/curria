# Tasks

## 1. Licensing

- [x] 1.1 Confirm the MuQ weights licence permits redistributing a converted copy with attribution; record the finding and link in design.md
- [x] 1.2 Add `LICENSE` (GPL-3.0 text), `license = "GPL-3.0-or-later"` in both Cargo.toml files, and a README licence section; verify `cargo metadata` shows the licence for both packages
- [x] 1.3 Add `deny.toml` with the allowlist and any `clarify` entries; verify `cargo deny --workspace check licenses` passes for default and `rekordbox,traktor` features
- [x] 1.4 Add `about.toml` and template; verify `cargo about generate` produces `THIRD_PARTY_LICENSES.html` listing rbox and ort

## 2. Model hosting and download

- [x] 2.1 Generalise `ModelFile` with `repo` and `revision`; verify existing model_files tests pass and a new test downloads MuQ-style paths from a fake fetcher
- [x] 2.2 Add a progress callback to `locate`; verify with a unit test that progress reaches the file size and a sha mismatch leaves no file
- [ ] 2.3 Prepare the Hugging Face upload folder (ONNX files from the current local export, model card crediting MuQ with its licence) in the scratch area; user creates the repo and uploads; record the revision hash
- [ ] 2.4 Point MuQ at the hosted files (pinned revision, sha256 of the current local files), remove `MuqModelMissing` and the `~/.curria/models` lookup; verify the ignored MuQ tests pass with `cargo test --release --lib -- --ignored muq` using the downloaded files
- [ ] 2.5 Add the GUI model download screen with per-file progress and retry; verify by screenshot with an empty cache and with a simulated failure, at 960×600 and default size
- [ ] 2.6 Add a README Models section (CLAP, MuQ: source, revision, licence); verify links resolve

## 3. Packaging

- [x] 3.1 Check ONNX Runtime linkage with `otool -L` on a release build and record the result in design.md
- [x] 3.2 Write `scripts/bundle_macos.sh` (Info.plist, notices; no icon exists yet, ad-hoc codesign, DMG with Applications link); verify `codesign -v` passes, the DMG mounts, contains no `.onnx`, and the app launches from the mounted image (install from /Applications is checked in 5.1)
- [x] 3.3 Write `docs/release-notes.md` with install and Gatekeeper instructions (Open Anyway, `xattr -dr com.apple.quarantine`)

## 4. GitHub workflows

- [ ] 4.1 Add `.github/workflows/ci.yml` (licence check, tests in both feature sets) on pull requests and main; verify it passes on the first PR
- [x] 4.2 Add `.github/workflows/release.yml` on `v*` tags (version check, build, bundle, `gh release create`, pre-release for `-` tags); verify the version check fails locally for a mismatched tag
- [ ] 4.3 User creates the public GitHub repo, adds `origin` and pushes `main`; verify CI runs green

## 5. Release check

- [ ] 5.1 Push `v0.1.0-rc1`; verify a pre-release appears with `Curria-0.1.0-rc1-macos-arm64.dmg`, then install on a clean macOS user account and confirm models download and ingest and playback work

## Workflow follow-up

- Archive the change and sync specs after the rc release checks out.
