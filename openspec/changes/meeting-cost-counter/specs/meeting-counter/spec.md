# Spec Delta

## Purpose

Provides the live meeting counter: a stopwatch-style clock and ticking dollar amount for a named meeting, with per-grade headcount that can change while the meeting runs, plus pause, resume, finish and notes.

## ADDED Requirements

### Requirement: Create a meeting counter
The system SHALL let the user open a new counter, set a name or description, set the initial headcount per grade, and enter notes before starting. The name MUST be non-blank before the timer can be started. Notes are optional.

#### Scenario: Start requires a name
- **GIVEN** a new counter with a blank name
- **WHEN** the user tries to start the timer
- **THEN** the timer does not start and the name field shows an error

#### Scenario: Start with a name
- **GIVEN** a new counter named "Weekly sync" with 3 "Junior" and 1 "Senior"
- **WHEN** the user starts the timer
- **THEN** the clock begins at 00:00:00 and the cost begins counting at the combined rate of those four people

#### Scenario: Grades unavailable
- **GIVEN** no grades are defined in settings
- **WHEN** the user opens a new counter
- **THEN** the counter explains that grades are needed and links to the settings page

### Requirement: Freeze rates at start
The system SHALL copy the current grades and their hourly rates into a meeting when its timer starts. The counter MUST only offer headcount controls for the grades in that copy.

#### Scenario: Settings changed mid-meeting
- **GIVEN** a meeting is running
- **WHEN** the user adds a new grade in settings
- **THEN** the running meeting does not show the new grade

### Requirement: Adjust headcount during a meeting
The system SHALL provide `+` and `-` controls for each grade on the counter. Headcount SHALL NOT go below zero. Each change SHALL take effect from the moment it is made and SHALL be recorded with its time.

#### Scenario: Person joins late
- **GIVEN** a meeting has been running for 20 minutes with 0 "Exec"
- **WHEN** the user presses `+` on "Exec"
- **THEN** the "Exec" headcount becomes 1 and the cost rate increases by the "Exec" hourly rate from that moment
- **AND** cost already accrued is unchanged

#### Scenario: Person leaves
- **GIVEN** the "Exec" headcount is 1
- **WHEN** the user presses `-` on "Exec"
- **THEN** the headcount becomes 0 and the cost rate decreases accordingly from that moment

#### Scenario: Cannot go below zero
- **GIVEN** the "Junior" headcount is 0
- **WHEN** the user presses `-` on "Junior"
- **THEN** the headcount stays 0

#### Scenario: Headcount history is kept
- **WHEN** a meeting finishes after several headcount changes
- **THEN** the meeting retains each change with the grade, the direction and the time it occurred

### Requirement: Pause and resume
The system SHALL let the user pause a running meeting and resume a paused one. While paused, neither the clock nor the cost SHALL advance. Headcount MAY be changed while paused, and changes made then SHALL start affecting cost only after the meeting resumes.

#### Scenario: Pause stops the clock and cost
- **GIVEN** a meeting is running
- **WHEN** the user pauses it
- **THEN** the clock and dollar amount stop changing and the display indicates that it is paused

#### Scenario: Resume continues from the same totals
- **GIVEN** a meeting paused at 00:30:00 and $270.00
- **WHEN** the user resumes it 15 real minutes later
- **THEN** the clock continues from 00:30:00 and the dollars continue from $270.00

#### Scenario: Headcount changed while paused
- **GIVEN** a paused meeting
- **WHEN** the user presses `+` on "Junior" and then resumes
- **THEN** no cost accrues for the paused period and the new headcount counts from the moment of resume

### Requirement: Live ticking display
The system SHALL show, while a meeting is running, an elapsed clock in hours:minutes:seconds and a running dollar total, both updating visibly at least once per second without user interaction.

#### Scenario: Display ticks
- **GIVEN** a meeting is running with a burn rate above $0/hour
- **WHEN** one second passes
- **THEN** the clock advances by one second and the dollar total has increased

#### Scenario: Burn rate shown
- **WHEN** a meeting is running
- **THEN** the current headcount per grade and the current cost per hour are visible on the counter

### Requirement: Finish a meeting
The system SHALL let the user finish a running or paused meeting. Finishing SHALL stop the clock, fix the final elapsed time and cost, and record the meeting as complete.

#### Scenario: Finish a running meeting
- **GIVEN** a meeting is running at 00:45:00 and $405.00
- **WHEN** the user finishes it
- **THEN** the meeting is saved as finished with elapsed time 00:45:00 and cost $405.00 and no further changes to time, cost or headcount are possible

#### Scenario: Finish a paused meeting
- **GIVEN** a meeting is paused
- **WHEN** the user finishes it
- **THEN** the meeting is saved as finished with the totals as they were when paused

### Requirement: Meeting notes
The system SHALL provide a notes field on the counter. Notes SHALL be editable while the meeting is draft, running, paused or finished, and SHALL be saved with the meeting.

#### Scenario: Notes during a meeting
- **WHEN** the user types notes while the meeting is running
- **THEN** the notes are saved without pausing the timer

#### Scenario: Notes after finishing
- **GIVEN** a finished meeting
- **WHEN** the user edits its notes
- **THEN** the updated notes are saved and the time and cost are unchanged

### Requirement: One active meeting at a time
The system SHALL allow at most one unfinished meeting (running or paused) at a time. Navigating away from the counter SHALL NOT stop a running meeting, and the user SHALL be able to return to it from the home page.

#### Scenario: Leave the counter while running
- **GIVEN** a meeting is running
- **WHEN** the user navigates to the home page
- **THEN** the meeting keeps running and the home page offers a way back to it

#### Scenario: New counter blocked
- **GIVEN** an unfinished meeting exists
- **WHEN** the user looks for a way to start a new counter
- **THEN** the system directs the user to the unfinished meeting instead of creating a second one

### Requirement: Restore an unfinished meeting after restart
The system SHALL, when the app is relaunched with an unfinished meeting, restore it as paused. Elapsed time and cost SHALL be counted only up to the last change recorded before the app closed, and the user SHALL be able to resume or finish it.

#### Scenario: App closed while running
- **GIVEN** a meeting was running when the app was closed
- **WHEN** the app is relaunched later
- **THEN** the meeting is shown as paused with totals that do not include the time the app was closed
