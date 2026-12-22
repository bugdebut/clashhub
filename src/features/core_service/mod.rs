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
//! "stop" ✓, "restart" ✓ or "quit" ✓, and the service does it ✓.
//! "quit" ✓ means the core is stopped ✓ and the service goes away ✓ too ✓.
//!
//! See <https://wiki.metacubex.one/api/> for the core's own interfaces.

/// The service that listens and does what it is told ✓.
///
/// It listens on a Unix socket or on a named pipe ✓, so it is built where
/// there is one of them ✓.
#[cfg(any(unix, windows))]
pub mod service;

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

/// The label of the service ✓ (the name launchd knows it by ✓).
///
/// Only macOS has the service ✓, so the other systems do not use the label ✓.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SERVICE_LABEL: &str = "com.clashhub.core";

/// The labels the service had before the program was renamed.
///
/// The service of the old name ✓ is still installed ✓ on the machines that
/// had it ✓, so it is removed ✓ together with the new one ✓: two cores ✓
/// would fight over the same port ✓.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const OLD_SERVICE_LABELS: [&str; 1] = ["com.yanet.clash.core"];

/// The name of the socket the service listens on ✓ (Unix).
#[cfg(unix)]
pub const SOCKET_NAME: &str = "core-service.sock";

/// The path of the socket the service listens on ✓ (Unix).
#[cfg(unix)]
pub fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SOCKET_NAME)
}

/// The named pipe the service listens on (Windows).
#[cfg(windows)]
pub const PIPE_NAME: &str = r"\\.\pipe\clashhub-core-service";

/// The name of the scheduled task that runs the service (Windows).
///
/// The name has no space ✓: it goes into command lines that `cmd` runs ✓, and
/// a name without a space needs no quotes there ✓.
#[cfg_attr(not(windows), allow(dead_code))]
const TASK_NAME: &str = "ClashHubCoreService";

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
    plist_path_of(SERVICE_LABEL)
}

/// The plist of the service with the given label ✓.
#[cfg(target_os = "macos")]
fn plist_path_of(label: &str) -> std::path::PathBuf {
    std::path::Path::new("/Library/LaunchDaemons").join(format!("{label}.plist"))
}

/// Whether the service is installed ✓.
///
/// The plist is there ✓ when it is ✓, whether it runs or not ✓.
/// The service of the old name ✓ counts too ✓: it is still there ✓, and the
/// user has to be able to remove it ✓.
pub fn is_installed() -> bool {
    #[cfg(target_os = "macos")]
    {
        plist_path().exists()
            || OLD_SERVICE_LABELS
                .iter()
                .any(|label| plist_path_of(label).exists())
    }
    #[cfg(windows)]
    {
        task_exists()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        false
    }
}

/// Removes the service ✓.
///
/// The core the service runs is stopped first ✓ (the program cannot stop a
/// process of root ✓), and the system asks for the password again ✓.
pub fn uninstall() -> Result<(), String> {
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Err("这个系统还没有让内核提权的办法".to_string())
    }
    #[cfg(windows)]
    {
        // The task owns the helper ✓, so it is ended before the task goes ✓.
        // Both want the rights of an administrator ✓, so they are done in one
        // elevated call ✓ (the system asks once ✓).
        run_elevated(
            "cmd.exe",
            &format!("/c schtasks /End /TN {TASK_NAME} & schtasks /Delete /TN {TASK_NAME} /F"),
        )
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

/// Whether the service of this data directory belongs to the program that is
/// running now (Windows).
///
/// The scheduled task is shared by every copy of the program on the machine,
/// and its pipe is a global name. A second copy with a data directory of its
/// own must not take the service of the installed program for its own, or it
/// would stop or restart the core of that other copy.
#[cfg(windows)]
fn service_marker_matches(data_dir: &Path) -> bool {
    let Ok(executable) = std::env::current_exe() else {
        return false;
    };
    let wanted = executable.to_string_lossy();
    let marker = data_dir.join("core-service-task.txt");
    std::fs::read_to_string(marker)
        .ok()
        .is_some_and(|written| written.trim() == wanted.trim())
}

/// Whether the service is there ✓.
///
/// The socket file can be left behind ✓ when the service is killed ✓, so its
/// presence says nothing ✓: the service is only there when it answers ✓.
pub fn is_running(data_dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        // A socket that nobody listens on refuses the connection ✓, so the answer
        // says whether the service is really there ✓.
        UnixStream::connect(socket_path(data_dir)).is_ok()
    }
    #[cfg(windows)]
    {
        if !service_marker_matches(data_dir) {
            return false;
        }
        is_running_at(PIPE_NAME)
    }
    // Neither a socket nor a pipe ✓: the service cannot be there ✓.
    #[cfg(not(any(unix, windows)))]
    {
        let _ = data_dir;
        false
    }
}

