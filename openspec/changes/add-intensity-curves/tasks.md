## 1. Measure

- [ ] 1.1 Write the intensity estimator over loudness and onsets per part, with tests for silence, steady noise, a track that gets louder, and a track shorter than 60 analysis frames
- [ ] 1.2 Produce it in the existing pass from the same decode and onsets, with a test that `AudioFeatures` is unchanged for a fixture file

## 2. Store

- [ ] 2.1 Add the `intensity_curves` table and repository, with a test that a library from before this change opens and reports no shapes
- [ ] 2.2 Plan analysis for tracks missing a current shape or current features, writing only what was needed, with a test that existing feature rows are unchanged and training still runs beforehand
- [ ] 2.3 Compare the shapes with the prototype on at least ten songs, including "Ascending, Dawn Sky" and "Portal to the Universe", and record the differences in `design.md`

## 3. Expose

- [ ] 3.1 Return the shape and overall intensity through the library API for a batch of tracks, with a test covering a track that has none
- [ ] 3.2 Report tracks needing a shape in `curria analyze`, and check its output on a copy of the library

## 4. Check

- [ ] 4.1 Run the full test suite, analyze a copy of the library, and record how long it took
