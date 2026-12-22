# Proposal

## Why

Some things the user needs have no place in the app: the readiness bar can only be changed by editing `config.toml` by hand, the library cannot be backed up, restored or deleted, downloaded models cannot be removed, sound always plays through the system default output, and the app does not say which version it is.

## What Changes

- Add a Settings screen, reached from the sidebar after Sources.
- About: the app's version, marked Dev for builds that are not releases, and the licences of the app and its models.
- Sound: choose the output device, falling back to the system default when the chosen one is missing.
- Readiness bar: edit its four values. The app gains a writer for `config.toml`.
- Library: show where it lives, its size and counts, and Show in Finder. Back up now, list backups, restore one, and delete the library. Restore and delete each take a backup of the current library first. Only the newest 10 backups are kept.
- Models: show their size on disk, Show in Finder, and delete them, after confirmation. They are downloaded again the next time they're needed. Deleting is blocked while a download or training runs.
- Preferences (sound output, readiness bar) live in `config.toml`, so deleting or restoring the library leaves them alone.

Not in scope: themes, update checks, moving the library, separate cue output, automatic scheduled backups.

## Capabilities

### New Capabilities
- `settings-screen`: the Settings screen, its sections, and the version and licences it shows.
- `preferences`: user preferences kept in the config file, which the app reads and writes, including the sound output and the readiness bar.
- `library-backup`: backing up, listing, restoring and deleting the library database.

### Modified Capabilities
- `desktop-app`: the sidebar adds Settings after Sources.
- `playback`: playback uses the chosen output device, falling back to the system default.
- `model-files`: downloaded model files can be deleted and are downloaded again on next use.

## Impact

- `src/infra/config.rs` (writing and new sections), `src/infra/paths.rs` (backups directory), new library use cases for backup, restore, delete and model removal.
- `curria-gui`: new `Area::Settings`, settings screen, sidebar entry, `playback/device_output.rs` device choice.
- Restore and delete need the workers to stop and reopen the library.