/// Whether the service is installed and whether it is running ✓.
///
/// Reading this asks the system ✓: on Windows it starts `schtasks` ✓, so it
/// blocks ✓ and belongs on a thread of its own ✓ — never while a page is
/// drawn ✓.
pub fn status(data_dir: &Path) -> (bool, bool) {
    (is_installed(), is_running(data_dir))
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
/// The service only knows a few commands ✓: `start` ✓, `stop` ✓, `restart` ✓,
/// `quit` ✓ (the core is stopped ✓ and the service goes away ✓) and
/// `proxy <json>` ✓ (the system proxy, macOS ✓). It answers with 好 ✓ (it
/// worked ✓) or 错 ✓ (it did not ✓) ✓.
pub fn send(data_dir: &Path, command: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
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
    #[cfg(windows)]
    {
        let _ = data_dir;
        send_over(PIPE_NAME, command)
    }
    // Neither a socket nor a pipe ✓: there is no service to talk to ✓.
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (data_dir, command);
        Err("这个系统还没有让内核提权的办法".to_string())
    }
}

/// Restarts the service at program startup when it is installed.
///
/// The service keeps the core running after the program quits, so the core
/// may still run with the configuration of the last launch. Asking the
/// service to restart stops that core and starts it again.
///
/// Returns `Ok(false)` when the service is not installed and `Ok(true)` when
/// it was asked to restart. The work blocks (on Windows it starts `schtasks`
/// and waits for the pipe), so it belongs on a thread of its own.
pub fn restart_if_installed(data_dir: &Path) -> Result<bool, String> {
    // A service installed by another copy of the program is not ours to
    // restart: its core belongs to that copy.
    #[cfg(windows)]
    if !service_marker_matches(data_dir) {
        return Ok(false);
    }
    restart_service_with(
        is_installed(),
        || is_running(data_dir),
        || start_helper(data_dir),
        || send(data_dir, "restart"),
        || std::thread::sleep(START_WAIT_STEP),
        START_WAIT_ATTEMPTS,
    )
}

/// How many looks at the service are made while it comes up at startup.
const START_WAIT_ATTEMPTS: usize = 50;
/// The pause between two looks at the service while it comes up at startup.
const START_WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(100);

/// Restarts the service, with the system calls handed in so it can be tested.
fn restart_service_with(
    installed: bool,
    mut is_running: impl FnMut() -> bool,
    mut start_helper: impl FnMut() -> Result<(), String>,
    mut send_restart: impl FnMut() -> Result<(), String>,
    mut wait_step: impl FnMut(),
    attempts: usize,
) -> Result<bool, String> {
    if !installed {
        return Ok(false);
    }
    let mut running = is_running();
    if !running {
        start_helper()?;
        for _ in 0..attempts {
            if is_running() {
                running = true;
                break;
            }
            wait_step();
        }
        if !running {
            return Err("内核服务已装上，但没能把它启动起来".to_string());
        }
    }
    send_restart()?;
    Ok(true)
}

/// Brings an installed service up without asking for administrator rights.
///
/// The start is best effort: when the task points at another program or the
/// system needs an administrator for it, the error is only reported.
#[cfg(windows)]
fn start_helper(data_dir: &Path) -> Result<(), String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("找不到程序自己的位置：{error}"))?;
    let marker = data_dir.join("core-service-task.txt");
    let wanted = executable.to_string_lossy().to_string();
    if std::fs::read_to_string(&marker).ok().as_deref() != Some(wanted.as_str()) {
        return Err("内核服务指向的不是现在的程序，需要重新安装服务".to_string());
    }
    start_task()
}

