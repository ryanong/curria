# Tasks

Screenshots use a copy of the library.

## 1. Time

- [x] 1.1 Show the time reached and the length beside the shape. Verify with state tests for playing, jumping and a song over an hour, and screenshots at 960×600 and the default size

## 2. Output

- [x] 2.1 Add the outputs menu to the player bar, asking for the outputs as it opens. Verify with window tests that a choice there shows in Settings, and that a new output is listed

## 3. Volume

- [x] 3.1 Read and write `[sound] volume` in the config file, full when absent or out of range. Verify with tests, including that other values are kept
- [x] 3.2 Apply the volume as the device is filled, moving to a new value over a few milliseconds. Verify with tests for silent, half and full, and that the position is unchanged
- [x] 3.3 Add the slider and the silent icon, saving when it is let go and giving the focus back. Verify with state tests, a window test that → jumps in the song after a drag, and screenshots at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
