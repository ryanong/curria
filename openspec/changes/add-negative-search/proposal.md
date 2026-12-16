## Why

Curria's founding example is "find me something flowing and ethereal with no vocals", and search cannot do the last part. CLAP's text encoder sees the word "vocals" and largely ignores the "no", so the query finds more vocals. Typing a minus makes it worse, because the term is simply encoded with the rest.

Measured on the 1,011-track library with the query "flowing and ethereal". The rank is each track's position when the library is ordered by similarity to "vocals", over the 991 tracks compared (1 = most vocal):

| Search | Mean vocal rank of the top 10 |
|---|---|
| positive words only | 440 |
| "... with no vocals" | 198 |
| "... -vocals", today | 49 |
| "... -vocals", subtracted at half weight | 819 |

## What Changes

- A minus at the start of a word or quoted phrase marks it as unwanted: `-vocals`, `-"male voice"`.
- An unwanted term that is the name of a tag excludes the tracks the user has tagged with it: `-STILL`.
- Any other unwanted term lowers the rank of tracks that sound like it. It does not filter them out.
- Search reports how it read each unwanted term.
- **BREAKING**: a query containing a word that starts with a minus is no longer encoded as plain text.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `semantic-search`: queries accept unwanted terms, and ranking accounts for them.

## Impact

- **Code**: `src/search/` (query parsing and ranking) and `src/cli/search.rs`. The query syntax lives in the library, so the desktop app accepts it without a change of its own.
- **Data**: none. No new model, stored data or ingest.
- **Speed**: one more text encoding for each unwanted sound.
