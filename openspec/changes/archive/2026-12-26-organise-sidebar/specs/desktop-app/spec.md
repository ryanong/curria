# Spec Delta

## MODIFIED Requirements

### Requirement: Navigate between areas
The app MUST show a sidebar on every screen with a box to find sets and tags, then Library and New songs, then the user's sets in their folders, personal tags and sound tags each as a list, then Sources, then Settings. While a folder is shown on its own, only the box and that folder MUST be shown. New songs MUST show how many songs wait to be confirmed, set apart from other counts. Library MUST show how many songs the library has, and each personal tag and saved sound tag MUST show how many songs it has. The Sets, Personal tags and Sound tags headings MUST each offer a way to make a new one of their kind, and Sets a new folder too. Choosing a set or tag MUST open it. The open area MUST be marked. The app MUST open on Library. Moving MUST NOT interrupt running jobs or playback, and returning MUST show the area as it was left.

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

#### Scenario: New folder from the sidebar
- **WHEN** the user chooses New folder beside Sets and types "Gigs"
- **THEN** the folder Gigs is listed under Sets

### Requirement: Collapsible sidebar
The sidebar MUST collapse to icons and expand again, and MUST stay in view while the content scrolls. The choice MUST be kept when the app is reopened.

#### Scenario: Collapse
- **WHEN** the user collapses the sidebar
- **THEN** the content area widens and every destination is still reachable

#### Scenario: Folder while collapsed
- **WHEN** the sidebar is collapsed and the user chooses a folder's icon
- **THEN** the sidebar stays collapsed and shows that folder's contents as icons, under a back arrow
