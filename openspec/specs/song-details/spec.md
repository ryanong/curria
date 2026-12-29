# song-details Specification

## Purpose

One panel that shows the selected song the same way wherever songs are listed, so the user always finds its facts, tags, sound tags and sets in the same place.

## Requirements

### Requirement: Same panel in every song list
Selecting a song in Library, a personal tag, a sound tag or New songs MUST show it in the right panel with, in order: title, artist, its intensity shape, key, tempo, length, year, when it was added, where it came from, and its genre field. Only the part below these MAY differ by area.

#### Scenario: Same song, two areas
- **WHEN** the user selects Ke Ahi in Library and then in the FLOWING tag
- **THEN** the top of the panel is identical in both

### Requirement: Personal tags in the panel
Outside New songs, the panel MUST list the song's personal tags with how well each fits, each removable. It MUST list suggested personal tags with their likeness, each answerable with Yes, Partly or No. Typing in its search MUST turn the suggestions into the user's tags that match and the song does not have, ordered by likeness, including tags answered No, which MUST be marked No and answerable again.

#### Scenario: Answer a suggestion
- **WHEN** the panel suggests LYRICAL at 71% and the user answers Partly
- **THEN** the song is partly LYRICAL and LYRICAL moves to its tags

#### Scenario: Search tags
- **WHEN** the user types `st` in the personal tag search
- **THEN** STILL and STACATO are listed, most alike first

#### Scenario: Change a No
- **WHEN** a song was answered No for STILL, and the user types `still` and answers Yes
- **THEN** STILL was listed marked No, and the song is now STILL

### Requirement: Sound tags in the panel
Outside New songs, the panel MUST list the song's sound tags with their likeness, each removable, and suggested saved sound tags with their likeness, each addable. Typing in its search MUST list saved sound tags that match, ordered by likeness.

#### Scenario: Add a sound tag
- **WHEN** the panel suggests "female vocal" at 33% and the user adds it
- **THEN** the song has the "female vocal" sound tag

### Requirement: Sets in the panel
The panel MUST list the sets the song is in, with its section and place. Choosing one MUST open that set.

#### Scenario: Open a set
- **WHEN** the song is the sixth song of Sunday Wave's Middle and the user chooses it
- **THEN** Sunday Wave opens with the song selected

### Requirement: Confirming in New songs
In New songs, the bottom of the panel MUST show the song's suggested personal tags as tiles answerable with the number keys, and its sound tags as pills toggled with keys from the right hand, with Confirm and Later.

#### Scenario: Confirm with keys
- **WHEN** the user presses 1 for FLOWING and then Confirm
- **THEN** the song is FLOWING, is marked confirmed, and the next song is selected

### Requirement: Why a search found the song
While a search is shown in the Library, the panel MUST give the full reason a selected sound result was found, below the genre field. It MUST NOT show a reason for a song that is only a name match, or once the search is cleared.

#### Scenario: A sound result
- **WHEN** the user selects a sound result found as "58% like it · no pulse"
- **THEN** the panel shows that reason in full below the genre field

#### Scenario: Search cleared
- **WHEN** the user clears the search with that song still selected
- **THEN** the reason is gone and the rest of the panel is unchanged

### Requirement: Set the tempo in the panel
Choosing the tempo in the panel MUST let the user type a BPM or tap it, in every area. Return MUST save it, and Esc MUST leave it as it was. A number that is not from 30 to 300 MUST NOT be saved, and the panel MUST say why. When the user has set the tempo, the panel MUST offer "Use original". Selecting another song MUST close it without saving.

#### Scenario: Type a tempo
- **WHEN** a song shows 142, and the user chooses its tempo, types 71 and presses Return
- **THEN** the song shows 71, and its intensity shape changes to match

#### Scenario: Song without a tempo
- **WHEN** a song shows no tempo
- **THEN** its tempo can still be chosen and set

#### Scenario: Out of range
- **WHEN** the user types 7 and presses Return
- **THEN** nothing is saved, and the panel says a tempo is from 30 to 300 BPM

#### Scenario: Use original
- **WHEN** the user set 71 on a song measured at 142 and chooses "Use original"
- **THEN** the song shows 142 and "Use original" is gone

### Requirement: Tap the tempo
While the tempo is being set, a Tap button and the T key MUST each count a beat. From the fourth tap, the BPM of the taps so far MUST fill the field, rounded to a whole number, and be updated with each tap. A pause of more than 3 seconds MUST start the count again. Tapping MUST NOT save by itself, and MUST NOT pause or move the song that is playing.

#### Scenario: Tap along
- **WHEN** the user taps eight times, half a second apart
- **THEN** the field says 120, and the song's tempo changes only when they save

#### Scenario: Too few taps
- **WHEN** the user has tapped three times
- **THEN** the field has not changed

#### Scenario: Start again
- **WHEN** the user taps six times, waits 4 seconds, and taps again
- **THEN** the earlier taps no longer count
