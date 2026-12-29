# Design

## Context

`LibraryState::open_new_tag` opens the tags area and starts a draft. The screen that shows the draft, `NewTagScreen`, is made only in `TagsScreen::open_tag`, which Create a tag and the menu bar call. The sidebar's + calls the state alone, so there is a draft with no screen.

## Goals / Non-Goals

**Goals:**
- A draft always has its screen, whoever started it.

**Non-Goals:**
- Changing the steps of creating a tag.

## Decisions

### The screen follows the draft
`TagsScreen` already watches the state, and drops the screen when the draft is gone. It also makes the screen when there is a draft and none is shown. Every way of starting a tag then only needs to change the state.

- Alternative: have the + reach into `TagsScreen`, as the menu bar does. The next way in could forget to.

### Starting again starts empty
Pressing + with a draft open begins a new one with empty inputs, as Create a tag does, so the screen is made again when the draft is a different one.

## Risks / Trade-offs

- [The screen is made twice for one draft, losing typed text] → it is made only when the draft changes, and a window test types before the state next changes.
- [Starting again drops answers not yet saved, as Create a tag and the menu bar already did] → left as it is here; keeping them is a change of its own.
