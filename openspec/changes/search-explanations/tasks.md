# Tasks

## 1. Search display

- [ ] 1.1 Keep the interpretation report in `state/search.rs` and show it under the search box, and verify a state test for the "-vocal" scenario
- [ ] 1.2 Request explanations with search and show a short reason under each hit's artist, and verify a unit test that undefined features are left out of the reason

## 2. Integration

- [ ] 2.1 Run `cargo test -p curria-gui` and `openspec validate search-explanations --strict`, and verify both pass
