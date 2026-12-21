# Design

## Context

The differences come from comparing each artboard's words and controls with the app's code, not from looking at both side by side, so layout, spacing and colour differences are not listed yet. Each screen keeps its current state and worker; most items are new controls over library calls that already exist.

## Goals / Non-Goals

**Goals:**
- Every artboard's controls and wording exist in its screen.
- One task per difference, so a screen can ship on its own.

**Non-Goals:**
- Several sources at once ("Also watching", "+ Add a source"): curria keeps one home.
- Rekordbox-only wording: the app names whichever home is in use.
- Pixel-matching the artboards.

## Decisions

- **A visual pass first.** Before building, open each screen beside its artboard and add any layout difference as a task. Alternative: build from the text diff alone, which would miss layout.
- **New tag on one screen.** Name, description and progress sit together as in `NewTag`, replacing the two steps. The teaching rules in `tags-screen` don't change.
- **Confirm all guesses goes through the confirm path** for each song, so a song counts exactly as if the user confirmed it.
- **Changing the home reuses the choose-home panel**, opened from the home card, with a confirmation that playlists from the old home stop teaching.
- **What the last read found is stored with the standing**, from the sync report, so the card shows it after a restart.

## Risks / Trade-offs

- [Changing the home drops teaching playlists from the old home] → say so before changing, as the existing "Playlists from the one before no longer teach" notice does.
- [Total hours needs every song's length] → songs without a length are left out of the sum.
