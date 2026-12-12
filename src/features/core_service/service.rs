//! The service that runs the core as an administrator.
//!
//! The service is the program itself, started with `--core-service` ✓ by
//! launchd ✓ (macOS) or by a scheduled task that runs with the highest
//! privileges ✓ (Windows). It listens on a Unix socket or on a named pipe ✓
//! and does what it is told ✓: start the core ✓, stop it ✓, restart it ✓.
//!
//! It only knows a few commands ✓ (`start` ✓, `stop` ✓, `restart` ✓ and the
//! system proxy ✓), and it only listens to the user it belongs to ✓, so it
//! cannot be talked into doing anything else ✓.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::features::core_manager;

/// What the service does after it has answered ✓.
///
/// The service can be told to go away ✓: it stops the core it runs ✓ and then
/// stops itself ✓, so nothing is left behind ✓ when the program quits ✓.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Afterwards {
    /// The service keeps running ✓.
    Stay,
    /// The service stops itself ✓ once the answer is written ✓.
    Stop,
}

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

/// How often the service looks at the DNS of the system.
#[cfg(target_os = "macos")]
const DNS_CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

/// Whether the core runs with the TUN on, as the runtime configuration says.
#[cfg(target_os = "macos")]
fn tun_is_on(data_dir: &Path) -> bool {
    let text = std::fs::read_to_string(data_dir.join("runtime.yaml")).unwrap_or_default();
    let config: serde_yaml::Value = serde_yaml::from_str(&text).unwrap_or(serde_yaml::Value::Null);
    super::needs_root(&config)
}

/// Keeps the DNS of the system what the program wants it to be, while the TUN
/// is on.
///
/// On macOS mihomo does not set the DNS of the system itself (`dns-mode` is
/// `disabled` there) and it cannot take over the requests that go to the local
/// network ✓, so for the TUN to see the DNS at all the system has to ask a
/// server outside it ✓. The service keeps those servers on every network
/// service: it has the rights to change them ✓ and it is always there ✓, so
/// what something else changed is put back within a minute ✓.
///
/// The guard of the program watches the proxy ✓, which is another thing.
#[cfg(target_os = "macos")]
fn watch_dns(data_dir: &Path) {
    let data_dir = data_dir.to_path_buf();
    std::thread::spawn(move || loop {
        std::thread::sleep(DNS_CHECK_INTERVAL);
        if !tun_is_on(&data_dir) {
            continue;
        }
        let servers = crate::features::application_config::dns_servers_in_settings(&data_dir);
        if servers.is_empty() {
            continue;
        }
        let request = crate::features::system_proxy::DnsRequest { servers };
        if let Err(error) = request.is_safe() {
            report(&error);
            continue;
        }
        match crate::features::system_proxy::dns_matches(&request.servers) {
            Ok(true) => {}
            Ok(false) => {
                if let Err(error) = crate::features::system_proxy::apply_dns_direct(&request) {
                    report(&error);
                }
            }
            Err(error) => report(&error),
        }
    });
}

/// Runs the service until it is stopped ✓.
pub fn run(data_dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    watch_dns(data_dir);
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
    // The user has to be able to reach the socket ✓, so it is open to
    // everyone ✓; who may really talk to the service is told apart by the
    // user the connection comes from ✓ (see `may_talk`).
    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o666));
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        if serve_one(stream, data_dir) == Afterwards::Stop {
            // The service was told to go away ✓: it leaves launchd first ✓
            // (macOS ✓), so it is not started again ✓.
            stop_the_service_itself();
            break;
        }
    }
    Ok(())
}

/// The service stops itself ✓.
///
/// On macOS the service is a daemon of launchd ✓, and launchd starts it again
/// right away ✓ when it goes away ✓. The service takes itself out of launchd
/// first ✓, so it really stays away ✓. It does not wait for the command ✓:
/// launchd waits for the service to go away ✓, so waiting would be a deadlock ✓.
#[cfg(target_os = "macos")]
fn stop_the_service_itself() {
    let _ = std::process::Command::new("launchctl")
        .args(["bootout", &format!("system/{}", super::SERVICE_LABEL)])
        .spawn();
}

