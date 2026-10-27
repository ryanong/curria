## Context

The defaults live only in the clap attributes on `Commands::Train` (`src/cli/mod.rs`). `TrainOptions` takes explicit values, and readiness reuses `options.epochs`, so changing the flag defaults changes both.

## Decisions

- **500 epochs at 0.01, weight decay unchanged at 0.01.** Chosen from a sweep (`examples/sweep_training.rs`) over epochs {250, 500, 1000, 2000, 4000} × learning rate {0.003, 0.01, 0.03} × weight decay {0.01, 0.1}. Each cell is the mean of 5 split seeds that exclude `SPLIT_SEED`, so the choice isn't tuned to the readiness held-out set.

  | Setting | Held-out log-loss | Top-1 | In-sample | Labels passing (0.5 cutoff) |
  |---|---|---|---|---|
  | 250 / 0.003 (near the old defaults) | 0.244 | 81.4% | 82.4% | 3, but STACATO recall only 58% |
  | **500 / 0.01 / wd 0.01** | **0.210** | 83.2% | 88.4% | 3 |
  | best cell: 250 / 0.03 / wd 0.1 | 0.209 | 83.3% | 88.5% | 3 |
  | 2000 / 0.01 (first proposal) | 0.234 | 83.7% | 92.7% | 3 |
  | 4000 / 0.03 | 0.349 | 82.8% | 97.8% | 3 |

  - **Picked from the flat region, not the single best cell.** Six cells are within 0.002 log-loss of the best, which is inside the variation between seeds. 500 / 0.01 is the one that changes only the CLI defaults and leaves the classifier's weight decay constant alone.
  - **Longer training overfits.** Top-1 stays flat at about 83–84% from 500 epochs up. Log-loss gets worse and the train/held-out gap widens. LYRICAL's recall rises with overtraining (up to 28%) while its precision stays around 40%. That's memorization, not learning, and LYRICAL never passes in any cell.
  - **Rejected alternative: early stopping on a validation split.** It would take yet another split from labels that are already scarce (LYRICAL has 81 examples).
  - **Rejected alternative: 2000 / 0.01,** the first proposal. It passes readiness, but it's past the optimum and costs 4× more.
- **Defaults stay in the CLI.** The library API keeps taking explicit values.

## Risks / Trade-offs

- [Training is about 5× slower] → A full train including readiness took 24 s on 917 tracks. With the real calibrated pipeline: FLOWING 89% / 84%, STACATO 86% / 96% and STILL 70% / 76% (recall / precision) are ready; LYRICAL stays not ready (22% / 80%).
- [The sweep uses the 0.5 cutoff, while production calibrates thresholds per label] → Task 2.2 confirms readiness with the real calibrated pipeline.
- [The settings were tuned on one library] → Re-run the sweep when the library grows; that's what the example is for.
