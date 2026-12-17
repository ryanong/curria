## 1. Queue

- [x] 1.1 Query unrated songs, newest first, with their suggestions, with tests for a song with only suggestions, one with a rating and one with nothing
- [x] 1.2 Save a song's ratings together, with a test that a failure saves none of them
- [x] 1.3 Confirm, Skip and Undo in the state layer, with tests that undo restores the song's place and its suggestions

## 2. Tags and keys

- [x] 2.1 Step a tag through yes, partly and no from its filled-in state, with a test for each starting state
- [x] 2.2 Find the current layout's letters for the 15 positions, and check them with a QWERTY and an AZERTY layout
- [x] 2.3 Handle the tag keys and Enter, with tests that they do nothing while a name is typed and that a sixteenth tag has no key

## 3. Screen

- [x] 3.1 Show the song, player, tag grid, confirm bar and queue, and compare with the design with 4 and with 15 tags
- [x] 3.2 Create a tag on the screen, with a test that it gets the next key and is yes on this song
- [x] 3.3 Show the number waiting in the navigation, with a test that it follows ratings made elsewhere
- [x] 3.4 Keep the open song unchanged during a background update, with a test

- [x] 3.5 Keep the list in one order with confirmed and skipped songs in place, with tests that opening and confirming move nothing
- [x] 3.6 Go to any song, clear or change its answers, and play and jump by key, as on the teach screen

## 4. Check

- [x] 4.1 Run the full test suite, then confirm ten songs on a copy of the library using only the keyboard
