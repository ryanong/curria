# Design

## Decisions

- **Duplicate by id.** The worker reads the set from the library instead of being handed the open one, so one command serves both menus. Edits are saved in order through the same queue, so a copy made after an edit has it.
- **Sets only.** Folders keep their own menu; duplicating a folder is not part of this change.
