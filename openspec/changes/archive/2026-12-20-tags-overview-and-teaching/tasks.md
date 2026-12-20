# Tasks

## 1. Overview

- [x] 1.1 Lay out the Personal tags overview (status, reason, next step, ignored genres) in the unified frame, and verify `curria-gui/tests/teaching.rs` overview tests and by running the app

## 2. A tag's songs

- [x] 2.1 Show a tag's songs and suggestions least sure first with a Yes/Partly/No column and song details beside, and verify a state test for ordering and answering

## 3. New tag

- [x] 3.1 Move answers into the list with keys 1/2/3 advancing selection, remove the teach side panel, and verify `curria-gui/tests/new_tag.rs` updated for keys
- [x] 3.2 Show the Yes counter toward readiness with Finish later and Create tag, and verify the existing mixed-answers and finish-later tests pass

## 4. Rename and delete

- [x] 4.1 Add rename and delete tag use cases that queue genre rewrites, and verify library tests for rename collision, rename and delete with file genres updated

## 5. Integration

- [x] 5.1 Run `cargo test` and `openspec validate tags-overview-and-teaching --strict`, and verify both pass
