//! The service that runs the core as root.
//!
//! The service is the program itself, started with `--core-service` ✓ by
//! launchd ✓ (see [`super`]) ✓. It listens on a unix socket ✓ and does what
//! it is told ✓: start the core ✓, stop it ✓, restart it ✓.
//!
//! It only knows these three commands ✓, so it cannot be talked into doing
//! anything else ✓.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use crate::features::core_manager;

/// The plist launchd needs to run the service ✓.
#[cfg(target_os = "macos")]
pub fn plist(binary: &Path, data_dir: &Path) -> String {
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
        <string>--core-service</string>
        <string>{data_dir}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        label = super::SERVICE_LABEL,
        binary = xml_escape(&binary.display().to_string()),
        data_dir = xml_escape(&data_dir.display().to_string()),
        log = xml_escape(
            &core_manager::log_dir()
                .unwrap_or_else(|_| data_dir.join("logs"))
                .join("service.log")
                .display()
                .to_string()
        ),
    )
}

/// A text for the XML of the plist ✓: the characters XML cares about are
/// escaped ✓.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Runs the service until it is stopped ✓.
pub fn run(data_dir: &Path) -> Result<(), String> {
    let socket = super::socket_path(data_dir);
    // The socket of a previous run is in the way ✓.
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)
        .map_err(|error| format!("内核服务开不了套接字 {}：{error}", socket.display()))?;
    // The user has to be able to talk to the service ✓, so the socket is open
    // to everyone ✓ (it only takes three commands ✓).
    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o666));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let answer = answer(&stream, data_dir);
        // The answer goes back over the same connection ✓.
        let _ = writeln!(stream, "{answer}");
    }
    Ok(())
}

/// Reads the command and does it ✓.
///
/// The answer is 好 ✓ (it worked ✓) or 错 ✓ (it did not ✓) ✓.
fn answer(stream: &UnixStream, data_dir: &Path) -> String {
    let mut command = String::new();
    let read = BufReader::new(stream).read_line(&mut command);
    if read.is_err() {
        return "错".to_string();
    }
    let result = match command.trim() {
        "start" => start_core(data_dir),
        "stop" => stop_core(data_dir),
        "restart" => {
            let stopped = stop_core(data_dir);
            match stopped {
                Ok(_) => start_core(data_dir),
                Err(error) => Err(error),
            }
        }
        other => Err(format!("不知道的命令：{other}")),
    };
    match result {
        Ok(()) => "好".to_string(),
        Err(error) => {
            // The reason goes into the log ✓, so it can be looked at ✓.
            eprintln!("{error}");
            "错".to_string()
        }
    }
}

/// The paths of the core in the given data directory ✓.
///
/// The service runs as root ✓, so the paths of the user ✗ (which come from
/// the home directory ✗) are not its own ✓: the data directory is handed to
/// it ✓ and everything is derived from there ✓.
fn paths(data_dir: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let executable = data_dir.join("core").join(if cfg!(target_os = "windows") {
        "mihomo.exe"
    } else {
        "mihomo"
    });
    let config = data_dir.join("runtime.yaml");
    let pid_path = data_dir.join("core").join("mihomo.pid");
    let log_path = data_dir
        .join("logs")
        .join(format!("{}.log", core_manager::CORE_LOG_NAME));
    (executable, config, pid_path, log_path)
}

/// Starts the core ✓.
fn start_core(data_dir: &Path) -> Result<(), String> {
    let (executable, config, pid_path, log_path) = paths(data_dir);
    // The output of the core goes into the core's log ✓, like it does when the
    // program starts the core itself ✓.
    crate::features::logging::init_core_writer(data_dir);
    core_manager::process::start_managed(&executable, data_dir, &config, &pid_path, &log_path)
        .map(|_| ())
}

/// Stops the core ✓.
fn stop_core(data_dir: &Path) -> Result<(), String> {
    let (executable, _, pid_path, _) = paths(data_dir);
    core_manager::process::stop_recorded(&executable, &pid_path, std::time::Duration::from_secs(5))
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::xml_escape;

    #[test]
    fn the_characters_xml_cares_about_are_escaped() {
        assert_eq!(xml_escape("a & b"), "a &amp; b");
        assert_eq!(xml_escape("<x>"), "&lt;x&gt;");
    }
}
