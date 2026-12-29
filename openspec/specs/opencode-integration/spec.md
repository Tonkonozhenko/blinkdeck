# opencode-integration Specification

## Purpose

Connects to opencode through its plugin interface, so that its sessions can be tracked like those of Claude Code, without
disturbing opencode or the user's settings.

## Requirements

### Requirement: Record opencode sessions
Once connected, the system SHALL record the state, title, directory, model, token usage, cost and changed lines of each opencode 2.x session that is active on this machine, whether its server was started by the terminal interface, as a background service or by an IDE.

#### Scenario: Session in an IDE
- **WHEN** an IDE runs its own opencode server and the user sends a prompt there
- **THEN** the session is recorded as working, with its project and title

#### Scenario: Two servers
- **WHEN** two opencode servers run and a session is active in each
- **THEN** both sessions are recorded

### Requirement: Never disturb opencode
A failure while recording SHALL NOT fail, block or noticeably delay an opencode session, and SHALL NOT show anything in its interface.

#### Scenario: State directory not writable
- **WHEN** the state directory cannot be written and the user sends a prompt in opencode
- **THEN** opencode answers as usual

### Requirement: No conversation text
Recorded data SHALL contain only titles, names, ids, paths of the session's directory, times and numbers. Text of prompts, replies, questions, tool input and tool output SHALL NOT be written to state files or logs.

#### Scenario: Shell command needs permission
- **WHEN** opencode asks for permission to run `rm secret.txt`
- **THEN** the action `shell` is recorded and the command is not

### Requirement: Connect opencode
`install-hooks` SHALL connect opencode if its configuration directory exists, without changing the user's opencode settings, and SHALL report it. Running it again SHALL change nothing unless the program brings a newer connection. It SHALL NOT overwrite a file that is not its own.

#### Scenario: First run
- **WHEN** opencode is set up and the user runs `install-hooks`
- **THEN** opencode sessions are recorded from the next opencode start at the latest, and `opencode.json` is unchanged

#### Scenario: Second run
- **WHEN** `install-hooks` runs twice
- **THEN** the second run reports that opencode is already connected

#### Scenario: opencode not set up
- **WHEN** opencode has no configuration directory
- **THEN** no opencode directory is created and Claude Code is connected as usual

### Requirement: Choose what to connect
`install-hooks` and `uninstall-hooks` SHALL accept `--only claude-code` or `--only opencode`, and then leave the other one untouched. Naming one that is not set up SHALL connect it anyway.

#### Scenario: Only opencode
- **WHEN** the user runs `install-hooks --only opencode`
- **THEN** opencode is connected and Claude Code's settings file is unchanged

### Requirement: Disconnect opencode
`uninstall-hooks` SHALL remove the connection to opencode and nothing else from its directories.

#### Scenario: Other plugins
- **WHEN** the user has another opencode plugin and runs `uninstall-hooks`
- **THEN** only this tool's plugin is gone
