# Curria

Curria is a desktop app for DJs. It learns the tags you give your songs, suggests tags for the rest of your library, and builds sets from them.

## Install

Download the latest `Curria-<version>-macos-arm64.dmg` from the Releases page, open it, and drag Curria to Applications. It needs a Mac with Apple silicon.

Curria is not notarized by Apple, so macOS blocks it the first time you open it. The release notes explain how to open it anyway.

## Build from source

```sh
cargo run --release -p curria-gui
```

## Release

To publish a release from this Mac, run `scripts/release.sh v<version>` on a clean `main`. For a pre-release, add a suffix such as `-rc1`. The script runs the checks and tests, builds the disk image and publishes it with `gh`. On a new machine, first run `cargo test --lib every_model_file_downloads -- --ignored`. That downloads the model files some tests need.

## Models

Curria downloads its models the first time it analyses music, about 1.5 GB in all. It keeps them in the Hugging Face cache (`~/.cache/huggingface/hub`), and checks every file against a pinned SHA-256. No model weights ship with the app, and the models are not covered by Curria's licence.

- **CLAP** (sound tags and search): [Xenova/clap-htsat-unfused](https://huggingface.co/Xenova/clap-htsat-unfused) at revision `c28f2883`. This is an ONNX conversion of [laion/clap-htsat-unfused](https://huggingface.co/laion/clap-htsat-unfused), which is Apache-2.0.
- **MuQ** (personal tags): [ryanong7/curria-muq-large-l4-8-v1](https://huggingface.co/ryanong7/curria-muq-large-l4-8-v1) at revision `00712010`. This is an ONNX export of [OpenMuQ/MuQ-large-msd-iter](https://huggingface.co/OpenMuQ/MuQ-large-msd-iter), made with `scripts/export_muq.py`. It is CC BY-NC 4.0, for non-commercial use only.

## Licence

Curria is free software, released under the GNU General Public License, version 3 or (at your option) any later version. See [LICENSE](LICENSE).

The licences of the libraries Curria uses are listed in `THIRD_PARTY_LICENSES.html`, which ships inside the app.
