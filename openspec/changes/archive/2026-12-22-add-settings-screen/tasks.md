# Tasks

## 1. Preferences in the config file

- [x] 1.1 Add `toml_edit` and a config writer that sets or removes one key and keeps comments and other values; verify with tests on a temporary file
- [x] 1.2 Add the `[sound] output` setting to `Config`, absent meaning System default; verify a parse test
- [x] 1.3 Add range checks for the four readiness values, with a reason for each refusal; verify tests for each bound
- [x] 1.4 Have `Library` re-read its config file for the readiness bar, so every worker's next measurement uses a change; verify a test that an update after a change uses the new minimum examples

## 2. Library backups

- [x] 2.1 Add the `~/.curria/backups/library/` path and a `BackUpLibrary` service using `VACUUM INTO`, pruning to 10; verify tests that a backup holds a just-written label and that the 11th prunes the oldest
- [x] 2.2 Add listing of backups, newest first, with time and size; verify a test
- [x] 2.3 Add restore and delete that copy a backup, or an empty library, into the open library with SQLite's backup API; verify tests with the library open, including that a failed restore leaves it unchanged
- [x] 2.4 Add the library's path and size (the GUI counts songs, tags and sets from its own lists); verify a test

## 3. Model files

- [x] 3.1 Add the size of Curria's model files and a delete that removes only the pinned files and `~/.curria/coreml-cache`; verify a test that another repo in the same hub folder is kept
- [x] 3.2 Put the model licences in one list in the library and use it for About; verify the README lists the same models

## 4. Sound output

- [x] 4.1 List output device names and let `DeviceOutput` prefer a name, falling back to the default and reporting the fallback; verify by running with a missing device name
- [x] 4.2 Switch output while playing, continuing from the same position; verify by hand with two outputs

## 5. Settings screen

- [x] 5.1 Add `Area::Settings` and a Settings entry after Sources in the sidebar; verify a state test and the `settings` screenshot word
- [x] 5.2 Build About (version, Dev mark from a release-time flag, licences); set the flag in the release workflow; verify the screenshot shows "(Dev)"
- [x] 5.3 Build Sound and Readiness bar sections that save through the config writer and show refusals; verify state tests
- [x] 5.4 Build the Library section: facts, Show in Finder, Back up now, the backups list, Restore and Delete library with confirmations; verify state tests that both are refused while a job runs
- [x] 5.5 Run restore and delete as jobs, then reload state, opening the welcome screen after a delete; verify by restoring and deleting on a copy of the library
- [x] 5.6 Build the Models section: size, Show in Finder, Delete models with confirmation, refused while a download or training runs; verify a state test
- [x] 5.7 Check the screen at 960×600 and at the default size with the screenshot example

## 6. Integration

- [x] 6.1 Run `cargo test --workspace` with default features and with `--features=rekordbox,traktor`, and `openspec validate add-settings-screen --strict`
