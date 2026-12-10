//! The program starts itself when the user logs in.
//!
//! Windows keeps the programs that start with the user in the registry of
//! that user; macOS keeps them as an agent of the user that launchd starts
//! when the user logs in. Neither needs rights of an administrator. The other
//! systems have nothing yet: the switch says so instead of pretending.

/// The name of the program in the login items of the system.
///
/// Only Windows has login items so far, so the name is read there and in the
/// tests; on the other systems nothing reads it.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const VALUE_NAME: &str = "ClashHub";

/// The command the login item runs.
///
/// The path of the program is in quotes, so a path with spaces is not cut in
/// two when the system runs it.
///
/// Only Windows has login items so far, so the command is built there and in
/// the tests; on the other systems nothing asks for it.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn login_command() -> Result<String, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("找不到程序自己的路径：{error}"))?;
    Ok(format!("\"{}\"", executable.display()))
}

/// Whether the program starts when the user logs in.
pub fn is_enabled() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    return windows::is_enabled();
    #[cfg(target_os = "macos")]
    return macos::is_enabled();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return other::is_enabled();
    #[allow(unreachable_code)]
    Ok(false)
}

/// Makes the program start when the user logs in, or stops it.
///
/// The item is written every time, so it always says where the program is
/// now - the program may have been moved since the last time.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    return windows::set_enabled(enabled);
    #[cfg(target_os = "macos")]
    return macos::set_enabled(enabled);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return other::set_enabled(enabled);
    #[allow(unreachable_code)]
    Ok(())
}

/// Keeps the login item in step with the setting.
///
/// The program may have been moved since the last time it wrote the item, so
/// the item is written again. An item that is not wanted is removed, so the
/// program does not start by itself after the setting was turned off.
pub fn apply(enabled: bool) -> Result<(), String> {
    match (enabled, is_enabled()?) {
        (true, _) => set_enabled(true),
        (false, true) => set_enabled(false),
        (false, false) => Ok(()),
    }
}

/// The login items of Windows.
#[cfg(target_os = "windows")]
mod windows {
    use super::VALUE_NAME;

    /// Where Windows keeps the programs that start when the user logs in.
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    /// `reg` without a console window of its own: the program is a window, so
    /// every console program it starts would show a black window.
    fn reg_command() -> std::process::Command {
        crate::features::core_manager::process::command_without_window(std::path::Path::new("reg"))
    }

