## Context

The mockup has been used by the user in both sizes, but dragging was only tested with simulated events. The toolkit supports dragging between elements. Key is stored as a Camelot code where the analysis is confident enough.

## Goals / Non-Goals

**Goals:**
- Never lose a journey, and never be afraid to try an order.

**Non-Goals:**
- Building a journey automatically.
- Mixing, transitions or tempo matching.
- Reading a home playlist back as a journey, or updating one already sent.

## Decisions

**Journeys live in the library crate.** Use cases edit them and the GUI shows them, as with everything else, so the CLI can gain them later.

**Every edit saves the whole journey in one transaction.** A journey is a few dozen rows, so this is fast, and there is no half-saved order to reason about. Alternative: numbering songs with gaps and saving single moves. It is more code for no gain at this size.

**Undo is a list of earlier versions kept while the app is open.** The journey is a plain value in the state layer, so undo is putting back the last one.

**A song appears at most once in a journey.** Adding it again moves it. Copies of a song are separate tracks and may both be used.

**More intense and Calmer use overall intensity.** Within 6 points is Similar, further up is More intense, further down is Calmer. Six is what the mockup uses. With a search, they narrow the results; without one, they list the library outside the journey, best key match first and then closest in intensity.

**Keys match by the Camelot wheel.** The same code is "same key". One step round the wheel, or the same number with the other letter, "blends". A song with no confident key says nothing.

**Sorting stays inside sections.** Sections are the shape the user gave the evening. Sorting is an edit, so it can be undone.

**Both sizes are one view with two sets of measurements.** Expanding keeps the selection, the search and the scroll position.

**Sending queues a new playlist.** Sections are not sent, as a home playlist is a flat list. Sending again makes another playlist, because the home contract can neither remove nor reorder songs.

## Risks / Trade-offs

- [Dragging between two scrolling lists feels awkward in the toolkit] → Task 2.1 builds that first, and the user tries it before the rest is styled. The add button covers the same ground.
- [A song in a journey disappears from the home] → It stays in the journey, shown as missing, and is left out when sending.
- [Six points may be the wrong distance on the full library] → Task 3.3 checks how many songs each button gives.

## Six points on the real library

Measured on 2026-12-17 with `cargo run --release --example next_song_counts`, over the 1,011 songs with an intensity. The five songs are spread evenly across the library's intensities, and each is compared with every other song, with no search:

| Song | Intensity | Key | Similar | More intense | Calmer | Same key | Blends |
|---|---|---|---|---|---|---|---|
| Caeli et Terra | 38 | 9B | 147 | 825 | 38 | 31 | 153 |
| Your Own Truth | 49 | 8A | 323 | 519 | 168 | 84 | 158 |
| Force | 55 | 11A | 398 | 301 | 311 | 17 | 150 |
| Teardrop (Mazaruni Dub One) | 61 | 11B | 350 | 155 | 505 | 85 | 130 |
| Fire Fire (Extended Mix) | 70 | 7A | 197 | 29 | 784 | 75 | 139 |

Every button gives songs for every sample, even at the ends of the range (38 Calmer after the calmest, 29 More intense after the most intense). Similar gives 150–400 songs, so without a search the order matters most: songs in the same key or one that blends come first. Six points stays.
