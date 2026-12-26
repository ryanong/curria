# Tasks

## 1. Prove the keys arrive

- [x] 1.1 Add `objc2-media-player` as a macOS-only dependency and register play/pause, next and previous on the first song. Verify by hand with `cargo run -p curria-gui`: with another app in front, each key is received, and before any song plays the keys still control Music

## 2. Follow the list played from

- [x] 2.1 Keep the list a song was played from in `Player`, with next and previous walking it and skipping songs that have gone. Verify with unit tests for the middle, both ends and a missing song
- [x] 2.2 Pass the shown order from every list that plays songs: library, tag and sound lists, the narrow list, the set and its picture, new tag songs and import review. Verify with state tests for a sorted list and a set
- [x] 2.3 Keep the list when playing from the player bar, and use the open list for another song in the details panel. Verify with a state test for each
- [x] 2.4 Verify in `curria-gui/tests/shortcuts.rs` that ⌘→ on Sources plays the Library's next song, and that Teach and New songs still move between their own songs

## 3. Media commands

- [x] 3.1 Add `MediaCommand` and `Event::Media`, answered by `LibraryState`. Verify with state tests: pause while paused, play while playing, stop keeps the position, next while teaching answers nothing
- [x] 3.2 Send every macOS command through it and disable the ones not offered. Verify by hand with the keys, headphones and Control Center

## 4. Now Playing

- [x] 4.1 Derive `NowPlaying` from the state and decide when to publish. Verify with unit tests: a new song, pause, a jump and the end publish; ordinary position events do not
- [x] 4.2 Publish it to macOS. Verify by hand that Control Center shows title, artist, length and position, and follows a jump and the end of a song

## 5. Integration

- [x] 5.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