    fn run(arguments: &[&str]) -> Result<(), String> {
        let output = reg_command()
            .args(arguments)
            .output()
            .map_err(|error| format!("跑 reg 失败：{error}"))?;
        if !output.status.success() {
            return Err(format!(
                "reg 没有成功：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(())
    }

    pub(super) fn is_enabled() -> Result<bool, String> {
        let output = reg_command()
            .args(["query", RUN_KEY, "/v", VALUE_NAME])
            .output()
            .map_err(|error| format!("读系统的登录项失败：{error}"))?;
        Ok(output.status.success())
    }

    pub(super) fn set_enabled(enabled: bool) -> Result<(), String> {
        if enabled {
            let command = super::login_command()?;
            run(&[
                "add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &command, "/f",
            ])
        } else if is_enabled()? {
            run(&["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
        } else {
            // The item is not there, so the program does not start anyway.
            Ok(())
        }
    }
}

/// The login items of macOS: an agent of the user that launchd starts when
/// the user logs in.
#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};

    /// The name launchd knows the agent by.
    const LABEL: &str = "com.clashhub.app";

    /// Where the agent of the program lies, in the home directory given.
    pub(super) fn agent_path_in(home: &Path) -> PathBuf {
        home.join("Library")
            .join("LaunchAgents")
            .join(format!("{LABEL}.plist"))
    }

    /// The agent of the program, in the home directory of the user.
    fn agent_path() -> Result<PathBuf, String> {
        let home = std::env::var("HOME").map_err(|_| "找不到用户的主目录".to_string())?;
        Ok(agent_path_in(Path::new(&home)))
    }

    /// A text for the XML of the plist: the characters XML cares about are
    /// escaped.
    fn xml_escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// The plist launchd needs to start the program when the user logs in.
    ///
    /// `Aqua` says that the agent belongs to a session with a window server,
    /// so it is not started for a user who is not logged in.
    pub(super) fn plist(binary: &Path) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{binary}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>LimitLoadToSessionType</key>
    <string>Aqua</string>
</dict>
</plist>
"#,
            label = LABEL,
            binary = xml_escape(&binary.display().to_string()),
        )
    }

    /// The path of the program itself.
    fn executable() -> Result<PathBuf, String> {
        std::env::current_exe().map_err(|error| format!("找不到程序自己的路径：{error}"))
    }

    pub(super) fn is_enabled() -> Result<bool, String> {
        let path = agent_path()?;
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Ok(false);
        };
        // The agent has to say where the program is now: one that was written
        // for another place is not the login item of this program any more.
        Ok(text.contains(&xml_escape(&executable()?.display().to_string())))
    }

    pub(super) fn set_enabled(enabled: bool) -> Result<(), String> {
        let path = agent_path()?;
        if enabled {
            let binary = executable()?;
            if let Some(directory) = path.parent() {
                std::fs::create_dir_all(directory)
                    .map_err(|error| format!("建不了登录项的目录：{error}"))?;
            }
            // The agent is only written: launchd reads it when the user logs
            // in the next time, so the program is not started a second time
            // right now.
            crate::features::config_support::atomic_write(&path, plist(&binary).as_bytes())
                .map_err(|error| format!("写不了登录项：{error}"))
        } else if path.exists() {
            std::fs::remove_file(&path).map_err(|error| format!("删不了登录项：{error}"))
        } else {
            // The agent is not there, so the program does not start anyway.
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{agent_path_in, plist, LABEL};
        use std::path::Path;

        /// The agent lies where launchd looks for the agents of the user.
        #[test]
        fn the_agent_lies_where_launchd_looks_for_it() {
            let path = agent_path_in(Path::new("/Users/me"));
            assert_eq!(
                path,
                Path::new("/Users/me/Library/LaunchAgents").join(format!("{LABEL}.plist"))
            );
        }

        /// The agent starts the program when the user logs in, and only in a
        /// session with a window server.
        #[test]
        fn the_agent_starts_the_program_when_the_user_logs_in() {
            let text = plist(Path::new(
                "/Applications/ClashHub.app/Contents/MacOS/ClashHub",
            ));
            assert!(
                text.contains(&format!("<string>{LABEL}</string>")),
                "{text}"
            );
            assert!(text.contains("<key>RunAtLoad</key>"), "{text}");
            assert!(text.contains("<true/>"), "{text}");
            assert!(text.contains("<key>LimitLoadToSessionType</key>"), "{text}");
            assert!(text.contains("<string>Aqua</string>"), "{text}");
            assert!(
                text.contains("/Applications/ClashHub.app/Contents/MacOS/ClashHub"),
                "{text}"
            );
        }

        /// A path with a character XML cares about is escaped.
        #[test]
        fn a_path_xml_cares_about_is_escaped() {
            let text = plist(Path::new("/Applications/A & B/ClashHub"));
            assert!(text.contains("/Applications/A &amp; B/ClashHub"), "{text}");
        }
    }
}

/// The systems that have no login items yet.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod other {
    pub(super) fn is_enabled() -> Result<bool, String> {
        Ok(false)
    }

    pub(super) fn set_enabled(_enabled: bool) -> Result<(), String> {
        Err("这个系统上还没有做开机自启动".to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_login_item_runs_the_program_with_its_path_in_quotes() {
        let command = super::login_command().unwrap();
        assert!(command.starts_with('"'), "{command}");
        assert!(command.ends_with('"'), "{command}");
    }

    #[test]
    fn the_name_of_the_login_item_is_the_name_of_the_program() {
        assert_eq!(super::VALUE_NAME, "ClashHub");
    }
}
