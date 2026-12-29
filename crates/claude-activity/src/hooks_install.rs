//! Merge and remove a program's hook entries and status line wrapper in Claude Code's
//! `settings.json`.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

pub const HOOK_EVENTS: [&str; 7] = [
    "Notification",
    "PermissionRequest",
    "Stop",
    "UserPromptSubmit",
    "PreToolUse",
    "SessionStart",
    "SessionEnd",
];
pub const HOOK_TIMEOUT_S: u64 = 2;

/// The program to install: `<program> hook` and `<program> statusline [--wrap <command>]`.
#[derive(Debug, Clone, Copy)]
pub struct Program<'a> {
    /// File name of the executable; tells our entries from others.
    pub name: &'a str,
    /// Names of programs this one replaces. Entries under them are ours too; installing replaces
    /// them all by one.
    pub former_names: &'a [&'a str],
    /// Programs whose status line wrapper has to stay outside ours, because they only recognise
    /// it as the outermost command.
    pub outer_wrappers: &'a [&'a str],
}

impl Program<'_> {
    fn is(&self, exe: &str) -> bool {
        exe == self.name || self.former_names.contains(&exe)
    }

    /// `command` runs our hook, possibly after other words such as `env X=1`.
    fn is_hook_command(&self, command: &str) -> bool {
        shlex::split(command).is_some_and(|words| {
            words
                .windows(2)
                .any(|w| w[1] == "hook" && file_name(&w[0]).is_some_and(|n| self.is(n)))
        })
    }

    fn is_hook(&self, hook: &Value) -> bool {
        hook.get("command")
            .and_then(Value::as_str)
            .is_some_and(|c| self.is_hook_command(c))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("{0}")]
    Shape(String),
    #[error("{path}: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> InstallError + '_ {
    move |source| InstallError::Io {
        path: path.to_owned(),
        source,
    }
}

fn file_name(path: &str) -> Option<&str> {
    Path::new(path).file_name()?.to_str()
}

fn entry(command: &str) -> Value {
    json!({"type": "command", "command": command, "timeout": HOOK_TIMEOUT_S})
}

/// Put our hook on every event (idempotent). Returns how many entries were added or changed.
pub fn merge_hooks(
    settings: &mut Map<String, Value>,
    program: &Program,
    command: &str,
) -> Result<usize, InstallError> {
    if !program.is_hook_command(command) {
        // a second run would add it again, and nothing could remove it
        return Err(InstallError::Shape(format!(
            "the hook command has to run `{} hook`: {command}",
            program.name
        )));
    }
    let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or_else(|| InstallError::Shape("settings.json 'hooks' is not an object".into()))?;
    let mut changed = 0;
    for event in HOOK_EVENTS {
        let groups = hooks.entry(event).or_insert_with(|| json!([]));
        let groups = groups.as_array_mut().ok_or_else(|| {
            InstallError::Shape(format!("settings.json hooks.{event} is not a list"))
        })?;
        let mut found = false;
        groups.retain_mut(|g| {
            let Some(list) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let len = list.len();
            list.retain_mut(|h| {
                if !program.is_hook(h) {
                    return true;
                }
                if std::mem::replace(&mut found, true) {
                    return false; // several former programs were installed
                }
                let want = entry(command);
                if let (Some(obj), Some(want)) = (h.as_object_mut(), want.as_object())
                    && want.iter().any(|(k, v)| obj.get(k) != Some(v))
                {
                    // refresh path and timeout (e.g. the binary moved)
                    obj.extend(want.clone());
                    changed += 1;
                }
                true
            });
            changed += len - list.len();
            !list.is_empty() || len == 0
        });
        if !found {
            groups.push(json!({"hooks": [entry(command)]}));
            changed += 1;
        }
    }
    Ok(changed)
}

