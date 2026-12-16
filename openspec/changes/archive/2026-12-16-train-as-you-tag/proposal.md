## Why

Curria learns only when the user runs a training job, and that job takes 44 seconds on the real library. Answers should teach it straight away. The user also wants to say a song is *partly* a tag, and today that answer is wrong in training: a 3 counts as a no whenever the song has any other rating.

The specs disagree on this. `label-fit` says fit 3 and unrated suggestions are excluded. `taxonomy-training` says a label without an included fit is a negative, which is what the code does. It affects 225 songs that carry an unrated suggestion beside a rated tag.

## What Changes

- Fit 3 means **partly**. It teaches the model halfway between yes and no.
- Unrated suggestions are left out of training for that tag, instead of counting as a no. A tag the song has no row for still counts as a no.
- Filtering by a tag includes songs that are partly that tag.
- After the user rates a song, curria retrains, checks readiness and refreshes its suggestions in the background.
- That quick update skips the learning curves, which are 100 of the 102 model fits in a training run. A full check still measures them, on request or when the app is idle.
- Each song keeps its place in or out of the held-out test group, and copies of a song stay together. Today the group is drawn by list position, so adding one song can move others and flip a verdict by chance.

## Capabilities

### New Capabilities

- `live-training`: retraining, readiness and suggestions that follow the user's ratings.

### Modified Capabilities

- `label-fit`: fit 3 means partly, and trains.
- `taxonomy-training`: the training set includes partly examples and leaves out unrated suggestions.
- `label-readiness`: a stable held-out group, what partly means when measuring, and verdicts without a learning curve.
- `label-history`: scores from a quick update are replaced by the next one.
- `semantic-search`: the label filter includes partly.

## Impact

- **Code**: `src/catalog/labels.rs`, `src/modeling/`, the search and list filters, and the GUI's job worker.
- **Data**: a column marking quick models, and verdicts may be stored without a learning curve. No rating changes. No track has a fit of 3 today.
- **Measured results**: accuracy and verdicts will change once, because the test group and the training set both change. Task 1 records them before and after.
- **Used by**: `add-tags-screen`, `add-teach-screen` and `add-new-songs-screen`.