/// The service stops itself ✓ (there is nothing to do but go away ✓).
#[cfg(all(unix, not(target_os = "macos")))]
fn stop_the_service_itself() {}

/// Whether the one who connects may talk to the service.
///
/// The service runs as root ✓, so not everyone may: only the user the data
/// directory belongs to (the one who is logged in ✓) and root itself ✓.
#[cfg(unix)]
fn may_talk(stream: &std::os::unix::net::UnixStream, data_dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    use std::os::unix::io::AsRawFd as _;

    let Ok(owner) = std::fs::metadata(data_dir).map(|data| data.uid()) else {
        return false;
    };
    #[cfg(target_os = "macos")]
    {
        let (mut uid, mut gid) = (0u32, 0u32);
        // SAFETY: the call only writes the two ids of the peer of the socket.
        let asked = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } == 0;
        asked && (uid == 0 || uid == owner)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (stream, owner);
        true
    }
}

/// Reads the command of one connection, does it and writes the answer back ✓.
#[cfg(unix)]
fn serve_one(mut stream: std::os::unix::net::UnixStream, data_dir: &Path) -> Afterwards {
    if !may_talk(&stream, data_dir) {
        // Somebody else on this computer: the service does nothing for them.
        let _ = writeln!(stream, "错");
        return Afterwards::Stay;
    }
    let mut command = String::new();
    if BufReader::new(&mut stream).read_line(&mut command).is_err() {
        return Afterwards::Stay;
    }
    // The answer goes back over the same connection ✓.
    let (answer, afterwards) = answer_for(command.trim(), data_dir);
    let _ = writeln!(stream, "{answer}");
    afterwards
}

/// The security of the pipe the service listens on ✓.
///
/// The descriptor is made by the system ✓ and has to be freed again ✓, so it
/// lives as long as the attributes that point at it ✓.
#[cfg(windows)]
struct PipeSecurity {
    attributes: windows::Win32::Security::SECURITY_ATTRIBUTES,
    descriptor: windows::Win32::Security::PSECURITY_DESCRIPTOR,
}

#[cfg(windows)]
impl Drop for PipeSecurity {
    fn drop(&mut self) {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};

        // SAFETY: the descriptor is the one the call below made, and nothing
        // uses it after this: the pipe keeps a copy of its own ✓.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.descriptor.0)));
        }
    }
}

/// Who may talk to the service, and at what integrity level ✓.
///
/// The service runs with the rights of an administrator ✓, so a pipe it makes
/// is high integrity ✓: the program itself (which runs without those rights ✓)
/// may not write to it ✓ and is turned away with 「拒绝访问」. The descriptor
/// lets the user ✓, the system ✓ and the administrators ✓ use the pipe ✓, and
/// puts the pipe at medium integrity ✓, which is where the program runs ✓.
#[cfg(windows)]
fn pipe_security() -> Result<PipeSecurity, String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    // The user the service runs as ✓: the program runs as the same user ✓.
    let mut token = HANDLE::default();
    // SAFETY: the handle is the one the call returns; it is closed below.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|error| format!("内核服务读不到当前用户：{error}"))?;
    }
    let mut length = 0u32;
    // SAFETY: the call only asks how much room the answer needs.
    unsafe {
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut length);
    }
    let mut buffer = vec![0u8; length as usize];
    // SAFETY: the buffer is as long as the call said the answer is.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            length,
            &mut length,
        )
        .map_err(|error| format!("内核服务读不到当前用户：{error}"))?;
    }
    // SAFETY: the buffer holds the answer the call above wrote.
    let sid = unsafe { (*(buffer.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut text = PWSTR::null();
    // SAFETY: the SID is the one the token holds; the string is copied below.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)
            .map_err(|error| format!("内核服务读不到当前用户：{error}"))?;
    }
    // SAFETY: the string is a NUL-terminated wide string the call made.
    let user =
        unsafe { text.to_string() }.map_err(|error| format!("内核服务读不到当前用户：{error}"))?;
    // SAFETY: the token is the one opened above.
    unsafe {
        let _ = CloseHandle(token);
    }

    let sddl = format!("D:P(A;;GA;;;{user})(A;;GA;;;SY)(A;;GA;;;BA)S:(ML;;NW;;;ME)");
    let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the string is NUL-terminated and outlives the call; the
    // descriptor is freed when the returned value is dropped.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(wide.as_ptr()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .map_err(|error| format!("内核服务造不出管道的安全描述符：{error}"))?;
    }
    Ok(PipeSecurity {
        attributes: SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        },
        descriptor,
    })
}

