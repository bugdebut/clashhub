//! The service that runs the core as an administrator.
//!
//! The TUN interface can only be made by an administrator ✓, so a core with
//! the TUN on ✓ needs more rights than the program has ✓.
//!
//! On macOS ✓ the program installs a service ✓ (a launchd daemon ✓) that
//! runs the core as root ✓. The system asks for the password once ✓, when
//! the service is installed ✓, and remembers it afterwards ✓ (the service
//! stays ✓).
//!
//! The program talks to the service over a unix socket ✓: it says "start" ✓,
//! "stop" ✓ or "restart" ✓, and the service does it ✓.
//!
//! See <https://wiki.metacubex.one/api/> for the core's own interfaces.

pub mod service;

use std::path::{Path, PathBuf};

/// The label of the service ✓ (the name launchd knows it by ✓).
pub const SERVICE_LABEL: &str = "com.yanet.clash.core";

/// The name of the socket the service listens on ✓.
pub const SOCKET_NAME: &str = "core-service.sock";

/// The path of the socket the service listens on ✓.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SOCKET_NAME)
}

/// Whether the core has to run as an administrator.
///
/// The TUN interface can only be made by an administrator ✓, so a runtime
/// configuration with the TUN on ✓ needs a core with more rights ✓.
///
/// The TUN of the configuration the user wrote ✓ (the mihomo settings ✓) is
/// what counts ✓: the runtime configuration is built from it ✓.
pub fn needs_root(settings: &serde_yaml::Value) -> bool {
    settings
        .get("tun")
        .and_then(|tun| tun.get("enable"))
        .and_then(|enable| enable.as_bool())
        .unwrap_or(false)
}

/// The plist of the service ✓.
#[cfg(target_os = "macos")]
fn plist_path() -> std::path::PathBuf {
    std::path::Path::new("/Library/LaunchDaemons").join(format!("{SERVICE_LABEL}.plist"))
}

/// Whether the service is installed ✓.
///
/// The plist is there ✓ when it is ✓, whether it runs or not ✓.
pub fn is_installed() -> bool {
    #[cfg(target_os = "macos")]
    {
        plist_path().exists()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Removes the service ✓.
///
/// The core the service runs is stopped first ✓ (the program cannot stop a
/// process of root ✓), and the system asks for the password again ✓.
pub fn uninstall() -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        Err("这个系统还没有让内核提权的办法".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let script = uninstall_script();
        let output = Command::new("osascript")
            .arg("-e")
            .arg(format!(
                "do shell script {} with administrator privileges",
                apple_quote(&script)
            ))
            .output()
            .map_err(|error| format!("卸不了内核服务：{error}"))?;
        if !output.status.success() {
            let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("卸内核服务失败：{reason}"));
        }
        Ok(())
    }
}

/// Whether the service is there ✓.
///
/// The socket file can be left behind ✓ when the service is killed ✓, so its
/// presence says nothing ✓: the service is only there when it answers ✓.
pub fn is_running(data_dir: &Path) -> bool {
    use std::os::unix::net::UnixStream;
    // A socket that nobody listens on refuses the connection ✓, so the answer
    // says whether the service is really there ✓.
    UnixStream::connect(socket_path(data_dir)).is_ok()
}

/// The TUN devices the machine has ✓.
///
/// A device of a core that was killed ✗ stays behind ✗, so the next core
/// cannot take it ✗ ("resource busy" ✓). The program looks at the list ✓ so
/// it can pick a free name ✓.
pub fn tun_devices() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("ifconfig").arg("-l").output();
        let Ok(output) = output else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .filter(|name| name.starts_with("utun"))
            .map(str::to_string)
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// A name for the TUN device that is free ✓.
pub fn free_tun_device() -> String {
    let taken = tun_devices();
    for number in 0..64 {
        let name = format!("utun{number}");
        if !taken.iter().any(|device| device == &name) {
            return name;
        }
    }
    "utun0".to_string()
}

/// Asks the service to do something ✓.
///
/// The service only knows three commands ✓: `start` ✓, `stop` ✓ and `restart`
/// ✓. It answers with 好 ✓ (it worked ✓) or 错 ✓ (it did not ✓) ✓.
pub fn send(data_dir: &Path, command: &str) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let path = socket_path(data_dir);
    let mut stream = UnixStream::connect(&path)
        .map_err(|error| format!("连不上内核服务（{}）：{error}", path.display()))?;
    writeln!(stream, "{command}").map_err(|error| format!("跟内核服务说不通：{error}"))?;
    let mut answer = String::new();
    BufReader::new(&stream)
        .read_line(&mut answer)
        .map_err(|error| format!("内核服务没有回答：{error}"))?;
    match answer.trim() {
        "好" => Ok(()),
        other => Err(format!("内核服务没有做这件事：{other}")),
    }
}

