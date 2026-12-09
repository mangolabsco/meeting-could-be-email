# Spec Delta

## Purpose

Lets the user define the grades (job levels) that attend meetings and the hourly cost of each, so meeting cost can be calculated from who is present.

## ADDED Requirements

### Requirement: Manage grades and hourly rates
The system SHALL provide a settings page where the user can add, rename, change the hourly rate of, and delete grades. Each grade has a name and a rate in dollars per hour.

#### Scenario: Add a grade
- **WHEN** the user adds a grade named "Senior" with a rate of 120.00
- **THEN** the grade "Senior" appears in the grade list at $120.00/hour

#### Scenario: Edit a rate
- **WHEN** the user changes the rate of "Senior" from 120.00 to 135.50
- **THEN** the grade list shows "Senior" at $135.50/hour

#### Scenario: Delete a grade
- **WHEN** the user deletes the grade "Senior"
- **THEN** "Senior" no longer appears in the grade list

#### Scenario: No grades defined initially
- **WHEN** the app is launched for the first time
- **THEN** the grade list is empty and the settings page invites the user to add a grade

### Requirement: Validate grade input
The system SHALL reject a grade whose name is empty or duplicates an existing grade name (compared case-insensitively), and SHALL reject a rate that is negative, not a number, or has more than two decimal places.

#### Scenario: Empty name rejected
- **WHEN** the user tries to save a grade with a blank name
- **THEN** the grade is not saved and an error is shown next to the name field

#### Scenario: Duplicate name rejected
- **GIVEN** a grade named "Senior" exists
- **WHEN** the user tries to add a grade named "senior"
- **THEN** the grade is not saved and an error says the name is already in use

#### Scenario: Invalid rate rejected
- **WHEN** the user enters a rate of -5 or "abc" or 10.999
- **THEN** the grade is not saved and an error is shown next to the rate field

#### Scenario: Zero rate allowed
- **WHEN** the user saves a grade with a rate of 0
- **THEN** the grade is saved

### Requirement: Settings changes do not affect existing meetings
The system SHALL apply grade and rate changes only to meetings started after the change. Meetings already started, whether running, paused or finished, SHALL keep the grades and rates they had when they started.

#### Scenario: Rate edited during a running meeting
- **GIVEN** a meeting is running with "Senior" at $120.00/hour
- **WHEN** the user changes "Senior" to $200.00/hour in settings
- **THEN** the running meeting keeps counting at $120.00/hour for "Senior"
- **AND** the next meeting started uses $200.00/hour

#### Scenario: Grade deleted after meetings exist
- **GIVEN** a finished meeting included people of grade "Senior"
- **WHEN** the user deletes "Senior" in settings
- **THEN** that meeting still shows its original "Senior" headcount and cost
