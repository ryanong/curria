## 1. Settle the training set

- [ ] 1.1 Choose the held-out group by song identity, keeping copies together, with tests that adding a song moves no other song and that two copies share a side
- [ ] 1.2 On a copy of the library, record recall, precision and verdicts with unrated suggestions as negatives and left out, over at least five seeds, and write the result in `design.md`. Stop and ask the user if leaving them out is worse

## 2. Partly

- [ ] 2.1 Give fit 3 its own training role, with tests for each fit and for no fit
- [ ] 2.2 Train with a target and a weight per pair, with tests that a partly example is predicted between a yes and a no on separable data, and that a pair of weight 0 does not change the fit
- [ ] 2.3 Leave partly and unrated pairs out of recall, precision, thresholds, separability and example counts, with a test for each
- [ ] 2.4 Include partly songs in the label filter of search and list, with tests for fits 2, 3 and 4

## 3. Quick update

- [ ] 3.1 Migrate the model and readiness tables, with a test that a library from before this change opens with its models and verdicts intact
- [ ] 3.2 Add the quick check to training, with a test that it fits two models and stores verdicts without curves
- [ ] 3.3 Keep one quick model, removing its predecessor with its scores and verdicts, with a test that full models and their scores survive
- [ ] 3.4 Refresh unrated suggestions from the new model, with tests that ratings are unchanged and stale suggestions go
- [ ] 3.5 Show the last full check's trend and date beside quick verdicts in `curria readiness`, and check the output

## 4. Follow the user's ratings

- [ ] 4.1 Start an update two seconds after the last rating on its own worker, with tests that several quick ratings cause one update and that a rating during an update restarts it
- [ ] 4.2 Report updating, updated and failed to the UI, with a test that a failure leaves the previous model in use
- [ ] 4.3 Run the full check on request and after five idle minutes when ratings are newer than the last one, cancelling when the user returns, with a test for each

## 5. Check

- [ ] 5.1 Run the full test suite, then time a quick update on a copy of the library and record it in `design.md`
