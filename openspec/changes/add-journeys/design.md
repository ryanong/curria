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
