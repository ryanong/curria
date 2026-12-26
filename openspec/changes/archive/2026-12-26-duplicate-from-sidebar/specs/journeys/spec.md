## MODIFIED Requirements

### Requirement: Rename and duplicate a set
The set's menu MUST offer Rename, Duplicate and Delete set. A set's right-click menu in the sidebar MUST also offer Duplicate, whether or not the set is open. Duplicate MUST make a new set with the same sections and songs in the same order, named after the original, in the same folder, and open it.

#### Scenario: Duplicate
- **WHEN** the user duplicates "Sunday Wave"
- **THEN** a set "Sunday Wave copy" exists with the same sections and songs, and the original is unchanged

#### Scenario: Duplicate from the sidebar
- **WHEN** "Friday" is open and the user right-clicks "Sunday Wave" in the sidebar and chooses Duplicate
- **THEN** "Sunday Wave copy" opens, in the folder "Sunday Wave" is in
