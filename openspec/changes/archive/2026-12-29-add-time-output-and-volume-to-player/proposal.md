# Proposal

## Why

The player bar does not say how far into the song it is or how long the song is. Changing the output means leaving for Settings, and curria has no volume of its own, so the only way to turn it down is to turn down the whole Mac.

## What Changes

- The player bar shows the time reached and the song's length, on either side of its shape.
- It has a menu of the sound outputs, the same choice as in Settings.
- It has a volume slider. The volume is curria's own, is remembered, and leaves the Mac's volume alone.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `playback`: the player shows the time and the length, offers the outputs, and has a volume.
- `preferences`: the output can be chosen in the player too, and the volume is kept.

## Impact

- `curria-gui`: `ui/player_bar.rs`, `state/player.rs`, `state/settings.rs`, `state/upkeep.rs`, `playback/` and `workers/playback_worker.rs`.
- Library: `src/infra/config.rs` reads the volume from the config file. No change to the schema.
- Follows `keep-playback-keys-after-a-click`: the slider and the menu must not keep ← and → either.