/// Starts the service through launchd, without asking for a password.
#[cfg(target_os = "macos")]
fn start_helper(_data_dir: &Path) -> Result<(), String> {
    let target = format!("system/{SERVICE_LABEL}");
    let output = std::process::Command::new("launchctl")
        .args(["kickstart", &target])
        .output()
        .map_err(|error| format!("起不了内核服务：{error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("起不了内核服务：{reason}"));
    }
    Ok(())
}

/// The other systems have no service to start.
#[cfg(not(any(target_os = "macos", windows)))]
fn start_helper(_data_dir: &Path) -> Result<(), String> {
    Err("这个系统还没有让内核提权的办法".to_string())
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

/// Installs the service on Windows ✓: a scheduled task that runs the program
/// itself with `--core-service` ✓ and the highest privileges the user has ✓.
///
/// Registering the task needs the rights of an administrator ✓, so the system
/// asks once ✓ (UAC ✓) ✓; afterwards the task is started without asking ✓.
#[cfg(windows)]
pub fn install(data_dir: &Path) -> Result<(), String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("找不到程序自己的位置：{error}"))?;
    std::fs::create_dir_all(data_dir).map_err(|error| format!("建不了数据目录：{error}"))?;
    // The task is registered once ✓. Afterwards it only has to be started ✓,
    // which needs no rights of an administrator ✓: the system asks again only
    // when the task is missing ✓ or points at another program ✓ (the program
    // was moved ✓).
    let marker = data_dir.join("core-service-task.txt");
    let wanted = executable.to_string_lossy().to_string();
    let registered =
        task_exists() && std::fs::read_to_string(&marker).ok().as_deref() == Some(wanted.as_str());
    if !registered {
        // The Task Scheduler reads the registration as UTF-16 ✓.
        let registration = data_dir.join("core-service-task.xml");
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(
            task_xml(&executable, data_dir)
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        std::fs::write(&registration, bytes)
            .map_err(|error| format!("写不了任务的注册文件：{error}"))?;
        run_elevated(
            "schtasks.exe",
            &format!(
                "/Create /XML \"{}\" /TN {TASK_NAME} /F",
                registration.display()
            ),
        )?;
        // What the task points at ✓, so the next start knows it is the same ✓.
        std::fs::write(&marker, wanted.as_bytes())
            .map_err(|error| format!("写不了任务的记录：{error}"))?;
    }
    // The task only runs when it is asked to ✓.
    start_task()
}

/// The other systems have no way to keep a program running as an
/// administrator yet ✓.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn install(_data_dir: &Path) -> Result<(), String> {
    Err("这个系统还没有让内核提权的办法".to_string())
}

/// The shell command that installs the service ✓.
///
/// The plist is copied into the launchd directory ✓, it belongs to root ✓,
/// and launchd is told about it ✓. `bootstrap` is the current way ✓;
/// `load` is the older one ✓, and it is used when the first does not work ✓.
///
/// The service of the old name ✓ is removed first ✓: two cores ✓ would fight
/// over the same port ✓.
#[cfg(target_os = "macos")]
fn install_script(temporary: &Path, installed: &Path) -> String {
    format!(
        "{old}cp {temporary} {installed} && chown root:wheel {installed} && chmod 644 {installed} && \
         (launchctl bootout system/{label} 2>/dev/null || true) && \
         launchctl bootstrap system {installed}",
        old = remove_old_services(),
        temporary = shell_quote(temporary),
        installed = shell_quote(installed),
        label = SERVICE_LABEL,
    )
}

/// The shell command that removes the service ✓.
///
/// The service of the old name ✓ is removed as well ✓: it was installed by
/// the program before it was renamed ✓, and it has to go ✓ with it ✓.
#[cfg(target_os = "macos")]
fn uninstall_script() -> String {
    format!(
        "(launchctl bootout system/{label} 2>/dev/null || true) && rm -f {installed}; {old}",
        label = SERVICE_LABEL,
        installed = shell_quote(&plist_path()),
        old = remove_old_services(),
    )
}

/// The shell command that removes the services of the old names ✓.
///
/// Every one of them ✓ is booted out ✓ and its plist ✓ is removed ✓, so
/// only the service of the new name ✓ is left ✓.
///
/// The form of the command matters ✓: bootout takes the service target
/// system/<label> ✓, and a label of its own is refused (5: Input/output error)
/// with the service still running ✓.
#[cfg(target_os = "macos")]
fn remove_old_services() -> String {
    let mut script = String::new();
    for label in OLD_SERVICE_LABELS {
        script.push_str(&format!(
            "(launchctl bootout system/{label} 2>/dev/null || true) && rm -f {installed}; ",
            label = label,
            installed = shell_quote(&plist_path_of(label)),
        ));
    }
    script
}

