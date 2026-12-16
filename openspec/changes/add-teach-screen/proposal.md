## Why

A tag improves fastest when the user answers a few well-chosen songs in a row, and the present candidate panel is a side list with no sound. [Ten quick answers](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Main) turns that into a few minutes of listening, one song at a time.

## What Changes

- A full-window screen plays one song at a time and asks whether it feels like one tag, for ten songs.
- The answers are **Yes, Partly, No** from left to right, on keys **1, 2 and 3**. S skips, Z clears the answer of the song shown, Space plays and pauses, left and right jump 10 seconds, and up and down change song.
- Each song starts a third of the way in, past the intro.
- The songs of the run are listed beside it in a fixed order, each with its answer, and clicking one goes to it.
- After an answer, the next song without one comes up.
- **BREAKING**: the candidate panel goes.

## Capabilities

### New Capabilities

- `teach-screen`: answering a short run of songs for one tag.

### Modified Capabilities

- `desktop-app`: suggested candidates are worked through on this screen, with Partly as a third answer.

## Impact

- **Depends on**: `redesign-library-screen` and `train-as-you-tag`. `add-tags-screen` is where the user normally starts it; until then it opens from the present label list.
- **Code**: `curria-gui/`. The candidate queue in the state layer grows Partly, moving between songs and a limit of ten.
- **Data**: none.
