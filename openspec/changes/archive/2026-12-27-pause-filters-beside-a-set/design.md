# Design

## Decisions

### Pause the filters, not clear them
The user's choice is still there on return to the Library.

### Search again when the tag filter pauses or resumes
A search by feel returns only the closest 50 songs, so hits found within a tag cannot stand for those of the whole library, or the other way round. Without a tag filter nothing is searched again.