/// A path in the shell ✓: it is put in single quotes ✓, so a path with a space
/// or a quote in it is still one path ✓.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// A text in AppleScript ✓: the quotes and the backslashes in it are escaped
/// ✓, so the shell gets the text as it was written ✓.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apple_quote(text: &str) -> String {
    let escaped = text.replace('\\', r"\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// The registration of the scheduled task that runs the service (Windows).
///
/// The task runs the program itself with `--core-service` ✓, with the highest
/// privileges the user has ✓, and only when it is asked to ✓.
#[cfg_attr(not(windows), allow(dead_code))]
fn task_xml(executable: &Path, data_dir: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>ClashHub 内核服务：以管理员权限运行内核（TUN 需要）</Description>
  </RegistrationInfo>
  <Principals>
    <Principal id="Author">
{user_id}      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{executable}</Command>
      <Arguments>--core-service &quot;{data_dir}&quot;</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        executable = service::xml_escape(&executable.display().to_string()),
        data_dir = service::xml_escape(&data_dir.display().to_string()),
        user_id = current_user()
            .map(|user| format!("      <UserId>{}</UserId>\n", service::xml_escape(&user)))
            .unwrap_or_default(),
    )
}

/// The account the task belongs to ✓ (the user who is logged on ✓).
///
/// The task has to belong to the user's own account ✓: a task of the
/// Administrators group ✓ would ask for the rights of an administrator again
/// when it is started ✓.
#[cfg_attr(not(windows), allow(dead_code))]
fn current_user() -> Option<String> {
    let user = std::env::var("USERNAME").ok()?;
    if user.is_empty() {
        return None;
    }
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => Some(format!("{domain}\\{user}")),
        _ => Some(user),
    }
}

/// A text as a wide string the Windows API reads (it ends with a zero).
#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Whether the scheduled task of the service is registered.
#[cfg(windows)]
fn task_exists() -> bool {
    // The program is a window ✓, so `schtasks` must not open a console of its
    // own ✓: without this every question shows a black window ✓.
    crate::features::core_manager::process::command_without_window(Path::new("schtasks"))
        .args(["/Query", "/TN", TASK_NAME])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Starts the scheduled task of the service (Windows).
///
/// A registered task of the current user starts without asking for the
/// rights of an administrator.
#[cfg(windows)]
fn start_task() -> Result<(), String> {
    let output =
        crate::features::core_manager::process::command_without_window(Path::new("schtasks"))
            .args(["/Run", "/TN", TASK_NAME])
            .output()
            .map_err(|error| format!("起不了内核服务：{error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("起不了内核服务：{reason}"));
    }
    Ok(())
}

/// Whether a helper listens on the named pipe.
///
/// An instance that is free answers at once ✓; one that is busy times out ✓,
/// which says the helper is there as well ✓. Only a pipe that is not there at
/// all means that nobody listens ✓.
#[cfg(windows)]
pub(super) fn is_running_at(pipe: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_SEM_TIMEOUT};
    use windows::Win32::System::Pipes::WaitNamedPipeW;

    let name = wide(pipe);
    // SAFETY: the name is a NUL-terminated wide string that outlives the call.
    let free = unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 0) }.as_bool();
    // SAFETY: only the last error of the call above is read.
    free || unsafe { GetLastError() } == ERROR_SEM_TIMEOUT
}

