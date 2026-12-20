# Tasks

## 1. Actions and menu bar

- [ ] 1.1 Declare the app-wide actions and bind their keys at startup; verify ⌘Q quits and ⌘M minimises in the running app
- [ ] 1.2 Build the Curria, File, Edit, View, Playback and Window menus with each action's shortcut; verify in the running app that every menu lists its keys
- [ ] 1.3 Confirm gpui-kit text inputs handle ⌘X/C/V/A/Z and ⇧⌘Z from the Edit menu; verify by pasting into the new tag's name field

## 2. Playback keys

- [x] 2.1 Add space, ←/→ (10 s) and ⌘←/⌘→ handlers on the main window, scoped out of text fields; test that toggling and seeking change playback state, and that a space typed in search doesn't
- [x] 2.2 Remove the space and arrow seeking from the New songs and Teach key handlers; existing New songs and Teach tests still pass
- [ ] 2.3 Disable the Playback items when no song is loaded; verify in the running app

## 3. Navigation and File keys

- [x] 3.1 ⌘1–⌘5 open Library, New songs, Personal tags, Sound tags and Sources; test that each opens its area
- [x] 3.2 ⌘F focuses search, opening the Library when the current area has none; test it from Sources
- [x] 3.3 ⌘N creates a set, ⇧⌘N starts a new tag, ⌘R updates the library; test each state change

## 4. Song lists and Esc

- [x] 4.1 ↑/↓ move the selection and Return plays it in every song list; test selection and playback
- [x] 4.2 Esc cancels a screen's pending action, otherwise clears the selection; test both on the new tag screen and the Library

## 5. Check

- [ ] 5.1 Verify on a non-QWERTY layout (e.g. French) that tag keys still work on New songs and ⌘ shortcuts follow the visible letters
