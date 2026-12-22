# Tasks

## 1. Licensing

- [x] 1.1 Confirm the MuQ weights licence permits redistributing a converted copy with attribution; record the finding and link in design.md
- [x] 1.2 Add `LICENSE` (GPL-3.0 text), `license = "GPL-3.0-or-later"` in both Cargo.toml files, and a README licence section; verify `cargo metadata` shows the licence for both packages
- [x] 1.3 Add `deny.toml` with the allowlist and any `clarify` entries; verify `cargo deny --workspace check licenses` passes for default and `rekordbox,traktor` features
- [x] 1.4 Add `about.toml` and template; verify `cargo about generate` produces `THIRD_PARTY_LICENSES.html` listing rbox and ort

## 2. Model hosting and download

- [x] 2.1 Generalise `ModelFile` with `repo` and `revision`; verify existing model_files tests pass and a new test downloads MuQ-style paths from a fake fetcher
- [x] 2.2 Add a progress callback to `locate`; verify with a unit test that progress reaches the file size and a sha mismatch leaves no file
- [x] 2.3 Prepare the Hugging Face upload folder (ONNX files from the current local export, model card crediting MuQ with its licence) in the scratch area; uploaded to `ryanong7/curria-muq-large-l4-8-v1` at revision `0071201059bd70d50fd5df3e1ad6fece977f13d8`; the downloaded files pass their sha256 check
- [x] 2.4 Point MuQ at the hosted files (pinned revision, sha256 of the current local files), drop the `~/.curria/models` lookup (`MuqModelMissing` stays for an explicit path, without the export-script hint); verify the ignored MuQ tests pass with `cargo test --release --lib -- --ignored muq` using the downloaded files
- [ ] 2.5 Add the GUI model download screen with per-file progress and retry; verify by screenshot with an empty cache and with a simulated failure, at 960×600 and default size
- [x] 2.6 Add a README Models section (CLAP, MuQ: source, revision, licence); verify links resolve

## 3. Packaging

- [x] 3.1 Check ONNX Runtime linkage with `otool -L` on a release build and record the result in design.md
- [x] 3.2 Write `scripts/bundle_macos.sh` (Info.plist, notices; no icon exists yet, ad-hoc codesign, DMG with Applications link); verify `codesign -v` passes, the DMG mounts, contains no `.onnx`, and the app launches from the mounted image (install from /Applications is checked in 5.1)
- [x] 3.3 Write `docs/release-notes.md` with install and Gatekeeper instructions (Open Anyway, `xattr -dr com.apple.quarantine`)

## 4. Local release

- [x] 4.1 Remove the GitHub workflows and add `scripts/release.sh` (clean main, tag check, licence check, both test suites, bundle, tag, push, `gh release create`); verify it refuses to run off `main`
- [x] 4.2 Add `scripts/check_release_tag.sh`; verify it accepts `v0.1.0` and `v0.1.0-rc1` and rejects `v0.2.0` against version 0.1.0
- [x] 4.3 User creates the public GitHub repo `ryanong/curria`, adds `origin` and pushes `main`; verify `git ls-remote origin main` matches HEAD

## 5. Release check

- [ ] 5.1 Run `scripts/release.sh v0.1.0-rc1`; verify a pre-release appears with `Curria-0.1.0-rc1-macos-arm64.dmg`, then install on a clean macOS user account and confirm models download and ingest and playback work

## Workflow follow-up

- Archive the change and sync specs after the rc release checks out.
