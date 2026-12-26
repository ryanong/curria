# Spec Delta

## ADDED Requirements

### Requirement: Use cases are invocable through the library
Syncing, ingest, analysis, training, classification, readiness, search and listing MUST each be callable through the library crate's public API. Each operation MUST return a typed result describing what it did, from which a client renders what it shows.

#### Scenario: A client trains a model
- **WHEN** a client opens a library and invokes training through the library API
- **THEN** it receives a result carrying the per-label verdicts, thresholds and training summary

## REMOVED Requirements

### Requirement: Use cases are invocable without the CLI
**Reason**: There is no command-line client to compare with.
**Migration**: Replaced by "Use cases are invocable through the library".
