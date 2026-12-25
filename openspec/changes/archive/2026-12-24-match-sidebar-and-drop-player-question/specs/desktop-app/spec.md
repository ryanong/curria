## MODIFIED Requirements

### Requirement: Navigate between areas
The app MUST show a sidebar on every screen with Library and New songs, then the user's sets, personal tags and sound tags each as a list, then Sources, then Settings. New songs MUST show how many songs wait to be confirmed, set apart from other counts. Library MUST show how many songs the library has, and each personal tag and saved sound tag MUST show how many songs it has. The Sets, Personal tags and Sound tags headings MUST each offer a way to make a new one of their kind. Choosing a set or tag MUST open it. The open area MUST be marked. The app MUST open on Library. Moving MUST NOT interrupt running jobs or playback, and returning MUST show the area as it was left.

#### Scenario: Returning to a search
- **WHEN** the user searches in Library, opens a personal tag, and returns
- **THEN** the search and its results are still there

#### Scenario: Open a set from the sidebar
- **WHEN** the user chooses "Sunday Wave" under Sets
- **THEN** the set opens and "Sunday Wave" is marked in the sidebar

#### Scenario: Open Settings
- **WHEN** the user chooses Settings at the bottom of the sidebar
- **THEN** the Settings screen opens and Settings is marked in the sidebar

#### Scenario: Tag sizes
- **WHEN** 412 songs carry FLOWING, fully or partly
- **THEN** the sidebar shows 412 beside FLOWING

#### Scenario: New tag from the sidebar
- **WHEN** the user chooses the `+` beside Personal tags
- **THEN** the personal tags open on making a new tag