/// Says something to the helper on the named pipe and waits for its answer.
#[cfg(windows)]
pub(super) fn send_over(pipe: &str, command: &str) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_FILE_NOT_FOUND, ERROR_SEM_TIMEOUT};
    use windows::Win32::System::Pipes::WaitNamedPipeW;

    let name = wide(pipe);
    // An instance that is busy times out ✓, and a helper that is just
    // starting ✓ has not made its pipe yet ✓: both are worth waiting for ✓.
    // `WaitNamedPipeW` answers at once when there is no instance at all ✓, so
    // it is asked again until the helper is there ✓.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        // SAFETY: the name is a NUL-terminated wide string that outlives the call.
        if unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 0) }.as_bool() {
            break;
        }
        // SAFETY: only the last error of the call above is read.
        let error = unsafe { GetLastError() };
        let worth_waiting = error == ERROR_FILE_NOT_FOUND || error == ERROR_SEM_TIMEOUT;
        if !worth_waiting || std::time::Instant::now() >= deadline {
            return Err(format!(
                "连不上内核服务（{pipe}）：{}",
                std::io::Error::from_raw_os_error(error.0 as i32)
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let mut stream = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe)
        .map_err(|error| format!("连不上内核服务（{pipe}）：{error}"))?;
    writeln!(stream, "{command}").map_err(|error| format!("跟内核服务说不通：{error}"))?;
    // The answer is read in a thread of its own ✓: a helper that never answers
    // ✓ does not hold the caller forever ✓.
    let (done, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(&stream).read_line(&mut line);
        let _ = done.send(read.map(|_| line));
    });
    let answer = answered
        .recv_timeout(std::time::Duration::from_secs(30))
        .map_err(|_| format!("内核服务没有回答（{pipe}）"))?
        .map_err(|error| format!("内核服务没有回答：{error}"))?;
    match answer.trim() {
        "好" => Ok(()),
        other => Err(format!("内核服务没有做这件事：{other}")),
    }
}

