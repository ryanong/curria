# Tasks

## 1. Name matching in the library

- [x] 1.1 Add `deunicode` and a direct `strsim` dependency; `cargo build` passes.
- [x] 1.2 Add `src/search/names.rs` with name folding (ASCII, lowercase, no punctuation, words plus joined pairs for typed words of 6+ letters); unit tests: "Ólafur" folds to "olafur", "AC/DC" to "acdc", "Sky Burial" meets "skyburial".
- [x] 1.3 Match typed words by equality, prefix or OSA typo distance (0 for 1–3 letters, 1 for 4–7, 2 for 8+), every word required; tests from the "Names forgive typos" and "Find songs and sets by name" scenarios ("sisoko", "arnlads", "dub" vs "Dug", "calm piano" vs "Piano Sketch").
- [x] 1.4 Order matches by typo cost, then sets before songs, then title; test "mira" puts Mira before Mila.
- [x] 1.4a Among equal typos, rank title matches above artist matches and the title's first word above later words; tests "home" for "Going Home" vs Home Sweet, and "Home Is" vs "Going Home".
- [x] 1.4b A title that is exactly the query ranks first among equal typos; test "home" puts "Home" before "Home Is".
- [x] 1.5 Apply `Unwanted`: sound words remove names containing the word exactly, tags and sound tags remove their tracks; expose the tag track sets from `SearchLibrary` for reuse; tests for "orion -remix", "drums -mix", "drums -STILL".
- [x] 1.6 Export `NameSearch` and `NameHit` from `curria`; `cargo test --workspace` passes with default features and `--features=rekordbox,traktor`.

## 2. Set rows

- [x] 2.1 `SetRepository::list` returns each set's song count and total length (`track.source.duration_secs`); repository test with two sets.

## 3. Search state in the GUI

- [x] 3.1 Fold track and set names once when they load, beside `TrackList` and the set entries; run `NameSearch` on every query change, before the sound search returns; state test that name hits exist for a library with no embeddings.
- [x] 3.2 Add `Scope { All, Name, Feel }` to `Search`, reset to All on launch; state tests for choosing Name and for All after restart.
- [x] 3.3 `rebuild_shown` builds a names list (through `within_filter`, not `Comparison`) and a sounds list (as today); beside a set, names carry fit and set place and leave out sets; state tests from the "Name matches beside a set" scenarios.
- [x] 3.4 `Interpretation::leaving_out` says what each word did to names and to sounds; test "warm tribal drums -vocal".

## 4. Search screen

- [x] 4.1 Toolbar: All | Name | Feel inside the search box with counts on Name and Feel; Filters button holding Every song, Untagged and Not in a set; the "Looking for" pill and Results heading removed; leaving-out chip with ×.
- [x] 4.2 Song list: NAMES section (top 5 in All, "+N more" switches to Name, absent when empty) above SOUNDS LIKE ⟨words⟩; set rows show count and length and open the set; song rows select as today.
- [x] 4.3 Beside a set: name rows show their fit and "in set · song N"; the compact toolbar keeps the switch.
- [x] 4.4 Screenshots with the `screenshot` example on a copy of `~/.curria/library.db`, at 960×600 and the default size, for a name search, a feel search and a search beside a set (`set`); layouts match Search E on the canvas.
