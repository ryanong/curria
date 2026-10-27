## Why

`curria train` defaults to 100 epochs at learning rate 0.001, which stops the linear head long before it fits. On the NICO MUSIC library (917 labeled tracks), loss is still falling steadily at epoch 100 (0.69 → ~0.37), and the model only learns the majority label. STACATO comes out at 0% recall and STILL at 9%, so both are judged not ready, even though their embeddings are separable (0.60 and 0.53). Retraining with 2000 epochs at 0.01 makes STACATO (83% recall / 92% precision) and STILL (65% / 83%) pass readiness. A 30-cell sweep (`examples/sweep_training.rs`, 5 split seeds that exclude the readiness split) shows that 2000 / 0.01 is already past the best point. Held-out log-loss bottoms out around 500 epochs at 0.01 (0.210, compared with 0.234 at 2000 / 0.01), and the extra epochs only widen the train/held-out gap.

## What Changes

- The default epoch count for `curria train` changes from 100 to 500.
- The default learning rate changes from 0.001 to 0.01.
- Weight decay stays at 0.01: raising it to 0.1 made no measurable difference at this setting.
- The readiness learning curves already use the same epoch count, so readiness is now measured on models that have actually fit.
- `--epochs` and `--lr` keep working as overrides.

## Capabilities

### New Capabilities

### Modified Capabilities
- `taxonomy-training`: adds a requirement that default training settings fit the head on a library of this size.

## Impact

- `src/cli/mod.rs`: flag defaults. `TrainOptions` keeps taking explicit values.
- Training and readiness take about 5× longer per fit. A full train including readiness took 24 seconds on this library.
- Models trained after this change differ from earlier ones. Earlier models and their scores are kept.
