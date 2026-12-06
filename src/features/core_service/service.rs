//! The service that runs the core as an administrator.
//!
//! The service is the program itself, started with `--core-service` ✓ by
//! launchd ✓ (macOS) or by a scheduled task that runs with the highest
//! privileges ✓ (Windows). It listens on a Unix socket or on a named pipe ✓
//! and does what it is told ✓: start the core ✓, stop it ✓, restart it ✓.
//!
//! It only knows these three commands ✓, so it cannot be talked into doing
//! anything else ✓.

#[cfg(unix)]
use std::io::Read;
use std::io::{BufRead, BufReader, Write};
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
pub(super) fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Runs the service until it is stopped ✓.
pub fn run(data_dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        run_over_socket(data_dir)
    }
    #[cfg(windows)]
    {
        // The helper has no console ✓: what it says goes into the log of the
        // core ✓.
        crate::features::logging::init_core_writer(data_dir);
        serve(super::PIPE_NAME, |command| answer_for(command, data_dir))
    }
}

/// Listens on the Unix socket and answers whoever connects ✓.
#[cfg(unix)]
fn run_over_socket(data_dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    let socket = super::socket_path(data_dir);
    // The socket of a previous run is in the way ✓.
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)
        .map_err(|error| format!("内核服务开不了套接字 {}：{error}", socket.display()))?;
    // The user has to be able to talk to the service ✓, so the socket is open
    // to everyone ✓ (it only takes three commands ✓).
    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o666));
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        serve_one(stream, data_dir);
    }
    Ok(())
}

/// Reads the command of one connection, does it and writes the answer back ✓.
#[cfg(unix)]
fn serve_one<S: Read + Write>(mut stream: S, data_dir: &Path) {
    let mut command = String::new();
    if BufReader::new(&mut stream).read_line(&mut command).is_err() {
        return;
    }
    // The answer goes back over the same connection ✓.
    let _ = writeln!(stream, "{}", answer_for(command.trim(), data_dir));
}

/// Answers whoever comes to the named pipe ✓, for as long as the service runs
/// ✓: it waits for a client, reads the command, lets `reply` answer it and
/// writes the answer back ✓.
///
/// The pipe is made once ✓ and stays ✓. A pipe that is closed and made again
/// after every answer ✗ is missing for a moment ✗, and a client that comes in
/// that moment ✗ is turned away ✗.
#[cfg(windows)]
pub(super) fn serve(pipe: &str, mut reply: impl FnMut(&str) -> String) -> Result<(), String> {
    use std::os::windows::io::FromRawHandle;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_NO_DATA, ERROR_PIPE_CONNECTED};
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    let name: Vec<u16> = pipe.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the name is a NUL-terminated wide string that outlives the call;
    // the handle is owned by the `File` below, which closes it when it is
    // dropped.
    let pipe_handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            4096,
            4096,
            0,
            None,
        )
    };
    if pipe_handle.is_invalid() {
        return Err(format!(
            "内核服务开不了管道 {pipe}：{}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: the handle is a pipe this process owns; the `File` closes it.
    let file =
        unsafe { std::fs::File::from_raw_handle(pipe_handle.0 as std::os::windows::io::RawHandle) };
    loop {
        // SAFETY: the handle is the one the call above returned.
        let connected = unsafe { ConnectNamedPipe(pipe_handle, None) };
        if let Err(error) = connected {
            // SAFETY: only the last error of the call above is read.
            let last = unsafe { GetLastError() };
            if last == ERROR_NO_DATA {
                // The client went away before the service got to it ✓: the
                // pipe is made ready for the next one ✓.
                // SAFETY: the handle is the pipe this function opened.
                unsafe {
                    let _ = DisconnectNamedPipe(pipe_handle);
                }
                continue;
            }
            // A client that connected between the two calls is already there ✓.
            if last != ERROR_PIPE_CONNECTED {
                return Err(format!("内核服务等不到连接：{error}"));
            }
        }
        let mut reader = BufReader::new(&file);
        let mut command = String::new();
        let _ = reader.read_line(&mut command);
        let answer = reply(command.trim());
        let mut stream = reader.into_inner();
        let _ = writeln!(stream, "{answer}");
        let _ = stream.flush();
        // A disconnect throws away what is still in the pipe ✓, so the service
        // waits until the client has read the answer ✓.
        // SAFETY: the handle is the pipe this function opened and still owns.
        unsafe {
            let _ = FlushFileBuffers(pipe_handle);
            // The next client may connect once this one is disconnected ✓.
            let _ = DisconnectNamedPipe(pipe_handle);
        }
    }
}

/// Does what the command says and answers 好 ✓ (it worked ✓) or 错 ✓ (it did
/// not ✓) ✓.
fn answer_for(command: &str, data_dir: &Path) -> String {
    let result = match command {
        "start" => start_core(data_dir),
        "stop" => stop_core(data_dir),
        "restart" => stop_core(data_dir).and_then(|_| start_core(data_dir)),
        other => Err(format!("不知道的命令：{other}")),
    };
    match result {
        Ok(()) => "好".to_string(),
        Err(error) => {
            // The reason goes into the log ✓, so it can be looked at ✓.
            report(&error);
            "错".to_string()
        }
    }
}

/// Says why something failed ✓.
///
/// The service has no console on Windows ✓, so there the reason goes into
/// the log of the core ✓.
fn report(error: &str) {
    #[cfg(unix)]
    eprintln!("{error}");
    #[cfg(windows)]
    crate::features::logging::core_line(&format!("内核服务：{error}"));
}

/// The paths of the core in the given data directory ✓.
///
/// The service runs as an administrator ✓, so the paths of the user ✗ (which
/// come from the home directory ✗) are not its own ✓: the data directory is
/// handed to it ✓ and everything is derived from there ✓.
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
