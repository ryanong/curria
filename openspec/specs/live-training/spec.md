# live-training Specification

## Purpose
Keep what curria knows in step with the user's ratings: retrain, check readiness and refresh suggestions in the background while the user works.

## Requirements

### Requirement: Ratings update the model in the background
In the desktop app, a rating MUST lead to a new model trained on the current ratings, with a readiness check, without the user asking for it. The update MUST wait until the user pauses, so that ratings made in quick succession share one update. A rating made during an update MUST cause a model that includes it. The app MUST stay usable throughout, including while another long job runs.

#### Scenario: One answer
- **WHEN** the user rates one song and then pauses
- **THEN** the model in use is replaced by one trained on that rating, and each tag's readiness is measured again

#### Scenario: Several answers in a row
- **WHEN** the user rates ten songs without pausing
- **THEN** one update runs after the last of them

#### Scenario: Rating during an update
- **WHEN** the user rates a song while an update is running
- **THEN** the model that ends up in use includes that rating

### Requirement: A failed update keeps the previous model
When an update fails or is cancelled, the previous model, its verdicts and its suggestions MUST stay in use, no rating may be lost, and a failure MUST be shown to the user.

#### Scenario: Update fails
- **WHEN** an update cannot finish
- **THEN** the app says so, suggestions still come from the previous model, and the rating is saved

### Requirement: Unrated suggestions follow the newest model
After an update, a tag whose score clears its threshold on a song with no row for it MUST become an unrated suggestion, and an unrated suggestion whose score no longer clears its threshold MUST be withdrawn. Rated tags MUST NOT change.

#### Scenario: Suggestion withdrawn
- **WHEN** a song has an unrated STILL suggestion and the newest model scores it below the STILL threshold
- **THEN** the suggestion is gone

#### Scenario: Rating kept
- **WHEN** a song is rated partly STILL and the newest model scores it below the STILL threshold
- **THEN** the song is still partly STILL

### Requirement: Full check on request or when idle
The learning-curve measurement MUST run when the user asks for a full check, and when the app has been idle while ratings are newer than the last full check. An idle check MUST stop when the user returns. Until it runs, the last full check's findings MUST be shown with the date they were measured.

#### Scenario: User returns
- **WHEN** an idle full check is running and the user starts working
- **THEN** the check stops, and the previous findings remain
