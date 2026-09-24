# deduplication Specification

## Purpose

Define how the library detects and reports duplicate tracks at three
independent layers — exact file hash, metadata fingerprint, and embedding
similarity — and the non-destructive default that governs how, or whether,
detected duplicates are acted upon.

## Requirements

### Requirement: File hash deduplication
The dedup command MUST compute SHA256 hashes of all audio files and identify groups of files with identical hashes as exact duplicates.

#### Scenario: Exact duplicate detection
- **WHEN** `curria dedup` is run and two files are byte-for-byte identical
- **THEN** they are reported as exact duplicates in the dedup report

### Requirement: Metadata fingerprint deduplication
The dedup command MUST identify tracks with the same normalized artist + title as likely duplicates (same song, different format or encoding).

#### Scenario: Same song different format
- **WHEN** two tracks have identical normalized artist and title strings but different file extensions or paths
- **THEN** they are reported as metadata duplicates

### Requirement: Embedding similarity deduplication
The dedup command MUST compute pairwise cosine similarity between all track embeddings and report pairs with similarity above a configurable threshold (default: 0.97) as near-duplicates.

#### Scenario: Near-duplicate detection
- **WHEN** two tracks have different metadata but cosine similarity ≥ 0.97
- **THEN** they are reported as near-duplicates (possible alternate edits or re-encodes)

#### Scenario: Custom similarity threshold
- **WHEN** `curria dedup --similarity-threshold 0.95` is run
- **THEN** pairs with cosine similarity ≥ 0.95 are flagged

### Requirement: Non-destructive by default
The dedup command MUST never delete files automatically. It MUST always present a report of findings and require explicit user confirmation (interactive prompt or `--confirm` flag) before taking any action.

#### Scenario: Dry run by default
- **WHEN** `curria dedup` is run without `--confirm`
- **THEN** a report of all detected duplicate groups is printed, no files are modified or deleted

#### Scenario: Confirmed dedup
- **WHEN** `curria dedup --confirm` is run
- **THEN** the user is shown each duplicate group interactively and prompted to choose which copy to keep; only the user-confirmed duplicates are removed from the database (files on disk are NOT deleted)

### Requirement: Dedup report output
The dedup report MUST show each duplicate group with: file paths, file sizes, formats, BPM, title, artist, and the dedup layer that detected them (hash / metadata / embedding).

#### Scenario: Structured dedup report
- **WHEN** duplicates are found
- **THEN** each duplicate group is printed with all identifying information and the detection method
