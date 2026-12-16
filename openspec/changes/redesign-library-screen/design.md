## Context

The GUI has a toolkit-free state layer (`src/state/`) fed by two workers, and views that only read it. That split stays. The library crate already decodes every format the user has, through Symphonia, and can seek.

## Goals / Non-Goals

**Goals:**
- Parts every later screen reuses: navigation, colours, intensity shape, play button, player, answer buttons.
- Sound starts quickly and never makes the window stall.

**Non-Goals:**
- Mixing, cueing, waveforms, volume matching or choosing an output device.
- Journeys. Their panel is `add-journeys`.

## Decisions

**Decode with Symphonia, play with `cpal`.** A playback thread owns the output stream and a decoder that fills a short buffer. Alternative: `rodio`, which bundles its own decoding. It would add a second decoder with its own format gaps, when the library already reads every file.

**The player is state, not a widget.** One `Player` in the state layer holds the song, position and whether it plays, so every screen shows the same playhead and navigation does not stop the music. The thread reports its position about ten times a second.

**Shapes are drawn as 60 filled columns on the toolkit's canvas.** Colour comes from one function from intensity to colour: blue `#3f78d8`, teal `#3fb5a8`, green `#a8cf5a`, yellow `#f5c542`, red `#f2564a`, spread evenly from 10 to 85, the range the design was tuned on.

**Tag colours come from a fixed list, in the order tags were created.** The four existing tags keep the colours in the design. Colour never carries meaning alone; the tag's name is always shown or available. Alternative: letting the user pick. It is another decision to make for every tag, and can be added later.

**The player saves answers as Yes 5, Partly 3, No 1.** Until `train-as-you-tag` is in, a 3 is stored but does not teach.

**Sorting stays.** The mockup has no column headers, but the present app sorts by column and losing that was never asked for.

## Risks / Trade-offs

- [An output device appears or disappears while playing] → Pause and say so. Playing again uses the current device.
- [The toolkit cannot draw hundreds of shapes smoothly] → Task 1.3 measures it first. The fallback is to cache each shape as an image.
