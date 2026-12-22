# app-release Specification

## Purpose

Defines how Curria is licensed, packaged as a macOS app, versioned and published as a GitHub Release, so that people can install it without a toolchain.

## Requirements

### Requirement: The project is licensed GPL-3.0-or-later
The repository MUST carry the GPL-3.0 licence text, and every workspace package MUST declare `GPL-3.0-or-later`.

#### Scenario: Package metadata names the licence
- **WHEN** a workspace package's manifest is read
- **THEN** its licence is `GPL-3.0-or-later`

### Requirement: Dependency licences are checked
A release MUST fail when any dependency of a shipped build has a licence that is not on the GPL-3.0-compatible allowlist.

#### Scenario: Incompatible licence added
- **WHEN** a dependency whose licence is not on the allowlist is added
- **THEN** the licence check fails and nothing is published

### Requirement: Third-party notices ship with the app
The app bundle and the disk image MUST include a notice listing each bundled dependency together with its licence text.

#### Scenario: Notice present in the release
- **WHEN** the released disk image is mounted
- **THEN** the app bundle and the image both contain the third-party licence notice

### Requirement: Releases are published from version tags
Releasing with a tag `v<version>` MUST build a macOS arm64 disk image named `Curria-<version>-macos-arm64.dmg` and publish it as a GitHub Release. The build MUST fail if `<version>` differs from the workspace version.

#### Scenario: Matching tag
- **WHEN** a release is made with tag `v0.2.0` and the workspace version is `0.2.0`
- **THEN** a release `v0.2.0` is published with `Curria-0.2.0-macos-arm64.dmg` attached

#### Scenario: Mismatched tag
- **WHEN** a release is made with tag `v0.3.0` and the workspace version is `0.2.0`
- **THEN** the release build fails and nothing is published

#### Scenario: Pre-release tag
- **WHEN** a release is made with a pre-release tag such as `v0.2.0-rc1`
- **THEN** the release is marked as a pre-release

### Requirement: The disk image installs by dragging
The disk image MUST contain `Curria.app` and a link to `/Applications`. The app MUST run on a Mac that has no Rust or Python toolchain installed.

#### Scenario: Install on a clean Mac
- **WHEN** a user drags `Curria.app` to Applications on a Mac without developer tools and opens it
- **THEN** the app launches

### Requirement: The app is ad-hoc signed and the release explains how to open it
The app MUST be ad-hoc code-signed. The release notes MUST explain how to open an app that is not notarized: right-click → Open, or removing the quarantine attribute.

#### Scenario: Release notes
- **WHEN** a release is published
- **THEN** its notes include the instructions for opening the app

### Requirement: A release runs the tests first
A release MUST run the workspace tests, both with the default features and with `rekordbox,traktor`, and publish nothing if any fails.

#### Scenario: Failing test
- **WHEN** a release is made while a test fails
- **THEN** no tag is pushed and nothing is published
