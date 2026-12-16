## 1. Settle the ranking

- [x] 1.1 On a copy of the library, compare half and full weight over at least five queries, and mean against strongest for two or more unwanted sounds. Have the user listen to the top results, then record the choice in `design.md`

## 2. Query parsing

- [x] 2.1 Parse a query into wanted text and unwanted terms, with tests for words, phrases, hyphenated words, a lone minus and an unclosed quote
- [x] 2.2 Sort unwanted terms into tags and sounds, matching tag names without regard to case

## 3. Ranking

- [x] 3.1 Exclude tracks with a fit of 4 or 5 for an unwanted tag, keeping unrated suggestions
- [x] 3.2 Rank by standardized wanted score less the unwanted score, standardized over the whole library, in both ranking modes
- [x] 3.3 Handle queries with only unwanted sounds, and refuse queries with only unwanted tags
- [x] 3.4 Test that a query without unwanted terms keeps its ranking and scores

## 4. Clients

- [x] 4.1 Return how each unwanted term was read in the search report, and print it in the CLI
- [x] 4.2 Accept a query that starts with a minus, with a test that the other options still parse, and describe the syntax in `curria search --help`
- [x] 4.3 Extend the app's search hint (`HINT` in `curria-gui/src/ui/toolbar.rs`) to the design's wording: "Use your own words, and a minus for what you don't want, like -vocals or -STILL."

## 5. Check

- [x] 5.1 Run the full test suite, then repeat the proposal's "flowing and ethereal -vocals" measurement through `curria search`
