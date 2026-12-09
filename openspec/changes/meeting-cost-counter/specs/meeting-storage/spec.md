# Spec Delta

## Purpose

Keeps the user's grade settings and meetings on their own machine so they survive restarts, without losing data to partial writes or unreadable files.

## ADDED Requirements

### Requirement: Local persistence
The system SHALL store grade settings and all meetings, including their full history of changes, in a local JSON file in the application's per-user data location. No network access SHALL be required.

#### Scenario: Data survives restart
- **GIVEN** the user has saved grades and finished a meeting
- **WHEN** the app is closed and relaunched
- **THEN** the grades, the meeting and the home page totals are unchanged

#### Scenario: First launch
- **WHEN** the app is launched and no data file exists
- **THEN** the app starts with no grades and no meetings and creates the file when data is first saved

### Requirement: Save on every change
The system SHALL persist each settings change and each meeting event (start, headcount change, pause, resume, finish, notes edit) when it happens, not only when the app closes.

#### Scenario: Headcount change persisted immediately
- **GIVEN** a running meeting
- **WHEN** the user presses `+` on "Junior" and the app is then force-quit
- **THEN** on relaunch the meeting history contains that headcount change

### Requirement: Safe writes
The system SHALL write data so that an interruption during a save leaves either the previous complete data or the new complete data on disk, never a partially written file.

#### Scenario: Interrupted save
- **WHEN** the app is terminated in the middle of a save
- **THEN** on relaunch the data file is readable and holds either the state before or after that save

### Requirement: Unreadable data is preserved
The system SHALL NOT overwrite or discard a data file it cannot read. It SHALL tell the user that stored data could not be loaded and keep the original file intact.

#### Scenario: Corrupt file
- **GIVEN** the data file contains invalid content
- **WHEN** the app is launched
- **THEN** the user is shown an error stating that data could not be loaded
- **AND** the original file is left unchanged on disk

### Requirement: Replaceable storage
The system SHALL keep its storage behind an interface that does not expose the file format to the rest of the app, so the JSON file can later be replaced by a database without changing meeting or settings behavior.

#### Scenario: Behavior independent of backend
- **GIVEN** two storage implementations that hold the same data
- **WHEN** the same sequence of user actions is performed against each
- **THEN** the observable results are identical
