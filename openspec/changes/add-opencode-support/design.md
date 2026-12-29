# Design

## Context

`Tracker` builds the activity model from three files of Claude Code: registry (who is live), hook events (state) and transcripts
(title, usage, history). opencode 2.x works differently. Observed on this PC and in the source of v2.4.4 (2026-12-27):

- A server process holds any number of sessions. It is the background service of the TUI, a private one (`--standalone`), or one per
  IDE (`opencode serve --port 0` under JetBrains' `air-session`; two were running). Ports are random and servers can have passwords.
- All servers share the SQLite database `~/.local/share/opencode/opencode.db`. Permission prompts and questions are only events in
  memory (`permission.asked`, `form.created`) and never reach the database.
- Plugins run inside each server, one instance per project directory ("location"), and receive the events of that location's sessions.
  Files under `~/.config/opencode/plugins/` load without an entry in `opencode.json`, and changes there are reloaded.

A probe plugin (plain JavaScript, no dependencies, isolated opencode home, fake model) confirmed for one turn with a file written and
a shell command that needs permission: `session.execution.started`, `session.renamed`, `session.step.started` (model),
`session.tool.success`, `permission.asked` / `permission.replied`, `session.usage.updated` (running totals of cost and tokens, including
the title request), the hook `experimental.idle`, then `session.execution.succeeded`. Creating a session through the API alone did
not load the plugin.

## Goals / Non-Goals

**Goals:**
- One place that merges harnesses, so displays need to know only a label and a resume command.
- The plugin never delays or breaks opencode and never writes prompt, response or tool text.

**Non-Goals:**
- A plugin interface for harnesses in our program. Two readers behind one model are enough.
- Backfilling sessions from before the plugin was installed.

## Decisions

1. **A plugin as the source.** It is the only source with permission prompts and works for every server, whoever started it.
   - *Database*: no prompts, private schema, and a new C dependency (SQLite).
   - *HTTP event stream*: every server has to be found, with random port and password; a second connection state to manage.
2. **The plugin writes one state file per session, not an event log.** `opencode/<session id>.json` in our state directory, replaced
   atomically (temporary file, `rename`). opencode has no transcript we could read for the rest, so the file has to hold everything
   anyway, and it needs no rotation. Fields: version, session id, server pid and its start time (`/proc/self/stat` field 22), title,
   directory, model, state, since, detail, start, last activity, ended, totals, and usage per local day (`days`).
   - Written at once when state, title or model change, and at the end of each step for usage.
   - A new location instance or a reloaded plugin continues from the existing file. If another server wrote it last, the plugin reads
     it again before changing it.
3. **States.**

   | opencode | State |
   | --- | --- |
   | session created | `idle` |
   | `session.execution.started` | `working` |
   | `permission.asked` until replied | `needs-permission`, detail = action (`shell`, `edit`) |
   | `form.created` until replied or cancelled | `waiting-input`, detail "question" |
   | execution succeeded, failed or interrupted | `waiting-input` |
   | interrupted with reason `shutdown` | unchanged; the server is ending |
   | ended with own background work (hook `experimental.idle`) | `working`, detail "N bg tasks" |
   | archived or deleted | finished |

   Idle and dormant thresholds are applied in Rust, as for Claude Code. `session.viewed` is not used as "the user has seen it": an open
   TUI sends it at once, and the display would never blink.
4. **"Live" means: the server process that last worked on the session is still running**, checked by pid and start time with the
   existing `is_alive`. opencode does not say whether a session is open in a TUI, and the background service outlives the TUI. A session
   left behind becomes idle and then dormant, like forgotten IDE sessions today. Start time is when this server first worked on it.
5. **Subagents count for their root session.** They are sessions with a `parentID`. Their prompts, activity, tokens, cost and lines go
   to the root; they get no tile. A prompt in a subagent has to reach the user.
6. **Cost as opencode reports it.** `session.usage.updated` carries running totals; the plugin adds the difference to the current day. The
   first value seen for an older session is the baseline: it counts for the session but not for today. Input tokens are uncached
   input plus cache writes, output includes reasoning, to match what we count for Claude Code. Local models cost $0.
7. **Lines from tool results**: `metadata.files[].additions/deletions` of `edit` and `patch`; for `write` the lines of a newly created file.
   Overwritten files and changes by shell commands are not counted, because opencode does not report them as numbers.
8. **Where it lives.** Module `claude_activity::opencode` with the reader (`store.rs`), the installer (`install.rs`) and `plugin.js`
   (`include_str!`). The state directory is passed in by the caller and written into the plugin as a string constant, because a server
   started by an IDE may have another environment. `display-config` puts it next to `limits_file`, like `models_dir`.
9. **Merging in `Tracker`.** `with_opencode(dir)`; `snapshot`, `sessions_of` and `daily_totals` add the sessions of the store. Thresholds and
   dormancy move into a function used for both. `Session` and `DaySession` get `harness: Harness { ClaudeCode, OpenCode }`. `remote`,
   `experiment` and `model_mismatch` stay false.
   - Displays wake early through `EventTail::has_new()`. The store gets the same check on the directory's modification time, which every
     `rename` changes. Both are combined, so the latency requirements hold for opencode too.
   - Files not written for 7 days are deleted at the start of a display, as with `models/`.
10. **No stopping.** SIGTERM would end all sessions of that server and, in an IDE, its agent host. `Harness::own_process()` decides
    whether `close` and the stop button are available. Interrupting through the plugin would need a channel from the display into
    opencode, which today only gets a file written by it.
11. **Label "opencode" as text** in the style of the "EXP" tag, no logo (trademark, and small icons are hard to read from afar). Claude Code
    sessions stay unmarked, so existing golden images do not change.
12. **Installing.** Target is `plugins/claude-external-display/index.js` under `$OPENCODE_CONFIG_DIR`, else `$XDG_CONFIG_HOME/opencode`,
    else `~/.config/opencode`. A harness counts as set up if its configuration directory exists. The first line marks the file as
    ours; without the mark the installer refuses to overwrite or delete it. `opencode.json` is not touched.

## Risks / Trade-offs

- [The plugin runs inside opencode] → No work before `setup` returns except subscribing; every handler catches its errors; writes are small
  and local. A test loads it in a real opencode with a failing state directory.
- [Hook `experimental.idle` may change or vanish] → Registered in its own `try`. Without it a session with background work shows as waiting.
- [Event names change in later versions] → Unknown fields are skipped in plugin and reader. opencode warns about unknown types in its log.
  The versions checked go into CLAUDE.md.
- [opencode 1.x has another plugin interface] → README names 2.x as required.
- [Two servers work on one session at the same time] → The last writer wins; the state corrects itself with the next event.
- [A crash leaves "working"] → The pid check makes the session finished, with the time of the last write as its end.
- [Text could leak into files] → The plugin copies named fields only. A test runs a turn with marker words and searches the state directory.
- [`install-hooks` now also writes to opencode's directory] → It prints what it did; `--only claude-code` prevents it.

## Migration Plan

Install the program, run `install-hooks`, restart the displays. Running opencode servers pick the plugin up by themselves; if one does not,
restart it. To go back, run `uninstall-hooks` with this version before installing an older one.
