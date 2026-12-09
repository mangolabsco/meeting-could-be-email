# Spec Delta

## Purpose

Defines how a meeting's elapsed time and dollar cost are derived from its recorded history of starts, pauses, resumes, headcount changes and finish, so that the numbers are exact and reproducible.

## ADDED Requirements

### Requirement: Cost accrues from headcount and frozen rates
The system SHALL calculate cost as the sum, over all running time, of the burn rate in effect multiplied by its duration. The burn rate at any moment is the sum over grades of headcount multiplied by that grade's hourly rate frozen at meeting start.

#### Scenario: Constant headcount
- **GIVEN** 5 "Junior" at $60.00/hour and 2 "Senior" at $120.00/hour
- **WHEN** the meeting runs for exactly one hour
- **THEN** the cost is $540.00

#### Scenario: Headcount changes mid-meeting
- **GIVEN** the headcount above runs for 1 hour, then 1 "Exec" at $300.00/hour joins and the meeting runs 30 more minutes
- **WHEN** the meeting is evaluated at 1 hour 30 minutes
- **THEN** the cost is $540.00 + ($840.00 x 0.5) = $960.00

#### Scenario: Zero headcount
- **GIVEN** a meeting is running with no people in any grade
- **WHEN** any amount of time passes
- **THEN** the cost remains $0.00 while the clock still advances

### Requirement: Paused time is excluded
The system SHALL exclude paused periods from both elapsed time and cost.

#### Scenario: Pause between running periods
- **GIVEN** a meeting at $540.00/hour runs 30 minutes, is paused for 15 minutes, then runs 30 minutes
- **WHEN** it is evaluated after the second running period
- **THEN** elapsed time is 1 hour and cost is $540.00

### Requirement: Cost is exact to the cent
The system SHALL calculate and store money as whole cents, and SHALL NOT use floating-point arithmetic for dollar amounts. The displayed and stored total SHALL be the exact accrued amount rounded once to the nearest cent, not a sum of individually rounded intervals.

#### Scenario: Sub-cent accrual
- **GIVEN** one person at $60.00/hour
- **WHEN** 1 second has elapsed
- **THEN** the total is $0.02 (1.67 cents rounded to the nearest cent)

#### Scenario: Many small intervals
- **GIVEN** a meeting with many short headcount changes
- **WHEN** the total cost is computed
- **THEN** it equals the exact accrued amount rounded once, and does not drift from rounding each interval

### Requirement: Cost is derived from history, not stored independently
The system SHALL compute a meeting's elapsed time and cost solely from its recorded history and frozen rates, so that evaluating the same history at the same instant always yields the same result.

#### Scenario: Repeatable result
- **GIVEN** a finished meeting
- **WHEN** its totals are computed on two different days
- **THEN** both computations produce identical elapsed time and cost

#### Scenario: Evaluate a running meeting at an instant
- **GIVEN** a running meeting
- **WHEN** totals are requested for a given current time
- **THEN** the open running period is included up to that time
