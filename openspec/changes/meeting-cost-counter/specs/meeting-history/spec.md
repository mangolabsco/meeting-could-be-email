# Spec Delta

## Purpose

Provides the home page that summarises the total time and money spent across finished meetings, lists past meetings with their details, and is the entry point for starting a new counter.

## ADDED Requirements

### Requirement: Home page totals
The system SHALL show on the home page the total hours and total dollars across all finished meetings. The dollar total SHALL equal the sum of the finished meetings' final costs. Unfinished meetings SHALL NOT be included.

#### Scenario: Totals across meetings
- **GIVEN** finished meetings of 1h at $540.00 and 30m at $210.00
- **WHEN** the user opens the home page
- **THEN** it shows 1.5 hours total (1h 30m) and $750.00 total

#### Scenario: No meetings yet
- **GIVEN** no finished meetings
- **WHEN** the user opens the home page
- **THEN** it shows 0 hours and $0.00 and an empty-state message

#### Scenario: Active meeting not counted
- **GIVEN** a running meeting at $100.00
- **WHEN** the user views the home page
- **THEN** the totals do not include that meeting

### Requirement: Start a new counter from home
The system SHALL show a "New counter" action on the home page that opens a new meeting counter. When an unfinished meeting exists, the home page SHALL show that meeting with its live clock and cost and a way to return to it, in place of the new-counter action.

#### Scenario: New counter
- **GIVEN** no unfinished meeting
- **WHEN** the user selects "New counter"
- **THEN** the counter page opens for a new meeting

#### Scenario: Return to active meeting
- **GIVEN** a running meeting
- **WHEN** the user opens the home page
- **THEN** the home page shows that meeting ticking and lets the user open it

### Requirement: Past meeting list
The system SHALL list finished meetings on the home page, newest first, each showing its name, date, elapsed time and cost.

#### Scenario: Newest first
- **GIVEN** meetings finished on Monday and Tuesday
- **WHEN** the user opens the home page
- **THEN** the Tuesday meeting is listed above the Monday meeting

### Requirement: Meeting details
The system SHALL let the user open a finished meeting to see its name, notes, start and end times, elapsed time, total cost, a timeline of headcount changes, pauses and resumes, and the frozen rate per grade.

#### Scenario: View timeline
- **GIVEN** a finished meeting where an "Exec" joined at 20 minutes and left at 35 minutes
- **WHEN** the user opens its details
- **THEN** the timeline shows both headcount changes with their times and the frozen "Exec" rate
