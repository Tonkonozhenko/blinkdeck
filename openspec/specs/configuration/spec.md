# configuration Specification

## Purpose

One optional file holds the settings of all displays.

## Requirements

### Requirement: Shared and per-display settings
The system SHALL read an optional configuration file. Idle timeout, blink limit and resume delay, idle and dormant thresholds, maximum finished sessions, cost display and privacy mode SHALL apply to all displays. The table `[turzx]` SHALL hold serial port, rotation, saturation and brightness levels (normal, idle, blink high and low) of the USB screen; the table `[ultrawide]` output name, saturation and brightness levels of the monitor. Missing keys SHALL use defaults.

#### Scenario: Different brightness
- **WHEN** the file sets `brightness = 30` in `[turzx]` only
- **THEN** the USB screen runs at 30 % and the monitor at its default of 100 %

#### Scenario: Hide cost
- **WHEN** cost display is off
- **THEN** no dollar amount appears on any display

#### Scenario: Privacy mode
- **WHEN** privacy mode is on
- **THEN** project names replace session titles everywhere, including finished sessions

### Requirement: Invalid settings
An invalid value SHALL stop startup with a message naming the key with its table and what is allowed. So SHALL a per-display key outside its table. Unknown keys SHALL be logged and ignored.

#### Scenario: Invalid value
- **WHEN** the file sets `brightness = 120` in `[ultrawide]`
- **THEN** the program exits with an error that names `ultrawide.brightness` and its allowed range

#### Scenario: Display key at the top level
- **WHEN** the file has `flip = true` at the top level
- **THEN** the program exits with an error that says it belongs in a table
