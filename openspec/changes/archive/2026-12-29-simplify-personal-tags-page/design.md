# Design

## Context

- `TagsScreen` draws each tag as a large row and keeps a `selected` tag for its panel. `TagActions` exists twice: once for that panel (`for_tag`), once for the open tag's page.
- `TagStanding` holds the status, a full sentence of test results and the next step.
- Below 1280 points wide the rows drop their status and explanation.
- The sidebar's sets and folders have a right-click menu; its tags have none.

## Goals / Non-Goals

**Goals:**
- One place for each thing: comparing tags on the overview, everything about one tag on its page.

**Non-Goals:**
- Changing how status, test results or next steps are worked out.
- Changing the Sounds screen.

## Decisions

### Keep the overview
Having the heading only fold the list would be simpler, but nothing else compares tags or says which needs work next.

### The table

```
Personal tags                                 [Create a tag]

  TAG         SONGS   STATUS
* LYRICAL        81   Still learning · finds 44%   [Answer songs]
* FLOWING       551   Reliable · finds 97%         [Listen to finds]

> Ignored genres
```

The dot is the tag's colour in the sidebar. Status is the known word and one short fact: the share of the tag's songs found in testing, or "12 of 50 songs" before curria can check itself. `TagStanding` gives this short form beside its full sentence, so the two cannot disagree. "Listen to new finds" becomes "Listen to finds" to fit 960×600 with the status still showing.

### The whole row opens the tag
The button inside it does not also open the tag's songs. Rows and buttons can both be reached with Tab.

### Details in the tag's heading
Under the tag's name: its status and Yes, Partly and No counts on one line, then the test sentence, then the teaching playlist with Manage when there is one. They stay above both tabs. The next step is not repeated there, as Suggestions is beside Songs.

- Alternative: a details tab. It would hide what is read in one glance.

### The sidebar menu opens the tag's page at that step
Rename and Delete tag open the tag with its name ready to edit, or with the delete question showing. `TagActions` then has one form, and `for_tag` goes. Deleting still asks, unlike a set, because it changes the genre of the songs' files.

- Alternative: rename in the sidebar, as folders do. It would be a second way to rename and check a tag's name.

## Risks / Trade-offs

- [The heading takes height from the songs at 960×600] → the counts share the status line; checked with screenshots.
- [Right-click changes the screen] → the page shows which tag is being renamed or deleted.