/// Remove our hook entries, and the groups and events this leaves empty. Returns how many were
/// removed.
pub fn remove_hooks(settings: &mut Map<String, Value>, program: &Program) -> usize {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return 0;
    };
    let mut removed = 0;
    hooks.retain(|_, groups| {
        let Some(list) = groups.as_array_mut() else {
            return true;
        };
        let before = removed;
        list.retain_mut(|g| {
            let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let len = hs.len();
            hs.retain(|h| !program.is_hook(h));
            removed += len - hs.len();
            !hs.is_empty() || len == 0
        });
        !list.is_empty() || removed == before
    });
    if removed > 0 && hooks.is_empty() {
        settings.remove("hooks");
    }
    removed
}

/// One `<exe> statusline [--wrap <command>]` around a status line command.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Layer {
    /// File name of the executable.
    name: String,
    /// `<exe> statusline` as written in the settings.
    text: String,
}

/// Split the outermost wrapper from what it wraps, or `None` when `command` is no wrapper.
fn split_layer(command: &str, program: &Program) -> Option<(Layer, Option<String>)> {
    let words = shlex::split(command)?;
    let [exe, sub, rest @ ..] = words.as_slice() else {
        return None;
    };
    let name = file_name(exe)?.to_owned();
    if sub != "statusline" {
        return None;
    }
    let ours = program.is(&name);
    let inner = match rest {
        [] => None,
        [flag, cmd] if flag == "--wrap" => Some(cmd.clone()),
        // further words belong to a command line somebody edited: only our own may lose them
        [flag, cmd, ..] if ours && flag == "--wrap" => Some(cmd.clone()),
        _ if ours => None,
        _ => return None,
    };
    let text = match inner {
        Some(_) => command.split("--wrap").next()?.trim(),
        None => command.trim(),
    };
    // reuse the original spelling (`~`, `$HOME`), but only if it was cut at the right place
    let cut_right = shlex::split(text).is_some_and(|t| t.as_slice() == [exe.as_str(), sub]);
    (cut_right || ours).then(|| {
        let text = text.to_owned();
        (Layer { name, text }, inner)
    })
}

/// All wrappers around a status line command, outermost first, and the command itself.
fn split_layers(command: &str, program: &Program) -> (Vec<Layer>, Option<String>) {
    let mut layers = Vec::new();
    let mut inner = Some(command.to_owned());
    while let Some((layer, next)) = inner.as_deref().and_then(|c| split_layer(c, program)) {
        layers.push(layer);
        inner = next;
    }
    (layers, inner)
}

fn join_layers(layers: &[Layer], inner: Option<String>) -> Option<String> {
    layers.iter().rev().fold(inner, |inner, layer| {
        Some(match inner {
            Some(cmd) => format!("{} --wrap {}", layer.text, quote(&cmd)),
            None => layer.text.clone(),
        })
    })
}

fn quote(s: &str) -> String {
    shlex::try_quote(s).map_or_else(|_| s.to_owned(), |q| q.into_owned())
}

/// Route the status line through `wrapper` (`<exe> statusline`), keeping the user's command.
///
/// Our layer goes inside those of [`Program::outer_wrappers`]; an existing one is updated.
pub fn wrap_statusline(
    settings: &mut Map<String, Value>,
    program: &Program,
    wrapper: &str,
) -> bool {
    let obj = match settings.get_mut("statusLine") {
        None => {
            settings.insert(
                "statusLine".into(),
                json!({"type": "command", "command": wrapper}),
            );
            return true;
        }
        Some(Value::Object(obj)) => obj,
        Some(_) => return false,
    };
    let Some(cmd) = obj
        .get("command")
        .and_then(Value::as_str)
        .filter(|c| !c.trim().is_empty())
    else {
        return false;
    };
    let (old, inner) = split_layers(cmd, program);
    let present = old.iter().position(|l| program.is(&l.name));
    if present.is_none() && obj.get("type").and_then(Value::as_str) != Some("command") {
        return false; // unknown shape: leave it alone
    }
    let mut layers: Vec<Layer> = old
        .iter()
        .filter(|l| !program.is(&l.name))
        .cloned()
        .collect();
    let after_outer = layers
        .iter()
        .rposition(|l| program.outer_wrappers.contains(&l.name.as_str()))
        .map_or(0, |i| i + 1);
    let at = present.unwrap_or(0).max(after_outer);
    layers.insert(
        at,
        Layer {
            name: program.name.to_owned(),
            text: wrapper.to_owned(),
        },
    );
    if layers == old {
        return false;
    }
    let new = join_layers(&layers, inner);
    obj.insert("command".into(), new.into());
    true
}

