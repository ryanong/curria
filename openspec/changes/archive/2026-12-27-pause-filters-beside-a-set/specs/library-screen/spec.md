# Spec Delta

## MODIFIED Requirements

### Requirement: Filters out of the way
The Every song, Untagged and Not in a set filters MUST sit behind one Filters button beside the search box. The filter for every song MUST be named "Every song", apart from All in the search box. The filters, the tag filter included, MUST apply only in the Library: beside a set they MUST hide nothing, and they MUST apply again back in the Library.

#### Scenario: Untagged
- **WHEN** the user opens Filters and chooses Untagged
- **THEN** both sections list only untagged songs

#### Scenario: A set opened with a filter on
- **WHEN** Not in a set is chosen in the Library and the user opens a set
- **THEN** the songs beside it include those in other sets, and Not in a set applies again back in the Library