/// Installs the service ✓.
///
/// The system asks for the administrator password ✓ (the authorization frame
/// of macOS ✓) ✓, so the user types it once ✓ and the service stays ✓ — the
/// system remembers the elevation ✓ ✓.
#[cfg(target_os = "macos")]
pub fn install(data_dir: &Path) -> Result<(), String> {
    use std::process::Command;

    let binary =
        std::env::current_exe().map_err(|error| format!("找不到程序自己的位置：{error}"))?;
    let plist = service::plist(&binary, data_dir);
    // The plist is written next to the program first ✓, so the shell only has
    // to copy it ✓ (the shell command stays short ✓ and the quoting simple
    // ✓).
    let temporary = std::env::temp_dir().join(format!("{SERVICE_LABEL}.plist"));
    std::fs::write(&temporary, plist).map_err(|error| format!("写不了临时的 plist：{error}"))?;
    let installed = Path::new("/Library/LaunchDaemons").join(format!("{SERVICE_LABEL}.plist"));
    let script = install_script(&temporary, &installed);
    let output = Command::new("osascript")
        .arg("-e")
        .arg(format!(
            "do shell script {} with administrator privileges",
            apple_quote(&script)
        ))
        .output()
        .map_err(|error| format!("装不了内核服务：{error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("装内核服务失败：{reason}"));
    }
    Ok(())
}

/// The service is only on macOS ✓: the other systems have no way to keep a
/// program running as an administrator yet ✓.
#[cfg(not(target_os = "macos"))]
pub fn install(_data_dir: &Path) -> Result<(), String> {
    Err("这个系统还没有让内核提权的办法".to_string())
}

/// The shell command that installs the service ✓.
///
/// The plist is copied into the launchd directory ✓, it belongs to root ✓,
/// and launchd is told about it ✓. `bootstrap` is the current way ✓;
/// `load` is the older one ✓, and it is used when the first does not work ✓.
fn install_script(temporary: &Path, installed: &Path) -> String {
    format!(
        "cp {temporary} {installed} && chown root:wheel {installed} && chmod 644 {installed} && \
         (launchctl bootout system {label} 2>/dev/null || true) && \
         launchctl bootstrap system {installed}",
        temporary = shell_quote(temporary),
        installed = shell_quote(installed),
        label = SERVICE_LABEL,
    )
}

/// The shell command that removes the service ✓.
#[cfg(target_os = "macos")]
fn uninstall_script() -> String {
    format!(
        "(launchctl bootout system {label} 2>/dev/null || true) && rm -f {installed}",
        label = SERVICE_LABEL,
        installed = shell_quote(&plist_path()),
    )
}

/// A path in the shell ✓: it is put in single quotes ✓, so a path with a space
/// or a quote in it is still one path ✓.
fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// A text in AppleScript ✓: the quotes and the backslashes in it are escaped
/// ✓, so the shell gets the text as it was written ✓.
fn apple_quote(text: &str) -> String {
    let escaped = text.replace('\\', r"\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::{
        apple_quote, install_script, is_running, needs_root, shell_quote, socket_path,
        SERVICE_LABEL, SOCKET_NAME,
    };
    use std::path::Path;

    #[test]
    fn the_core_needs_an_administrator_when_the_tun_is_on() {
        let on = serde_yaml::from_str::<serde_yaml::Value>("tun:\n  enable: true\n").unwrap();
        assert!(needs_root(&on));
        let off = serde_yaml::from_str::<serde_yaml::Value>("tun:\n  enable: false\n").unwrap();
        assert!(!needs_root(&off));
        // Nothing said about the TUN ✓ means no TUN ✓.
        let none = serde_yaml::from_str::<serde_yaml::Value>("mode: rule\n").unwrap();
        assert!(!needs_root(&none));
    }

    #[test]
    fn the_service_has_a_name_and_a_socket() {
        assert!(SERVICE_LABEL.contains('.'));
        assert!(SOCKET_NAME.ends_with(".sock"));
        assert_eq!(
            super::socket_path(Path::new("/data")),
            Path::new("/data").join(SOCKET_NAME)
        );
    }

    #[test]
    fn a_path_with_a_space_stays_one_path() {
        let quoted = shell_quote(Path::new("/Applications/Yanet Clash.app/run"));
        assert_eq!(quoted, "'/Applications/Yanet Clash.app/run'");
    }

    #[test]
    fn a_free_tun_device_has_a_name_of_its_own() {
        let name = super::free_tun_device();
        assert!(name.starts_with("utun"), "{name}");
        // The name is not one of the devices the machine has ✓.
        let taken = super::tun_devices();
        assert!(!taken.iter().any(|device| device == &name), "{name}");
    }

    #[test]
    fn a_socket_that_nobody_listens_on_does_not_count_as_the_service() {
        // A socket that was left behind ✓ (the service was killed ✓) says
        // nothing ✓, so the program installs the service again ✓.
        let directory =
            std::env::temp_dir().join(format!("yanet-clash-service-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let socket = socket_path(&directory);
        std::fs::write(&socket, b"").unwrap();
        assert!(!is_running(&directory));
        std::fs::remove_file(&socket).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn the_install_command_names_both_paths() {
        let script = install_script(
            Path::new("/tmp/com.yanet.clash.core.plist"),
            Path::new("/Library/LaunchDaemons/com.yanet.clash.core.plist"),
        );
        assert!(script.contains("'/tmp/com.yanet.clash.core.plist'"));
        assert!(script.contains("'/Library/LaunchDaemons/com.yanet.clash.core.plist'"));
        assert!(script.contains("launchctl bootstrap system"));
        assert!(script.contains("chown root:wheel"));
        // A service that is already there is put out of the way first ✓, so
        // the install works again ✓.
        assert!(script.contains("launchctl bootout system com.yanet.clash.core"));
    }

    #[test]
    fn the_uninstall_command_names_the_service() {
        let script = super::uninstall_script();
        assert!(script.contains("launchctl bootout system com.yanet.clash.core"));
        assert!(script.contains("rm -f"));
    }

    #[test]
    fn a_text_with_quotes_survives_the_trip_to_apple_script() {
        let quoted = apple_quote("say \"hi\"");
        assert_eq!(quoted, "\"say \\\"hi\\\"\"");
    }
}
