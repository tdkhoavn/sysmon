//! "Launch at login": registers the app with the OS's login items.

use std::io;
use std::path::Path;

pub const APP_ID: &str = "guru.code9.sysmon";
pub const APP_NAME: &str = "Giám sát hệ thống";

/// Turns launching at login on or off for the executable at `exe`.
pub fn set_enabled(enabled: bool, exe: &Path) -> io::Result<()> {
    imp::set_enabled(enabled, exe)
}

/// The XDG autostart entry for Linux desktops.
pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={APP_NAME}\nExec=\"{}\" --hidden\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        exe.display()
    )
}

/// The launchd agent for macOS.
pub fn launch_agent(exe: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{APP_ID}</string>
  <key>ProgramArguments</key><array><string>{}</string><string>--hidden</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
        exe.display()
    )
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::fs;

    pub fn set_enabled(enabled: bool, exe: &Path) -> io::Result<()> {
        let dir = dirs::config_dir().ok_or(io::ErrorKind::NotFound)?.join("autostart");
        let file = dir.join(format!("{APP_ID}.desktop"));
        if enabled {
            fs::create_dir_all(&dir)?;
            fs::write(file, desktop_entry(exe))
        } else {
            remove(&file)
        }
    }

    fn remove(file: &Path) -> io::Result<()> {
        match fs::remove_file(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::fs;

    pub fn set_enabled(enabled: bool, exe: &Path) -> io::Result<()> {
        let dir = dirs::home_dir().ok_or(io::ErrorKind::NotFound)?.join("Library/LaunchAgents");
        let file = dir.join(format!("{APP_ID}.plist"));
        if enabled {
            fs::create_dir_all(&dir)?;
            fs::write(file, launch_agent(exe))
        } else {
            match fs::remove_file(file) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::process::Command;

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn set_enabled(enabled: bool, exe: &Path) -> io::Result<()> {
        let mut cmd = Command::new("reg");
        if enabled {
            let value = format!("\"{}\" --hidden", exe.display());
            cmd.args(["add", RUN_KEY, "/v", APP_ID, "/t", "REG_SZ", "/d", &value, "/f"]);
        } else {
            cmd.args(["delete", RUN_KEY, "/v", APP_ID, "/f"]);
        }
        let status = cmd.status()?;
        // Deleting a value that is not there fails; that is "off" already.
        if status.success() || !enabled { Ok(()) } else { Err(io::Error::other("reg add failed")) }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod imp {
    use super::*;
    pub fn set_enabled(_: bool, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_start_hidden() {
        let exe = Path::new("/opt/sysmon/sysmon");
        assert!(desktop_entry(exe).contains("Exec=\"/opt/sysmon/sysmon\" --hidden\n"));
        assert!(launch_agent(exe).contains("<string>/opt/sysmon/sysmon</string><string>--hidden</string>"));
    }
}
