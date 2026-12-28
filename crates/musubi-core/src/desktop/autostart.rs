//! Starting with the computer, through the user's `Run` key. The registry itself is the
//! setting, so switching Musubi off in the Task Manager counts as well.

use std::path::Path;

use windows_registry::CURRENT_USER;

use crate::{Core, CoreError, Result};

const VALUE: &str = "Musubi";

/// What Windows runs at login: this program, without a window.
fn command(program: &Path) -> String {
    format!("\"{}\" gui --hidden", program.display())
}

fn failed(error: windows::core::Error) -> CoreError {
    CoreError::Io(std::io::Error::other(error.message()))
}

/// Takes Musubi out of what Windows starts at login. For the uninstaller, which has no
/// [`Core`]; nothing to remove is fine.
pub fn forget_autostart() {
    let base = musubi_store::paths::AUTOSTART_KEY;
    for key in [
        format!(r"{base}\Run"),
        format!(r"{base}\Explorer\StartupApproved\Run"),
    ] {
        if let Ok(key) = CURRENT_USER.options().write().open(key) {
            let _ = key.remove_value(VALUE);
        }
    }
}

impl Core {
    fn run_key(&self) -> String {
        format!(r"{}\Run", self.inner.paths.autostart_key)
    }

    /// Where the Task Manager and the Windows settings note what the user switched off.
    fn approved_key(&self) -> String {
        format!(
            r"{}\Explorer\StartupApproved\Run",
            self.inner.paths.autostart_key
        )
    }

    fn switched_off_in_windows(&self) -> bool {
        CURRENT_USER
            .open(self.approved_key())
            .and_then(|key| key.get_bytes(VALUE))
            // An odd first byte means off.
            .is_ok_and(|state| state.first().is_some_and(|byte| byte % 2 == 1))
    }

    /// Whether Musubi starts with the computer.
    pub fn autostart(&self) -> bool {
        CURRENT_USER
            .open(self.run_key())
            .and_then(|key| key.get_type(VALUE))
            .is_ok()
            && !self.switched_off_in_windows()
    }

    pub fn set_autostart(&self, on: bool) -> Result<()> {
        if on == self.autostart() {
            return Ok(());
        }
        if self.switched_off_in_windows() {
            CURRENT_USER
                .create(self.approved_key())
                .and_then(|key| key.remove_value(VALUE))
                .map_err(failed)?;
        }
        let run = CURRENT_USER.create(self.run_key()).map_err(failed)?;
        if on {
            run.set_string(VALUE, command(&std::env::current_exe()?))
        } else {
            run.remove_value(VALUE)
        }
        .map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoreOptions, Paths};

    #[test]
    fn the_command_starts_this_program_without_a_window() {
        assert_eq!(
            command(Path::new(r"C:\my apps\musubi.exe")),
            r#""C:\my apps\musubi.exe" gui --hidden"#
        );
    }

    #[tokio::test]
    async fn autostart_follows_the_registry() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(Paths::under(dir.path()).unwrap(), CoreOptions::default())
            .await
            .unwrap();
        assert!(!core.autostart());
        core.set_autostart(true).unwrap();
        core.set_autostart(true).unwrap();
        assert!(core.autostart());

        // The Task Manager keeps the entry and marks it as switched off.
        let approved = CURRENT_USER.create(core.approved_key()).unwrap();
        approved
            .set_bytes(VALUE, windows_registry::Type::Bytes, &[3, 0, 0, 0])
            .unwrap();
        assert!(!core.autostart());
        core.set_autostart(true).unwrap();
        assert!(core.autostart());

        core.set_autostart(false).unwrap();
        core.set_autostart(false).unwrap();
        assert!(!core.autostart());
        CURRENT_USER
            .remove_tree(&core.inner.paths.autostart_key)
            .unwrap();
    }
}
