# Design

## Context

- `state/tag_songs.rs` lists every song with a label row for the tag, least sure first. `songs_in_open_area` feeds it to the table, the arrow keys and previous/next song, and is computed afresh on each state change, so an answered row moves.
- The sidebar uses `count_carrying`, which counts any label row: Yes, Partly, No and guesses.
- The Teach screen has two sources: `teach_least_sure` (the tag's list) and `teach` (`QueryCommand::Suggest`, closest to the Yes songs, one per song).
- The new-tag screen takes its keys from `TeachAction::for_key`, so that mapping outlives the Teach screen.

## Goals / Non-Goals

**Goals:**
- One list of songs per tab, used by the table, the arrow keys and previous/next song alike.
- Remove the Teach code rather than leave it unused.

**Non-Goals:**
- How suggestions are made, scored or stored.
- The New songs screen, and teaching a new tag by description.
- A page of suggestions across all tags.

## Decisions

### The tab is state beside the open tag
`Area::PersonalTag` keeps meaning the tag; which tab shows is separate state that returns to Songs when another tag is opened.
- *Alternative*: a tab inside `Area::PersonalTag`. The sidebar compares areas for equality to mark the open one, and would have to ignore the tab.

### Suggestions are a snapshot of song ids
Opening the tab fixes the ids and their order. Rows are looked up by id on each draw, so answers show at once while places hold. It is taken again when the tab or the tag is opened, or when a tag that had no suggestions gains some and nothing has been answered yet.
- *Alternative*: re-sort live, as today. An answered row jumps away, so a wrong key cannot be put right where it happened.

### Closest songs come from the existing query
With no suggestions, the tab sends the existing `Suggest` query with a limit of 20 and fixes its answer as the snapshot. A reply for a tag or tab no longer open is dropped by request id. The query fails when no Yes song has been listened to; that becomes the tab's empty message, not an error notice.

### Copies follow the rule `one_per_song` uses
Suggestions keep the least sure copy of each song and leave out songs with any copy answered for the tag, by the library's song key. The tab's number counts what it would list, so it can be below the number of stored guesses.

### Songs is a plain list
Songs keeps the table's usual columns, without answer buttons, in library order, and is sortable like Library. Answers are corrected in song details.

### Answer keys
`TeachAction` shrinks to the answers and clear, renamed for what it now is, and is shared by Suggestions and the new-tag screen. Clearing uses the existing `UndoRating` command. Changing an answer withdraws the earlier one first, as Teach does, because undo reaches one rating back.

### Answers show before they are saved
A key can move on faster than the library is read again. The snapshot keeps each answer given until the list read after saving it arrives, so rows show it at once and a second answer knows to withdraw the first.

### Suggestions is not sortable
The keys go to the row below, so the list keeps its one order. Each tab has its own table, with its own scroll position.

### Words
"Answer 10 songs" becomes "Answer songs", and the explanation no longer names ten, since there is no run of ten. "least sure first" moves from the tag's header to Suggestions.

## Risks / Trade-offs

- [Songs answered No are in neither tab] → song details finds them by tag search; the Personal tags panel still counts them.
- [The one-at-a-time focus of Teach is lost] → the user does not use it; keys and playing on keep the pace.
- [An answer made on a song outside the snapshot's order, such as from song details] → rows read answers by id, so it shows the same.
- [Two tabs and the tag's actions share a narrow header] → checked at 960×600.
