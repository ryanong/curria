# Spec Delta

## ADDED Requirements

### Requirement: The desktop app builds apart from the library
The GUI MUST be built as its own binary in a separate workspace package that depends on the `curria` library crate. Building the library MUST NOT compile the GUI toolkit.

#### Scenario: Library build excludes the GUI toolkit
- **WHEN** `cargo build -p curria` is run
- **THEN** gpui and gpui-component are not compiled

## REMOVED Requirements

### Requirement: The desktop app is a separate binary
**Reason**: It was written around the command-line build.
**Migration**: Replaced by "The desktop app builds apart from the library".
