# Spec Delta

## ADDED Requirements

### Requirement: Harness label
The card of a live opencode session SHALL show the label "opencode" on its meta line, also in privacy mode. Compact rows and Claude Code sessions SHALL NOT show a label. If the line is too narrow, the model name SHALL be shortened before the label.

#### Scenario: Card of an opencode session
- **WHEN** a live opencode session is shown as a card
- **THEN** its meta line has the label "opencode"

#### Scenario: Only Claude Code
- **WHEN** all sessions are Claude Code sessions
- **THEN** the screen looks the same as without opencode support

### Requirement: Latency for opencode sessions
A state change of an opencode session SHALL reach the screen as fast as the hook event of a Claude Code session, counted from when it was recorded.

#### Scenario: Permission prompt in opencode
- **WHEN** opencode asks for permission in a session whose card stays in the same slot
- **THEN** the card shows "PERMISSION" within 300 ms after it was recorded
