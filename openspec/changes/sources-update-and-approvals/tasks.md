# Tasks

## 1. Update

- [ ] 1.1 Make sync queue home genre differences as waiting changes instead of writing them, and verify a sync test that the home DB is unchanged and three changes wait
- [ ] 1.2 Show the steps with progress and Cancel in the Sources right panel, and verify `curria-gui/tests/sources.rs` step tests still pass

## 2. Waiting changes

- [ ] 2.1 List waiting changes with Skip and one write action in one backup, naming left-out songs, and verify approval tests for skip-one-write-rest and DJ-app-open

## 3. Problems and first launch

- [ ] 3.1 List unreadable songs with reasons from the last update, and verify a test with a missing and a damaged file
- [ ] 3.2 Show the first-launch choices in an empty Library and start the import review after reading, and verify by running the app on an empty data dir

## 4. Integration

- [ ] 4.1 Amend `review-import-tags` task 3.4 to queue changes, run `cargo test` and `openspec validate sources-update-and-approvals --strict`, and verify both pass
