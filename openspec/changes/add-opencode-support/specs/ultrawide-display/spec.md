# Spec Delta

## ADDED Requirements

### Requirement: Harness label
Tiles and rows of the session list SHALL show the label "opencode" for opencode sessions, also in privacy mode. Claude Code sessions SHALL NOT show a label. A long model name SHALL be cut with an ellipsis so that the label stays readable.

#### Scenario: Mixed sessions
- **WHEN** one Claude Code and one opencode session are live
- **THEN** only the tile of the opencode session has the label

#### Scenario: Long name of a local model
- **WHEN** the model of an opencode session is `qwen3.8-flash-next-custom-sc117-iq3-s` and three columns are shown
- **THEN** the model name is cut, and label and tile borders are intact

### Requirement: Latency for opencode sessions
A state change of an opencode session SHALL be visible within 200 ms after it was recorded.

#### Scenario: Permission prompt in opencode
- **WHEN** a working opencode session asks for permission
- **THEN** its tile is filled red within 200 ms after it was recorded