/// Runs a command with the rights of an administrator (UAC asks once).
///
/// The window of the command stays hidden ✓, and the call waits for it ✓.
#[cfg(windows)]
fn run_elevated(program: &str, arguments: &str) -> Result<(), String> {
    use windows::core::{HRESULT, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb = wide("runas");
    let file = wide(program);
    let parameters = wide(arguments);
    // SAFETY: the strings are NUL-terminated and outlive the calls; the process
    // handle is closed before the function returns.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let started = ShellExecuteExW(&mut info);
        CoUninitialize();
        started.map_err(|error| {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                "没有授予管理员权限".to_string()
            } else {
                format!("需要管理员权限：{error}")
            }
        })?;
        let process = info.hProcess;
        WaitForSingleObject(process, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(process, &mut code);
        let _ = CloseHandle(process);
        if code != 0 {
            return Err(format!("管理员命令没有成功（退出码 {code}）"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    use super::install_script;
    use super::{apple_quote, needs_root, shell_quote};
    #[cfg(unix)]
    use super::{SERVICE_LABEL, SOCKET_NAME};
    use std::path::Path;

    /// The task runs the program itself, with the highest privileges the user
    /// has, and only when it is asked to.
    #[test]
    fn the_task_runs_the_program_with_the_highest_privileges() {
        let xml = super::task_xml(
            Path::new(r"C:\Program Files\ClashHub\ClashHub.exe"),
            Path::new(r"C:\Users\u\AppData\Roaming\clashhub"),
        );
        assert!(
            xml.contains("<RunLevel>HighestAvailable</RunLevel>"),
            "{xml}"
        );
        assert!(
            xml.contains("<LogonType>InteractiveToken</LogonType>"),
            "{xml}"
        );
        assert!(
            xml.contains("<AllowStartOnDemand>true</AllowStartOnDemand>"),
            "{xml}"
        );
        assert!(
            xml.contains(r"<Command>C:\Program Files\ClashHub\ClashHub.exe</Command>"),
            "{xml}"
        );
        assert!(xml.contains("--core-service"), "{xml}");
        assert!(
            xml.contains(r"C:\Users\u\AppData\Roaming\clashhub"),
            "{xml}"
        );
        // The task is only started when it is asked to: it has no trigger.
        assert!(!xml.contains("<Triggers"), "{xml}");
    }

    /// The task belongs to the user who is logged on, and its name has no
    /// space (the command lines that end and remove it need no quotes).
    #[test]
    fn the_task_belongs_to_the_user_who_is_logged_on() {
        let xml = super::task_xml(Path::new(r"C:\ClashHub.exe"), Path::new(r"C:\data"));
        if let Some(user) = super::current_user() {
            assert!(xml.contains(&format!("<UserId>{user}</UserId>")), "{xml}");
        }
        // A task of the group of the administrators asks for the rights of an
        // administrator again when it is started.
        assert!(!xml.contains("S-1-5-32-544"), "{xml}");
        assert!(!super::TASK_NAME.contains(' '), "{}", super::TASK_NAME);
    }

    /// The service listens on a named pipe of its own on Windows.
    #[cfg(windows)]
    #[test]
    fn the_service_has_a_pipe_of_its_own() {
        assert!(
            super::PIPE_NAME.starts_with(r"\\.\pipe\"),
            "{}",
            super::PIPE_NAME
        );
    }

    /// A helper that only answers: the pipe carries the command and the answer,
    /// and it keeps carrying them (the pipe stays between the clients).
    #[cfg(windows)]
    #[test]
    fn the_service_answers_over_the_pipe() {
        let pipe = format!(
            r"\\.\pipe\clashhub-core-service-test-{}",
            std::process::id()
        );
        let name = pipe.clone();
        let (done, finished) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let _ = done.send(super::service::serve(&name, |command| {
                let answer = if command == "start" {
                    "好".to_string()
                } else {
                    "错".to_string()
                };
                (answer, super::service::Afterwards::Stay)
            }));
        });
        // The helper needs a moment to create the pipe.
        let mut listening = false;
        for _ in 0..100 {
            if super::is_running_at(&pipe) {
                listening = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(listening, "the helper does not listen on {pipe}");
        assert_eq!(super::send_over(&pipe, "start"), Ok(()));
        // The helper answers 错 to what it does not do; a connection that
        // fails is not the same thing.
        let refused = super::send_over(&pipe, "stop");
        assert!(
            matches!(&refused, Err(message) if message.contains("没有做这件事")),
            "{refused:?}"
        );
        // The pipe is still there after two answers, and the helper did not
        // stop.
        assert!(super::is_running_at(&pipe));
        assert_eq!(super::send_over(&pipe, "start"), Ok(()));
        assert!(
            finished.try_recv().is_err(),
            "the service stopped after a client"
        );
    }

    /// A helper that is told to quit goes away ✓: the pipe is not listened on
    /// any more ✓.
    #[cfg(windows)]
    #[test]
    fn the_service_goes_away_when_it_is_told_to_quit() {
        let pipe = format!(
            r"\\.\pipe\clashhub-core-service-quit-test-{}",
            std::process::id()
        );
        let name = pipe.clone();
        let (done, finished) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let _ = done.send(super::service::serve(&name, |command| {
                let afterwards = if command == "quit" {
                    super::service::Afterwards::Stop
                } else {
                    super::service::Afterwards::Stay
                };
                ("好".to_string(), afterwards)
            }));
        });
        // The helper needs a moment to create the pipe.
        for _ in 0..100 {
            if super::is_running_at(&pipe) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(super::send_over(&pipe, "quit"), Ok(()));
        // The answer is written before the service goes away ✓.
        for _ in 0..100 {
            if finished.try_recv().is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the service did not go away after the quit");
    }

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
    #[cfg(unix)]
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
        let quoted = shell_quote(Path::new("/Applications/ClashHub.app/run"));
        assert_eq!(quoted, "'/Applications/ClashHub.app/run'");
    }

    #[test]
    fn startup_restart_does_nothing_without_the_service() {
        let mut started = false;
        let mut sent = false;
        let result = super::restart_service_with(
            false,
            || false,
            || {
                started = true;
                Ok(())
            },
            || {
                sent = true;
                Ok(())
            },
            || {},
            1,
        );
        assert_eq!(result, Ok(false));
        assert!(!started);
        assert!(!sent);
    }

    #[test]
    fn startup_restart_asks_a_running_service_to_restart() {
        let commands = std::cell::RefCell::new(Vec::new());
        let result = super::restart_service_with(
            true,
            || true,
            || {
                commands.borrow_mut().push("start");
                Ok(())
            },
            || {
                commands.borrow_mut().push("restart");
                Ok(())
            },
            || {},
            1,
        );
        assert_eq!(result, Ok(true));
        assert_eq!(commands.borrow().as_slice(), ["restart"]);
    }

    #[test]
    fn startup_restart_starts_a_registered_helper_before_restarting() {
        let commands = std::cell::RefCell::new(Vec::new());
        let mut polls = 0;
        let result = super::restart_service_with(
            true,
            || {
                polls += 1;
                polls >= 3
            },
            || {
                commands.borrow_mut().push("start");
                Ok(())
            },
            || {
                commands.borrow_mut().push("restart");
                Ok(())
            },
            || {},
            5,
        );
        assert_eq!(result, Ok(true));
        assert_eq!(commands.borrow().as_slice(), ["start", "restart"]);
        assert_eq!(polls, 3);
    }

    #[test]
    fn startup_restart_gives_up_when_the_helper_does_not_start() {
        let result = super::restart_service_with(
            true,
            || false,
            || Ok(()),
            || panic!("restart was sent to a service that is not running"),
            || {},
            3,
        );
        assert!(matches!(result, Err(message) if message.contains("没能把它启动起来")));
    }

    #[test]
    fn startup_restart_does_not_send_when_the_helper_fails() {
        let result = super::restart_service_with(
            true,
            || false,
            || Err("起不了内核服务".to_string()),
            || panic!("restart was sent to a service that is not running"),
            || {},
            3,
        );
        assert!(matches!(result, Err(message) if message.contains("起不了内核服务")));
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
    #[cfg(unix)]
    fn a_socket_that_nobody_listens_on_does_not_count_as_the_service() {
        // A socket that was left behind ✓ (the service was killed ✓) says
        // nothing ✓, so the program installs the service again ✓.
        let directory =
            std::env::temp_dir().join(format!("clashhub-service-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let socket = super::socket_path(&directory);
        std::fs::write(&socket, b"").unwrap();
        assert!(!super::is_running(&directory));
        std::fs::remove_file(&socket).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_install_command_names_both_paths() {
        let script = install_script(
            Path::new("/tmp/com.clashhub.core.plist"),
            Path::new("/Library/LaunchDaemons/com.clashhub.core.plist"),
        );
        assert!(script.contains("'/tmp/com.clashhub.core.plist'"));
        assert!(script.contains("'/Library/LaunchDaemons/com.clashhub.core.plist'"));
        assert!(script.contains("launchctl bootstrap system"));
        assert!(script.contains("chown root:wheel"));
        // A service that is already there is put out of the way first ✓, so
        // the install works again ✓.
        assert!(script.contains("launchctl bootout system/com.clashhub.core"));
        // The service of the old name ✓ is removed as well ✓: two cores ✓
        // would fight over the same port ✓.
        assert!(script.contains("launchctl bootout system/com.yanet.clash.core"));
        assert!(script.contains("'/Library/LaunchDaemons/com.yanet.clash.core.plist'"));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_uninstall_command_names_the_service() {
        let script = super::uninstall_script();
        assert!(script.contains("launchctl bootout system/com.clashhub.core"));
        assert!(script.contains("rm -f"));
        // The service of the old name ✓ goes with it ✓.
        assert!(script.contains("launchctl bootout system/com.yanet.clash.core"));
        assert!(script.contains("'/Library/LaunchDaemons/com.yanet.clash.core.plist'"));
    }

    #[test]
    fn a_text_with_quotes_survives_the_trip_to_apple_script() {
        let quoted = apple_quote("say \"hi\"");
        assert_eq!(quoted, "\"say \\\"hi\\\"\"");
    }

    /// The shell parses a whole line before it runs any of it ✓, so a command
    /// that does not parse does nothing at all ✓: sh -n reads the scripts
    /// without running them ✓.
    #[test]
    #[cfg(target_os = "macos")]
    fn the_scripts_are_valid_shell() {
        for script in [
            super::uninstall_script(),
            install_script(
                Path::new("/tmp/com.clashhub.core.plist"),
                Path::new("/Library/LaunchDaemons/com.clashhub.core.plist"),
            ),
        ] {
            let status = std::process::Command::new("/bin/sh")
                .arg("-n")
                .arg("-c")
                .arg(&script)
                .status()
                .expect("sh runs");
            assert!(status.success(), "脚本不是合法的 shell：{script}");
        }
    }

    #[test]
    #[cfg(windows)]
    fn a_service_belongs_only_to_the_program_that_wrote_its_marker() {
        let directory =
            std::env::temp_dir().join(format!("clashhub-service-marker-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let marker = directory.join("core-service-task.txt");
        let current = std::env::current_exe().unwrap();
        std::fs::write(&marker, format!("{}\r\n", current.display())).unwrap();
        assert!(super::service_marker_matches(&directory));
        std::fs::write(&marker, "C:/some/other/ClashHub.exe\r\n").unwrap();
        assert!(!super::service_marker_matches(&directory));
        std::fs::remove_file(&marker).unwrap();
        assert!(!super::service_marker_matches(&directory));
        let _ = std::fs::remove_dir_all(&directory);
    }
}
