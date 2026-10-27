## REMOVED Requirements

### Requirement: Label discovery from folder structure
**Reason**: Labels now reach the catalog through training playlists in the home library, which express multi-label membership without moving files. Training reads the stored fits.
**Migration**: Fits already seeded from folders stay in the catalog and keep training. To keep maintaining a folder bucket, write one `.m3u8` per label folder into the playlist-file home's playlist directory and mark each as a training playlist.

### Requirement: CSV sidecar label support
**Reason**: Superseded by training playlists, which are multi-label and kept current by sync.
**Migration**: Fits already seeded from a CSV stay in the catalog and keep training. Linking such a label to a playlist follows the training-playlists rule for labels that already have examples.
