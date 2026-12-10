//! The program starts itself when the user logs in.
//!
//! Windows keeps the programs that start with the user in the registry of
//! that user, so writing one needs no rights of an administrator. The other
//! systems have nothing yet: the switch says so instead of pretending.

/// The name of the program in the login items of the system.
pub const VALUE_NAME: &str = "ClashHub";

/// The command the login item runs.
///
/// The path of the program is in quotes, so a path with spaces is not cut in
/// two when the system runs it.
pub fn login_command() -> Result<String, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("找不到程序自己的路径：{error}"))?;
    Ok(format!("\"{}\"", executable.display()))
}

/// Whether the program starts when the user logs in.
pub fn is_enabled() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    return windows::is_enabled();
    #[cfg(not(target_os = "windows"))]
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
    #[cfg(not(target_os = "windows"))]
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

/// The systems that have no login items yet.
#[cfg(not(target_os = "windows"))]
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
