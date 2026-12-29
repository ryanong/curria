# Design

## Context

- The player's state already holds the position and the song's length.
- `choose_output` saves the output and switches to it while playing. The list of outputs is asked for when Settings opens.
- `DeviceOutput` fills the device from a queue holding up to half a second of sound. Nothing changes its loudness.

## Goals / Non-Goals

**Goals:**
- The volume changes as the slider moves, not half a second later.
- The bar fits the smallest window, 960×600.

**Non-Goals:**
- Changing the Mac's volume, matching songs' loudness, a mute button, or keys for the volume.
- Typing a time to jump to. The shape already does that.

## Decisions

### Volume is applied as the device is filled
The output multiplies each sample as it leaves the queue, so a change is heard at once and position keeping is untouched.

- Alternative: apply it as the song is read. Everything already queued would still play at the old volume.

### The slider follows the ear
The slider's value is squared to get the gain, so the lower half is not all nearly as loud as the top. Full is the song as it is, and nothing is made louder than that.

### Kept beside the output
`[sound] volume` in the config file, 0 to 100, full when absent. It is saved when the slider is let go, not for every step of a drag. A value outside the range counts as full.

### One output choice, two places
The bar's menu calls the same `choose_output` as Settings, and asks for the outputs each time it opens, so one plugged in since is listed.

### ← and → stay with the song
The toolkit's slider may take the arrow keys once it has focus. After a click or a drag the focus goes back to the window, as for the buttons in a song list. While the output menu is open it keeps the arrow keys.

### Layout
The time and the length stand on either side of the shape, in figures of equal width so nothing shifts as they count. The output is a button with a speaker icon that names the output for accessibility, with the slider beside it. The tags wrap below before the shape gets narrower than it can be now.

## Risks / Trade-offs

- [A jump in volume clicks] → the gain moves to a new value over a few milliseconds.
- [The volume is left at nothing and playback seems broken] → the speaker icon shows it as silent.
