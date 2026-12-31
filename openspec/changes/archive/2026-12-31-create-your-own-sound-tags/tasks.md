# Tasks

## 1. Sound tags in the library

- [x] 1.1 Add the migration that recreates `sound_tags` with a threshold and empties its members and the stored phrases; regenerate `schema.sql`. Verify with the schema test
- [x] 1.2 Read each saved sound tag's line from its own row instead of the vocabulary, and let it be moved. Verify with tests that songs join and leave when the line moves, that switches hold, that genre writes are queued for exactly the songs that changed, and that another shipped line changes no saved tag
- [x] 1.3 Refuse names of personal tags, names already used as a genre, and names holding a separator, each with its own message; open the existing tag for the same phrase in other capitals. Verify with tests, among them that a song's own `House` survives an attempt to make "house"
- [x] 1.4 Compare two starts for the line, the closest 5% and where likeness levels off, on at least 15 phrases on a copy of the library, and show the user both. Verify that the choice is recorded in design.md, and update the `sound-tags` spec if it is not 5%
- [x] 1.5 Give, for any phrase, every shown song's likeness and switch, most alike first, with the starting line, storing nothing. Verify with tests of hidden songs, songs not listened to, an unreadable phrase and an empty library

## 2. Suggested sounds

- [x] 2.1 Reduce `vocabulary.toml` to the six suggestions, without groups, and remove what only the 29 terms needed. Update `vet_sound_terms` to match. Verify that the shipped list loads and the workspace builds without warnings
- [x] 2.2 Set the line of each suggestion with the user, who listens to songs on both sides of it. Verify that the user confirmed all six, and record the lines in design.md

## 3. Making a sound tag

- [x] 3.1 Encode phrases in the query worker with the text half it already loads for search, and keep the phrase being tried in the state: its songs, line, count and graph. Verify with state tests of moving the line, its limits, and answers to an older phrase being dropped
- [x] 3.2 Replace the Sounds screen with the page to describe a sound or choose a suggestion, with messages for refused and unreadable phrases and for a library not listened to. Verify with tests, and screenshots at 960×600 and the default size
- [x] 3.3 Build the view with the graph, the line and the list: drag in the list with scrolling at its edges, drag along the graph, ↑ and ↓, play from a song's shape, and a heading that stays in view. Verify with tests of each way to move the line, and screenshots at both sizes with at least six songs showing at 960×600
- [x] 3.4 Save from that view and open the tag's Songs. Verify with a test that leaving without saving tags nothing
- [x] 3.5 Add words to the screenshot example for a phrase being tried and for adjusting, and list them in CLAUDE.md. Verify by drawing each

## 4. Browsing and adjusting a sound tag

- [x] 4.1 Show a sound tag's Songs in a personal tag's columns, without likeness and switches, listing only songs that have it. Verify with tests that taking it off in the details panel removes the row and lowers the count, and with a screenshot beside a personal tag's
- [x] 4.2 Keep the Suggestions tab as it is, reading the tag's own line. Verify that its tests pass, keys included
- [x] 4.3 Add Adjust with Keep and Cancel, saying how many songs would be added or lose the tag, and Remove. Verify with tests of keeping, cancelling, and a switched song on either side of the line

## 5. Import review and search

- [x] 5.1 Use the new page in the import review's sounds step, returning to its start after each save and listing those made. Verify with a test that two saves are counted on the last button, and a screenshot
- [x] 5.2 Update the search tests that relied on unsaved vocabulary terms. Verify that an unwanted sound that is no tag only ranks songs lower

## 6. Whole app

- [x] 6.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`. Verify that both pass
- [x] 6.2 In the app, on a copy of the library whose files are copies too, make a tag from a typed phrase and one from a suggestion, browse, answer suggestions, adjust and remove. Verify that the files' genres follow each step and that no other genre changes
- [x] 6.3 Update the README where it describes sound tags. Verify that no mention of a fixed list is left outside history

## Workflow follow-up

- Before the user's own library is opened with the new version, ask them to back it up in Settings and to remove the "piano" sound tag in the current version, so that `piano` leaves their files' genres.
- When archiving, update the Purpose of `sound-tags` (no vetted term or threshold set by curria) and of `sounds-screen` (no vocabulary).
- When archiving, rename the scenario "Unsaved vocabulary term stays a sound" in `semantic-search` to "A sound that is no tag": the validator does not let a change rename a scenario.
