# Proposal

## Why

Sound tags can only be picked from 29 terms shipped with the app, each with a likeness threshold that the user cannot change. DJs listen for their own things, and what counts as "deep sub bass" differs between libraries. The listening model already reads any phrase, so users can describe a sound themselves and decide by ear which songs have it.

## What Changes

- **Users make sound tags from their own words.** They describe a sound, see songs from most to least alike, and drag a line to the last song that fits. Nothing is tagged until they save.
- **The fixed list of 29 goes.** Six suggestions ship to start from: four on the floor kick, deep sub bass, tribal drums, piano house, female vocals and ambient drone. A saved suggestion is an ordinary sound tag.
- **Every sound tag keeps its own line,** which the user can move later. A new version of the app never moves it.
- **Opening a sound tag is for browsing music.** Its Songs look like a personal tag's, without likeness figures or switches. Suggestions keeps its own tab. An Adjust button opens the line.
- **Some names are refused:** those of personal tags, those already used as a genre in the user's files, and those holding `;`, `,` or `/`. Otherwise saving a sound could take a genre the user typed out of their files.
- The separate Sounds screen, with its searchable list of terms, is replaced by the page for making a sound tag. The import review's sounds step uses it too.

Design preview: https://claude.ai/artifact/RW8ye93PfF4EeGddJuaPS6

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sound-tags`: made from the user's phrase, with a line that belongs to the tag; which names are refused
- `sounds-screen`: describing a sound, moving the line, and browsing a sound tag's songs
- `semantic-search`: an unwanted sound no longer refers to the vocabulary
- `import-review`: the sounds step uses the page for making a sound tag

## Impact

- **Code:** `src/sound_tags`, the library's sound tag API, the GUI's sounds screen and state, `tag_songs`, the query worker, the import review and `vet_sound_terms`.
- **Database:** one migration gives `sound_tags` a threshold. Saved sound tags are not carried over.
- **Files:** genres are written as today, when a sound tag is saved, adjusted, switched or removed.
- **The user's time:** listening to set the lines of the six suggestions.
- **Not included:** renaming a sound tag apart from its phrase, combining phrases, training on Yes and No answers, and turning a sound tag into a personal tag.
