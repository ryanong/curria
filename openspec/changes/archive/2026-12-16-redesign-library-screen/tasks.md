## 1. Foundations

- [x] 1.1 Add the colours, type sizes and shared controls in one module, and check them beside the design
- [x] 1.2 Add navigation between the four areas, with a test that the state survives switching, and the present panels reachable
- [x] 1.3 Draw the intensity shape, with tests that equal intensity gives an equal colour and that a song without a shape draws an empty one. Scroll the real library and record the frame time. (2026-12-16: the user scrolled the real library and found it smooth, so no image cache is needed. Scrolling was not timed; a still screen took 10 to 21 ms a frame in an unoptimised build.)

## 2. Playback

- [x] 2.1 Play, pause, seek and stop on a playback thread, with tests on a fake output for seeking, reaching the end and replacing the song
- [x] 2.2 Handle a missing file and a lost output device, with a test that each is reported and the app carries on
- [x] 2.3 Play one song of each format in the library by ear, seeking in each

## 3. Song list

- [x] 3.1 Show play, title, artist, tags, suggestion, shape, key and length, sortable and virtualized, with state tests for what each row says
- [x] 3.2 Play from the clicked point of a shape and show the playhead, with a test of the position for a click at the start, middle and end
- [x] 3.3 Search in the user's own words with tag filters, with a test that the two combine

## 4. Player

- [x] 4.1 Undo a rating in the library crate, with tests for an answered suggestion, a changed fit and an added tag
- [x] 4.2 Show the playing song with its shape and tags, and ask about its suggestion, with tests for No, Partly, Yes and undoing the answer
- [x] 4.3 Add an existing or new tag to the playing song, with a test that the same tag in other capitals is not added twice

## 5. Check

- [x] 5.1 Run the full test suite, then compare the screen with the design on the real library and with the window at its smallest size
