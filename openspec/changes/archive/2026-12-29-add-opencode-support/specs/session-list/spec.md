# Spec Delta

## MODIFIED Requirements

### Requirement: Copy the resume command
A click on a session SHALL put `cd <resume directory> && claude --resume <session id>` on the clipboard, or `cd <directory> && opencode --session <session id>` for an opencode session, with both values quoted where a POSIX shell needs it. The row SHALL show "Copied" for 2 seconds. The dashboard SHALL NOT run the command. If no directory is known, the command SHALL lack the `cd` part.

#### Scenario: Copy
- **WHEN** the user clicks a session with id `7f3c` from `/home/u/shop`
- **THEN** pasting in another window gives `cd /home/u/shop && claude --resume 7f3c`, and the row shows "Copied"

#### Scenario: Directory with a space
- **WHEN** the directory is `/home/u/my shop`
- **THEN** running the pasted command in bash or zsh changes to that directory

#### Scenario: opencode session
- **WHEN** the user clicks an opencode session with id `ses_7f3c` from `/home/u/shop`
- **THEN** pasting in another window gives `cd /home/u/shop && opencode --session ses_7f3c`
