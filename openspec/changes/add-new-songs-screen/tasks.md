## 1. Queue

- [ ] 1.1 Query unrated songs, newest first, with their suggestions, with tests for a song with only suggestions, one with a rating and one with nothing
- [ ] 1.2 Save a song's ratings together, with a test that a failure saves none of them
- [ ] 1.3 Confirm, Later and Undo in the state layer, with tests that undo restores the song's place and its suggestions

## 2. Tags and keys

- [ ] 2.1 Step a tag through yes, partly and no from its filled-in state, with a test for each starting state
- [ ] 2.2 Find the current layout's letters for the 15 positions, and check them with a QWERTY and an AZERTY layout
- [ ] 2.3 Handle the tag keys and Enter, with tests that they do nothing while a name is typed and that a sixteenth tag has no key

## 3. Screen

- [ ] 3.1 Show the song, player, tag grid, confirm bar and queue, and compare with the design with 4 and with 15 tags
- [ ] 3.2 Create a tag on the screen, with a test that it gets the next key and is yes on this song
- [ ] 3.3 Show the number waiting in the navigation, with a test that it follows ratings made elsewhere
- [ ] 3.4 Keep the open song unchanged during a background update, with a test

## 4. Check

- [ ] 4.1 Run the full test suite, then confirm ten songs on a copy of the library using only the keyboard
