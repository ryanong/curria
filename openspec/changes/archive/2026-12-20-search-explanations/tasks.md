# Tasks

## 1. Search display

- [x] 1.1 Keep the interpretation report in `state/search.rs` and show it under the search box, and verify a state test for the "-vocal" scenario
- [x] 1.2 Request explanations with search and show a short reason under each hit's artist, and verify a unit test that undefined features are left out of the reason
- [x] 1.3 List each hit's saved sound tags in the search report and name, in the reason, those the query wants that it has and those it leaves out, and verify a library test and a reason unit test

## 2. Integration

- [x] 2.1 Run `cargo test -p curria-gui` and `openspec validate search-explanations --strict`, and verify both pass
