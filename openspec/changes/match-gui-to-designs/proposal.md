# Proposal

## Why

The "Curria unified" design canvas (claude.ai artifact `4gJNrJaLb1HVufBiUSB1vE`) shows one frame for every screen, and the app has drifted from it: several screens lack controls and wording the design has, so the app feels unfinished and harder to follow than the design.

## What Changes

Bring each screen in line with its artboard. The differences found by comparing each artboard's words and controls with the app's (a visual pass may find more):

- **Library** (`Main`): the header gives total listening time ("1,011 songs · 86 hours").
- **Set** (`Set`): Rename and Duplicate in the set's ⋯ menu; the suggestions panel asks "What comes next?" with "After this song" and "Between this and next", showing the two songs it is fitting between.
- **New songs** (`New`): header "N to confirm" with "X of Y confirmed · added from <home> <when>", and a "Confirm all guesses" button.
- **Personal tag** (`Tag`): a "Teach mode" button beside Rename; the header gives how well the tag is known ("learned: Good, 64 answers").
- **New personal tag** (`NewTag`): one screen, not two steps: name, description, and progress toward a reliable tag ("2 Yes of 20 to be reliable · you can create it now"), with "Finish later" and "Create tag".
- **Find a sound** (`FindSound`): the note "Only sounds curria has learned to recognise are listed."
- **Sources** (`Sources`, `Update`): a "Change home library" button; the home card shows new, changed and removed songs since the last read.
- **First launch** (`Welcome`): each found app shows its song count ("Found 1,011 songs").
- **Import** (`ImportPlaylists`, `ImportGenres`, `ImportSounds`): a "Step N of 3" stepper across the top; playlists can be filtered by name and folder; the last step's button sums up what will be made ("Finish: 9 train tags, 4 sets, 2 sound tags").
- **Personal tags** (`Tags`): the selected tag's panel shows its teaching playlist, a "Next step" with what would help, and Rename and Delete tag.
- **Search** (`Search`): the results header splits "Looking for" and "Leaving out", with what leaving out did ("songs with vocals rank lower").

Left out on purpose: the design's "Also watching" folders and "+ Add a source" (curria keeps one home), and its Rekordbox-only wording (the app names whichever home is in use).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `library-screen`: total listening time in the header.
- `journeys`: rename and duplicate a set; suggest between two songs.
- `new-songs-screen`: confirm-count header and confirming every guess at once.
- `teach-screen`: reached from a tag's own screen.
- `sounds-screen`: says which sounds are listed.
- `sources-screen`: changing the home; what the last read found.
- `import-review`: stepper, playlist filter, summing-up finish.
- `tags-screen`: next step and teaching playlist for the selected tag.
- `semantic-search`: what a search looked for and left out.

## Impact

- `curria-gui/src/ui/*` and `curria-gui/src/state/*` for each screen.
- Library calls that already exist cover most of it; new ones: duplicate a set, total song length, and what a read added, changed and removed.
