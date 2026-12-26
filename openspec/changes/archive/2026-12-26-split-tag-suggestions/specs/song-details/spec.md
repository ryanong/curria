# Spec Delta

## MODIFIED Requirements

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