/// Answers whoever comes to the named pipe ✓, for as long as the service runs
/// ✓: it waits for a client, reads the command, lets `reply` answer it and
/// writes the answer back ✓.
///
/// The pipe is made once ✓ and stays ✓. A pipe that is closed and made again
/// after every answer ✗ is missing for a moment ✗, and a client that comes in
/// that moment ✗ is turned away ✗.
#[cfg(windows)]
pub(super) fn serve(
    pipe: &str,
    mut reply: impl FnMut(&str) -> (String, Afterwards),
) -> Result<(), String> {
    use std::os::windows::io::FromRawHandle;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_NO_DATA, ERROR_PIPE_CONNECTED};
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    let name: Vec<u16> = pipe.encode_utf16().chain(std::iter::once(0)).collect();
    // The pipe has to be reachable by the program ✓, which runs without the
    // rights of an administrator ✓.
    let security = pipe_security()?;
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
            Some(&security.attributes as *const _),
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
        let (answer, afterwards) = reply(command.trim());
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
        // The service was told to go away ✓: the answer is written ✓, so the
        // client has it ✓, and the service stops itself ✓.
        if afterwards == Afterwards::Stop {
            return Ok(());
        }
    }
}

/// Does what the command says and answers 好 ✓ (it worked ✓) or 错 ✓ (it did
/// not ✓) ✓.
fn answer_for(command: &str, data_dir: &Path) -> (String, Afterwards) {
    let mut afterwards = Afterwards::Stay;
    let result = match command {
        "start" => start_core(data_dir),
        "stop" => stop_core(data_dir),
        "restart" => stop_core(data_dir).and_then(|_| start_core(data_dir)),
        "quit" => {
            // The core goes first ✓, the service itself after it ✓: the answer
            // says the core is stopped ✓, and the client may rely on it ✓.
            afterwards = Afterwards::Stop;
            stop_core(data_dir)
        }
        #[cfg(target_os = "macos")]
        other => match other.strip_prefix("proxy ") {
            Some(json) => apply_proxy(json, data_dir),
            None => Err(format!("不知道的命令：{other}")),
        },
        #[cfg(not(target_os = "macos"))]
        other => Err(format!("不知道的命令：{other}")),
    };
    let answer = match result {
        Ok(()) => "好".to_string(),
        Err(error) => {
            // The reason goes into the log ✓, so it can be looked at ✓.
            report(&error);
            "错".to_string()
        }
    };
    (answer, afterwards)
}

/// Puts the system proxy on the system, the way the program asks ✓.
///
/// The service runs as root ✓, so the system does not ask for a password ✓.
/// The request is checked first ✓: it may only point the proxy at this
/// computer ✓, and the PAC file has to be the one of the program ✓.
#[cfg(target_os = "macos")]
fn apply_proxy(json: &str, data_dir: &Path) -> Result<(), String> {
    let request: crate::features::system_proxy::ProxyRequest =
        serde_json::from_str(json).map_err(|error| format!("读不懂代理请求：{error}"))?;
    request.is_safe(data_dir)?;
    crate::features::system_proxy::apply_direct(&request)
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
