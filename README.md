# Curria

Curria is a desktop app for DJs. It learns the tags you give your songs, suggests tags for the rest of your library, and builds sets from them.

## Install

Download the latest `Curria-<version>-macos-arm64.dmg` from the Releases page, open it, and drag Curria to Applications. It needs a Mac with Apple silicon.

Curria is not notarized by Apple, so macOS blocks it the first time you open it. The release notes explain how to open it anyway.

## Build from source

```sh
cargo run --release -p curria-gui
```

## Licence

Curria is free software, released under the GNU General Public License, version 3 or (at your option) any later version. See [LICENSE](LICENSE).

The licences of the libraries Curria uses are listed in `THIRD_PARTY_LICENSES.html`, which ships inside the app.
