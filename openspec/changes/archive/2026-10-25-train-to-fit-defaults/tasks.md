## 1. Defaults

- [x] 1.1 Change the `Train` flag defaults in `src/cli/mod.rs` to `--epochs 500` and `--lr 0.01`
- [x] 1.2 Add a CLI parsing test asserting the defaults and that explicit flags override them

- [x] 1.3 Add `examples/sweep_training.rs` and record the sweep result in design.md

## 2. Verify

- [x] 2.1 Run the test suite and clippy
- [x] 2.2 Run `curria train` with no flags on the library and confirm STACATO and STILL are reported ready
