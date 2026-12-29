//! Writes the plugin into opencode's global plugin directory and removes it. opencode loads it from
//! there without an entry in its configuration.

use std::path::{Path, PathBuf};

use crate::hooks_install::{InstallError, Program, io};

const PLUGIN: &str = include_str!("plugin.js");

/// `<config dir>/plugins/<program>/index.js`.
pub fn plugin_file(config_dir: &Path, program: &Program) -> PathBuf {
    config_dir
        .join("plugins")
        .join(program.name)
        .join("index.js")
}

/// The plugin, recording to `state_dir`. The path is fixed here because a server started by an IDE
/// can have another environment.
fn plugin(program: &Program, state_dir: &Path) -> String {
    let dir = serde_json::Value::from(state_dir.to_string_lossy()).to_string();
    PLUGIN
        .replace("@PROGRAM@", program.name)
        .replace("\"@STATE_DIR@\"", &dir)
}

/// The file's content if it is ours, `None` if there is no file.
fn installed(path: &Path, program: &Program) -> Result<Option<String>, InstallError> {
    let text = match std::fs::read(path) {
        Ok(raw) => String::from_utf8_lossy(&raw).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(path)(e)),
    };
    if !text.starts_with(&format!("// Installed by {} ", program.name)) {
        let path = path.display();
        let e = format!("{path} is not from {}; move it away first", program.name);
        return Err(InstallError::Shape(e));
    }
    Ok(Some(text))
}

/// Returns whether anything changed.
pub fn install(
    config_dir: &Path,
    program: &Program,
    state_dir: &Path,
) -> Result<bool, InstallError> {
    let path = plugin_file(config_dir, program);
    let text = plugin(program, state_dir);
    if installed(&path, program)?.as_ref() == Some(&text) {
        return Ok(false);
    }
    std::fs::create_dir_all(path.parent().expect("has one")).map_err(io(&path))?;
    // atomically: a running opencode reloads the plugin as soon as it changes
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(io(&tmp))?;
    std::fs::rename(&tmp, &path).map_err(io(&path))?;
    Ok(true)
}

/// Returns whether there was something to remove.
pub fn uninstall(config_dir: &Path, program: &Program) -> Result<bool, InstallError> {
    let path = plugin_file(config_dir, program);
    if installed(&path, program)?.is_none() {
        return Ok(false);
    }
    std::fs::remove_file(&path).map_err(io(&path))?;
    // stays if the user put something else there
    let _ = std::fs::remove_dir(path.parent().expect("has one"));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: Program = Program {
        name: "monitor",
        former_names: &[],
        outer_wrappers: &[],
    };

    #[test]
    fn installs_updates_and_removes_only_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("plugins/other.js");
        std::fs::create_dir(dir.path().join("plugins")).unwrap();
        std::fs::write(&other, "// mine").unwrap();
        let state = Path::new("/s/it's \"here\"");
        let install = |state| install(dir.path(), &PROGRAM, state).unwrap();
        assert!(install(state));
        assert!(!install(state), "second run");
        let path = plugin_file(dir.path(), &PROGRAM);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(r#"const STATE_DIR = "/s/it's \"here\"""#));
        assert!(text.contains(r#"id: "monitor""#) && !text.contains('@'));
        assert!(install(Path::new("/elsewhere")), "update");

        assert!(uninstall(dir.path(), &PROGRAM).unwrap());
        assert!(!uninstall(dir.path(), &PROGRAM).unwrap());
        assert!(!path.parent().unwrap().exists() && other.exists());
    }

    #[test]
    fn leaves_a_foreign_file_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = plugin_file(dir.path(), &PROGRAM);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "// Installed by monitoring").unwrap();
        assert!(install(dir.path(), &PROGRAM, Path::new("/s")).is_err());
        assert!(uninstall(dir.path(), &PROGRAM).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "// Installed by monitoring"
        );
    }
}
