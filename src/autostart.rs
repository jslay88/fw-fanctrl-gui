//! XDG autostart entry for launching at login.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "fw-fanctrl-gui.desktop";

/// Whether the app starts at login.
pub fn is_enabled() -> bool {
    AutostartEntry::for_current_user().is_ok_and(|entry| entry.is_enabled())
}

/// Creates or removes the autostart entry.
pub fn set_enabled(enabled: bool) -> io::Result<()> {
    AutostartEntry::for_current_user()?.set_enabled(enabled)
}

/// The app's entry in an XDG configuration directory.
struct AutostartEntry {
    path: PathBuf,
    executable: PathBuf,
}

impl AutostartEntry {
    fn new(config_dir: &Path, executable: PathBuf) -> Self {
        Self {
            path: config_dir.join("autostart").join(FILE_NAME),
            executable,
        }
    }

    fn for_current_user() -> io::Result<Self> {
        let config_dir = config_dir(env::var_os("XDG_CONFIG_HOME"), env::home_dir())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;
        let executable = match env::var_os("APPIMAGE") {
            Some(image) => image.into(),
            None => installed_path(env::current_exe()?),
        };
        Ok(Self::new(&config_dir, executable))
    }

    fn is_enabled(&self) -> bool {
        self.path.exists()
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        if enabled {
            let entry = desktop_entry(&self.executable)?;
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            return fs::write(&self.path, entry);
        }
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// The XDG base directory rules: a relative `XDG_CONFIG_HOME` is ignored.
fn config_dir(xdg_config_home: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg_config_home
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(".config")))
}

/// Undoes the suffix Linux appends to the path of a running executable whose
/// file was replaced, as a package upgrade does.
fn installed_path(executable: PathBuf) -> PathBuf {
    match executable
        .to_str()
        .and_then(|p| p.strip_suffix(" (deleted)"))
    {
        Some(original) if !executable.exists() => original.into(),
        _ => executable,
    }
}

fn desktop_entry(executable: &Path) -> io::Result<String> {
    let executable = executable
        .to_str()
        .filter(|path| !path.contains(char::is_control))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("cannot start {} at login", executable.display()),
            )
        })?;
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=fw-fanctrl-gui\n\
         Exec={}\n\
         StartupNotify=false\n\
         Terminal=false\n",
        exec_value(executable)
    ))
}

/// Encodes a program path as the value of an `Exec` key.
///
/// Backslashes are escaped twice: once for the quoted argument, and once more
/// because every string value in a desktop file is unescaped when it is read.
fn exec_value(program: &str) -> String {
    let program = program.replace('%', "%%");
    if !program.contains(|c: char| c.is_whitespace() || "\"'\\><~|&;$*?#()`".contains(c)) {
        return program;
    }
    let mut quoted = String::from("\"");
    for c in program.chars() {
        match c {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str(r"\\");
                quoted.push(c);
            }
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_writes_the_entry_and_disabling_removes_it() {
        let dir = tempfile::tempdir().unwrap();
        let entry = AutostartEntry::new(dir.path(), "/usr/bin/fw-fanctrl-gui".into());
        assert!(!entry.is_enabled());

        entry.set_enabled(true).unwrap();
        assert!(entry.is_enabled());
        assert_eq!(
            fs::read_to_string(dir.path().join("autostart/fw-fanctrl-gui.desktop")).unwrap(),
            "[Desktop Entry]\nType=Application\nVersion=1.0\nName=fw-fanctrl-gui\n\
             Exec=/usr/bin/fw-fanctrl-gui\n\
             StartupNotify=false\nTerminal=false\n"
        );

        entry.set_enabled(false).unwrap();
        assert!(!entry.is_enabled());
        entry.set_enabled(false).unwrap();
    }

    #[test]
    fn enabling_again_replaces_a_stale_entry() {
        let dir = tempfile::tempdir().unwrap();
        AutostartEntry::new(dir.path(), "/old/app".into())
            .set_enabled(true)
            .unwrap();
        let entry = AutostartEntry::new(dir.path(), "/new/app".into());
        entry.set_enabled(true).unwrap();
        let text = fs::read_to_string(&entry.path).unwrap();
        assert!(text.contains("\nExec=/new/app\n"));
        assert!(!text.contains("/old/app"));
    }

    #[test]
    fn failures_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("autostart"), "a file in the way").unwrap();
        let entry = AutostartEntry::new(dir.path(), "/usr/bin/app".into());
        assert!(entry.set_enabled(true).is_err());

        let error = desktop_entry(Path::new("/opt/a\nHidden=true")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn special_characters_in_the_program_are_quoted() {
        assert_eq!(exec_value("/opt/fan-ctl_1.0/app"), "/opt/fan-ctl_1.0/app");
        assert_eq!(exec_value("/opt/100%/app"), "/opt/100%%/app");
        assert_eq!(
            exec_value("/home/me/My Apps/fan.AppImage"),
            r#""/home/me/My Apps/fan.AppImage""#
        );
        assert_eq!(exec_value(r#"/a$b/"c"/d\e"#), r#""/a\\$b/\\"c\\"/d\\\\e""#);
    }

    #[test]
    fn config_dir_prefers_an_absolute_override() {
        let home = || Some(PathBuf::from("/home/me"));
        assert_eq!(config_dir(Some("/cfg".into()), home()), Some("/cfg".into()));
        for ignored in [None, Some("".into()), Some("cfg".into())] {
            assert_eq!(config_dir(ignored, home()), Some("/home/me/.config".into()));
        }
        assert_eq!(config_dir(None, None), None);
    }

    #[test]
    fn a_replaced_executable_resolves_to_its_installed_path() {
        assert_eq!(
            installed_path("/nonexistent/app (deleted)".into()),
            Path::new("/nonexistent/app")
        );
        assert_eq!(
            installed_path("/nonexistent/app".into()),
            Path::new("/nonexistent/app")
        );

        let dir = tempfile::tempdir().unwrap();
        let literal = dir.path().join("app (deleted)");
        fs::write(&literal, "").unwrap();
        assert_eq!(installed_path(literal.clone()), literal);
    }
}