/// Remove our wrapper, wherever in a chain of wrappers it is, and keep the rest.
pub fn unwrap_statusline(settings: &mut Map<String, Value>, program: &Program) -> bool {
    let Some(Value::Object(obj)) = settings.get_mut("statusLine") else {
        return false;
    };
    let Some(cmd) = obj.get("command").and_then(Value::as_str) else {
        return false;
    };
    let (mut layers, inner) = split_layers(cmd, program);
    let before = layers.len();
    layers.retain(|l| !program.is(&l.name));
    if layers.len() == before {
        return false;
    }
    match join_layers(&layers, inner) {
        Some(cmd) => {
            obj.insert("command".into(), cmd.into());
        }
        None => {
            settings.remove("statusLine");
        }
    }
    true
}

fn load(path: &Path) -> Result<Map<String, Value>, InstallError> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let text = std::fs::read_to_string(path).map_err(io(path))?;
    match serde_json::from_str(&text).map_err(|source| InstallError::Json {
        path: path.to_owned(),
        source,
    })? {
        Value::Object(m) => Ok(m),
        _ => Err(InstallError::Shape(format!(
            "{} is not a JSON object",
            path.display()
        ))),
    }
}

/// Copy `path` to `<path>.<program>-bak-<time>`, never over an earlier backup.
fn back_up(path: &Path, name: &str, program: &Program) -> Result<PathBuf, InstallError> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let first = format!("{name}.{}-bak-{stamp}", program.name);
    let backup = std::iter::once(first.clone())
        .chain((2..).map(|n| format!("{first}-{n}")))
        .map(|n| path.with_file_name(n))
        .find(|p| !p.exists())
        .expect("endless names");
    std::fs::copy(path, &backup).map_err(io(&backup))?;
    Ok(backup)
}

/// Back up the old file (if any) and replace it atomically, keeping its permissions. A symbolic
/// link stays one: the file it points to is replaced.
fn write(
    path: &Path,
    data: &Map<String, Value>,
    program: &Program,
) -> Result<Option<PathBuf>, InstallError> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backup = match path.exists() {
        true => Some(back_up(path, &name, program)?),
        false => None,
    };
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let tmp = target.with_file_name(format!(".{name}.{}-tmp", program.name));
    let mut text = serde_json::to_string_pretty(data).map_err(|source| InstallError::Json {
        path: tmp.clone(),
        source,
    })?;
    text.push('\n');
    let _ = std::fs::remove_file(&tmp); // left by a crash, maybe with other permissions
    // the settings can hold secrets: nobody else may read the new file before it has its mode
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .map_err(io(&tmp))?;
    if let Ok(meta) = std::fs::metadata(&target) {
        std::fs::set_permissions(&tmp, meta.permissions()).map_err(io(&tmp))?;
    }
    std::fs::rename(&tmp, &target).map_err(io(&target))?;
    Ok(backup)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Hook entries added, updated or removed.
    pub hooks: usize,
    /// The status line was wrapped or unwrapped.
    pub statusline: bool,
    pub backup: Option<PathBuf>,
}

/// Install `hook_command` on every event and, unless `statusline` is `None`, wrap the status line.
pub fn install(
    settings: &Path,
    program: &Program,
    hook_command: &str,
    statusline: Option<&str>,
) -> Result<Outcome, InstallError> {
    let mut data = load(settings)?;
    let hooks = merge_hooks(&mut data, program, hook_command)?;
    let wrapped = statusline.is_some_and(|w| wrap_statusline(&mut data, program, w));
    let backup = if hooks > 0 || wrapped {
        write(settings, &data, program)?
    } else {
        None
    };
    Ok(Outcome {
        hooks,
        statusline: wrapped,
        backup,
    })
}

pub fn uninstall(settings: &Path, program: &Program) -> Result<Outcome, InstallError> {
    let mut data = load(settings)?;
    let hooks = remove_hooks(&mut data, program);
    let unwrapped = unwrap_statusline(&mut data, program);
    let backup = if hooks > 0 || unwrapped {
        write(settings, &data, program)?
    } else {
        None
    };
    Ok(Outcome {
        hooks,
        statusline: unwrapped,
        backup,
    })
}

/// `<this executable> <sub>`, shell-quoted, for settings.json.
pub fn self_command(program: &Program, sub: &str) -> String {
    let exe = std::env::current_exe().map_or_else(
        |_| program.name.into(),
        |p| p.to_string_lossy().into_owned(),
    );
    format!("{} {sub}", quote(&exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: Program = Program {
        name: "monitor",
        former_names: &["old-monitor"],
        outer_wrappers: &["outer"],
    };
    const CMD: &str = "/home/u/.cargo/bin/monitor hook";
    const WRAP: &str = "/home/u/.cargo/bin/monitor statusline";

    fn read(p: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn install_is_idempotent_and_keeps_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let original = json!({
            "statusLine": {"type": "command", "command": "ccstatusline"},
            "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "notify-send done"}]}]},
        });
        std::fs::write(&p, original.to_string()).unwrap();

        let out = install(&p, &PROGRAM, CMD, None).unwrap();
        assert_eq!(out.hooks, HOOK_EVENTS.len());
        assert_eq!(read(out.backup.as_ref().unwrap()), original);

        let data = read(&p);
        assert_eq!(data["statusLine"], original["statusLine"]);
        let stop: Vec<&str> = data["hooks"]["Stop"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["hooks"].as_array().unwrap())
            .map(|h| h["command"].as_str().unwrap())
            .collect();
        assert_eq!(stop, ["notify-send done", CMD]);
        for event in HOOK_EVENTS {
            let ours = data["hooks"][event]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|g| g["hooks"].as_array().unwrap());
            assert_eq!(
                ours.filter(|h| h["command"] == CMD && h["timeout"] == 2)
                    .count(),
                1
            );
        }

        assert_eq!(
            install(&p, &PROGRAM, CMD, None).unwrap(),
            Outcome {
                hooks: 0,
                statusline: false,
                backup: None
            }
        );
        assert_eq!(read(&p), data);
    }

    #[test]
    fn uninstall_restores_previous_shape() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let original = json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "notify-send done"}]}]}, "x": 1});
        std::fs::write(&p, original.to_string()).unwrap();
        install(&p, &PROGRAM, CMD, Some(WRAP)).unwrap();
        let out = uninstall(&p, &PROGRAM).unwrap();
        assert_eq!((out.hooks, out.statusline), (HOOK_EVENTS.len(), true));
        assert_eq!(read(&p), original);
    }

    #[test]
    fn install_creates_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let out = install(&p, &PROGRAM, CMD, None).unwrap();
        assert_eq!((out.hooks, out.backup), (HOOK_EVENTS.len(), None));
        assert_eq!(uninstall(&p, &PROGRAM).unwrap().hooks, HOOK_EVENTS.len());
        assert_eq!(read(&p), json!({}));
    }

    #[test]
    fn reinstall_from_moved_binary_updates_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let original = json!({
            "model": "opus",
            "statusLine": {"type": "command", "command": "ccstatusline", "padding": 0},
        });
        std::fs::write(&p, serde_json::to_string_pretty(&original).unwrap()).unwrap();
        install(
            &p,
            &PROGRAM,
            "/old/bin/old-monitor hook",
            Some("/old/bin/old-monitor statusline"),
        )
        .unwrap();

        let out = install(&p, &PROGRAM, CMD, Some(WRAP)).unwrap();
        assert_eq!((out.hooks, out.statusline), (HOOK_EVENTS.len(), true));
        let data = read(&p);
        let keys: Vec<&String> = data.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "statusLine", "hooks"]); // key order kept
        assert_eq!(
            data["statusLine"],
            json!({"type": "command", "command": format!("{WRAP} --wrap ccstatusline"), "padding": 0})
        );
        for event in HOOK_EVENTS {
            assert_eq!(
                data["hooks"][event],
                json!([{"hooks": [{"type": "command", "command": CMD, "timeout": 2}]}])
            );
        }
        assert_eq!(install(&p, &PROGRAM, CMD, Some(WRAP)).unwrap().backup, None); // idempotent

        uninstall(&p, &PROGRAM).unwrap();
        assert_eq!(read(&p), original);
    }

    #[test]
    fn wraps_commands_that_need_quoting() {
        let mut s = Map::new();
        s.insert(
            "statusLine".into(),
            json!({"type": "command", "command": "npx ccstatusline@latest --x 'a b'"}),
        );
        assert!(wrap_statusline(&mut s, &PROGRAM, WRAP));
        assert!(!wrap_statusline(&mut s, &PROGRAM, WRAP));
        assert!(unwrap_statusline(&mut s, &PROGRAM));
        assert_eq!(
            s["statusLine"]["command"],
            "npx ccstatusline@latest --x 'a b'"
        );
    }

    #[test]
    fn one_entry_replaces_those_of_all_former_programs() {
        let program = Program {
            former_names: &["old-monitor", "older-monitor"],
            ..PROGRAM
        };
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let hook = |command: &str| json!({"hooks": [{"type": "command", "command": command, "timeout": 2}]});
        let line =
            "/x/older-monitor statusline --wrap \"/x/old-monitor statusline --wrap 'my line'\"";
        let former = json!([
            hook("/x/older-monitor hook"),
            hook("mine"),
            hook("/x/old-monitor hook")
        ]);
        let mut settings = json!({"statusLine": {"type": "command", "command": line}});
        for event in HOOK_EVENTS {
            settings["hooks"][event] = former.clone();
        }
        std::fs::write(&p, settings.to_string()).unwrap();

        // seven replaced and seven removed
        let out = install(&p, &program, CMD, Some(WRAP)).unwrap();
        assert_eq!((out.hooks, out.statusline), (2 * HOOK_EVENTS.len(), true));
        let data = read(&p);
        for event in HOOK_EVENTS {
            assert_eq!(data["hooks"][event], json!([hook(CMD), hook("mine")]));
        }
        assert_eq!(
            data["statusLine"]["command"],
            format!("{WRAP} --wrap 'my line'")
        );
        assert_eq!(install(&p, &program, CMD, Some(WRAP)).unwrap().backup, None);
    }

    /// The status line command after `change`, or `None` when there is no status line.
    fn after(command: &str, change: impl Fn(&mut Map<String, Value>) -> bool) -> Option<String> {
        let mut s = Map::new();
        s.insert(
            "statusLine".into(),
            json!({"type": "command", "command": command}),
        );
        let changed = change(&mut s);
        let new = s
            .get("statusLine")
            .map(|l| l["command"].as_str().unwrap().to_owned());
        assert_eq!(changed, new.as_deref() != Some(command));
        new
    }

    #[test]
    fn wrapper_goes_inside_the_outer_one() {
        let ours = format!("{WRAP} --wrap 'my line'");
        let quoted = quote(&ours);
        let cases = [
            ("my line", ours.clone()),
            (
                "~/bin/outer statusline --wrap 'my line'",
                format!("~/bin/outer statusline --wrap {quoted}"),
            ),
            (
                "outer statusline",
                format!("outer statusline --wrap '{WRAP}'"),
            ),
            // ours from an old path, at the right place and outside
            (
                "outer statusline --wrap \"/old/monitor statusline --wrap 'my line'\"",
                format!("outer statusline --wrap {quoted}"),
            ),
            (
                "/old/monitor statusline --wrap \"outer statusline --wrap 'my line'\"",
                format!("outer statusline --wrap {quoted}"),
            ),
            // an unknown program is an ordinary command
            (
                "other statusline",
                format!("{WRAP} --wrap 'other statusline'"),
            ),
            (
                "outer statusline --wrap x 2>/dev/null",
                format!("{WRAP} --wrap 'outer statusline --wrap x 2>/dev/null'"),
            ),
        ];
        for (before, want) in cases {
            let install = |s: &mut Map<String, Value>| wrap_statusline(s, &PROGRAM, WRAP);
            assert_eq!(after(before, install), Some(want.clone()), "{before}");
            assert_eq!(after(&want, install), Some(want.clone()), "again: {want}");
        }
    }

    #[test]
    fn unwraps_at_any_depth() {
        let uninstall = |s: &mut Map<String, Value>| unwrap_statusline(s, &PROGRAM);
        let ours = format!("{WRAP} --wrap 'my line'");
        for outer in ["~/bin/outer statusline", "other statusline"] {
            assert_eq!(
                after(&format!("{outer} --wrap {}", quote(&ours)), uninstall),
                Some(format!("{outer} --wrap 'my line'"))
            );
            assert_eq!(
                after(&format!("{outer} --wrap '{WRAP}'"), uninstall).as_deref(),
                Some(outer)
            );
        }
        assert_eq!(after(WRAP, uninstall), None);
        let foreign = "outer statusline --wrap 'my line'";
        assert_eq!(after(foreign, uninstall).as_deref(), Some(foreign));
    }

    #[test]
    fn uninstall_keeps_empty_entries_of_others() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let original =
            json!({"hooks": {"PostToolUse": [], "Stop": [{"matcher": "", "hooks": []}]}});
        std::fs::write(&p, original.to_string()).unwrap();
        install(&p, &PROGRAM, CMD, None).unwrap();
        uninstall(&p, &PROGRAM).unwrap();
        assert_eq!(read(&p), original);
    }

    #[test]
    fn recognises_quoted_paths_and_refuses_other_commands() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let quoted = "'/home/u/my tools/monitor' hook";
        install(&p, &PROGRAM, quoted, None).unwrap();
        assert_eq!(install(&p, &PROGRAM, quoted, None).unwrap().hooks, 0);
        let before = read(&p);
        for cmd in ["outer hook", "my-monitor hook", "monitor hooks"] {
            assert!(install(&p, &PROGRAM, cmd, None).is_err(), "{cmd}");
        }
        assert_eq!(read(&p), before);
        assert_eq!(uninstall(&p, &PROGRAM).unwrap().hooks, HOOK_EVENTS.len());
    }

    #[test]
    fn keeps_links_permissions_and_every_backup() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (real, link) = (
            dir.path().join("real.json"),
            dir.path().join("settings.json"),
        );
        std::fs::write(&real, r#"{"x": 1}"#).unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let first = install(&link, &PROGRAM, CMD, None).unwrap().backup.unwrap();
        let second = uninstall(&link, &PROGRAM).unwrap().backup.unwrap();
        assert_ne!(first, second); // also within one second
        assert_eq!(read(&first), json!({"x": 1}));
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(read(&real), json!({"x": 1}));
        let mode = std::fs::metadata(&real).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[test]
    fn leaves_invalid_settings_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        for text in ["{ not json", "[]", r#"{"hooks": []}"#] {
            std::fs::write(&p, text).unwrap();
            assert!(install(&p, &PROGRAM, CMD, Some(WRAP)).is_err());
            assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
