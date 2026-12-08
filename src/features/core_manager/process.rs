//! mihomo process bookkeeping: PID file format and identity checks.
//!
//! Pure helpers only. Spawning and signalling live in the process controller so
//! these rules can be tested without starting a real core.

use std::path::{Path, PathBuf};

/// Contents of `core/mihomo.pid`: the PID and the executable it was started from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PidRecord {
    pub pid: u32,
    pub executable: PathBuf,
}

impl PidRecord {
    pub fn to_file_contents(&self) -> String {
        format!("{}\n{}\n", self.pid, self.executable.display())
    }

    pub fn parse(contents: &str) -> Result<Self, String> {
        let mut lines = contents.lines();
        let pid = lines
            .next()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .ok_or_else(|| "PID 文件缺少进程号".to_string())?;
        let pid = pid
            .parse::<u32>()
            .map_err(|_| format!("PID 文件中的进程号无效：{pid}"))?;
        let executable = lines
            .next()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .ok_or_else(|| "PID 文件缺少可执行路径".to_string())?;
        Ok(Self {
            pid,
            executable: PathBuf::from(executable),
        })
    }
}

/// Returns true only when a process's executable path is exactly the managed core.
///
/// Name-only matching is not enough: another application may run its own
/// `mihomo` binary (for example from a different application support directory).
pub fn is_managed_executable(observed: &Path, expected: &Path) -> bool {
    #[cfg(windows)]
    {
        // Windows does not tell the cases of a path apart, and the system may
        // report the path in another case than the one the program built.
        observed
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        observed == expected
    }
}

/// A command that starts a program without a console window.
///
/// The program itself is a window (`windows_subsystem = "windows"`), so Windows
/// opens a black console for every console program it starts. The core and the
/// commands that ask it something must not show one.
pub fn command_without_window(program: &Path) -> std::process::Command {
    // Only Windows changes the command; elsewhere the binding is never
    // changed, and the linter would call the `mut` unused.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        command.creation_flags(CREATE_NO_WINDOW.0);
    }
    command
}

/// Returns true when a stored PID record may be trusted for the managed core.
pub fn record_matches_core(record: &PidRecord, expected: &Path) -> bool {
    is_managed_executable(&record.executable, expected)
}

/// Reads the full executable path of a running process.
///
/// Returns `None` when the process does not exist or its path cannot be read.
/// On macOS this yields the full path for mihomo; for ordinary commands it may
/// return only the command name, which safely fails the identity check.
pub fn observed_executable(pid: u32) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        let output = std::process::Command::new("ps")
            .args(["-o", "comm=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (!text.is_empty()).then(|| PathBuf::from(text))
    }
    #[cfg(windows)]
    {
        observed_executable_on_windows(pid)
    }
}

/// Reads the full executable path of a running process on Windows.
///
/// `ps` does not exist there; the path is asked of the system itself, so no
/// other program is started for it.
#[cfg(windows)]
fn observed_executable_on_windows(pid: u32) -> Option<PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    // SAFETY: the handle is opened with the least rights that read the path,
    // and it is closed before the function returns.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let answer = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        answer.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(
            &buffer[..length as usize],
        )))
    }
}

/// Returns true when `pid` is alive and running the managed core executable.
pub fn is_managed_process(pid: u32, expected: &Path) -> bool {
    observed_executable(pid).is_some_and(|observed| is_managed_executable(&observed, expected))
}

/// Runs `mihomo -t` against `config`. Returns the last lines of output on failure.
pub fn validate_config(executable: &Path, data_dir: &Path, config: &Path) -> Result<(), String> {
    let output = command_without_window(executable)
        .arg("-d")
        .arg(data_dir)
        .arg("-f")
        .arg(config)
        .arg("-t")
        .output()
        .map_err(|error| format!("无法执行内核校验：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Err(tail_lines(&text, OUTPUT_TAIL_LINES))
}

/// Number of trailing output lines kept for display.
pub const OUTPUT_TAIL_LINES: usize = 40;

/// Lifecycle of the managed mihomo core as shown on the core page.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CoreRunState {
    /// No managed process is known to be running.
    #[default]
    Stopped,
    /// A start request is in progress. `geodata` is set while files download.
    Starting {
        geodata: Option<super::geodata::GeodataProgress>,
    },
    /// The managed process is alive; `pid` identifies it.
    Running { pid: u32 },
    /// A stop request is in progress.
    Stopping,
    /// The process was running but exited on its own.
    Exited { code: Option<i32>, output: String },
    /// Start or validation failed; `message` explains why.
    Failed(String),
}

impl CoreRunState {
    /// Whether a start/stop/restart request may be issued in this state.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Starting { .. } | Self::Stopping)
    }

    pub fn running_pid(&self) -> Option<u32> {
        match self {
            Self::Running { pid } => Some(*pid),
            _ => None,
        }
    }
}

/// Keeps only the last `count` lines of `text`.
pub fn tail_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}

/// Time the child must survive after spawn before it counts as started.
pub const STARTUP_SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

/// Time the log writer is given to catch up with the output of the core.
///
/// The output is written by another thread, so the log may be a moment behind
/// when the core stops.
pub const OUTPUT_SETTLE: std::time::Duration = std::time::Duration::from_millis(100);

/// Validates the config, spawns the managed core, and records its PID.
///
/// Output goes to `log_path` (appended). Returns the PID once the process has
/// survived `STARTUP_SETTLE`; an early exit is reported with the log tail.
pub fn start_managed(
    executable: &Path,
    data_dir: &Path,
    config: &Path,
    pid_path: &Path,
    log_path: &Path,
) -> Result<u32, String> {
    validate_config(executable, data_dir, config)?;

    // The core cannot bind to a socket file that is still there.
    crate::features::core_manager::remove_controller_socket();

    if let Some(record) = read_record(pid_path) {
        if is_managed_process(record.pid, executable) {
            return Err(format!("内核已在运行（PID {}）", record.pid));
        }
    }
    let _ = std::fs::remove_file(pid_path);

    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("无法创建日志目录：{error}"))?;
    }

    let mut child = command_without_window(executable)
        .arg("-d")
        .arg(data_dir)
        .arg("-f")
        .arg(config)
        .stdin(std::process::Stdio::null())
        // The output comes through a pipe, so the program writes it into the
        // log itself. That way the log is rotated while the core runs.
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("无法启动内核：{error}"))?;
    let pid = child.id();
    crate::features::logging::attach_core_output(child.stdout.take(), child.stderr.take());
    crate::features::logging::core_line(&format!("内核已启动（PID {pid}）"));

    std::thread::sleep(STARTUP_SETTLE);
    if let Ok(Some(status)) = child.try_wait() {
        // The output is written by another thread, so it may not be in the log
        // yet.
        std::thread::sleep(OUTPUT_SETTLE);
        let output = std::fs::read_to_string(log_path).unwrap_or_default();
        return Err(format!(
            "内核启动后立即退出（{}）\n{}",
            describe_status(status.code()),
            tail_lines(&output, OUTPUT_TAIL_LINES)
        ));
    }

    let record = PidRecord {
        pid,
        executable: executable.to_path_buf(),
    };
    std::fs::write(pid_path, record.to_file_contents())
        .map_err(|error| format!("无法写入 PID 文件：{error}"))?;
    Ok(pid)
}

/// Stops the core recorded in `pid_path` and removes the record.
///
/// Returns `Ok(false)` when no managed core was running.
pub fn stop_recorded(
    executable: &Path,
    pid_path: &Path,
    grace: std::time::Duration,
) -> Result<bool, String> {
    let stopped = match read_record(pid_path) {
        Some(record) if record_matches_core(&record, executable) => {
            stop_managed(record.pid, executable, grace)?
        }
        _ => false,
    };
    let _ = std::fs::remove_file(pid_path);
    Ok(stopped)
}

/// Reports the state of the core recorded in `pid_path`.
///
/// A stale or foreign record is cleaned up and reported as stopped.
pub fn probe_recorded(executable: &Path, pid_path: &Path, log_path: &Path) -> CoreRunState {
    match read_record(pid_path) {
        Some(record)
            if record_matches_core(&record, executable)
                && is_managed_process(record.pid, executable) =>
        {
            CoreRunState::Running { pid: record.pid }
        }
        Some(record) if record_matches_core(&record, executable) => {
            let _ = std::fs::remove_file(pid_path);
            let output = std::fs::read_to_string(log_path).unwrap_or_default();
            CoreRunState::Exited {
                code: None,
                output: tail_lines(&output, OUTPUT_TAIL_LINES),
            }
        }
        Some(_) => {
            let _ = std::fs::remove_file(pid_path);
            CoreRunState::Stopped
        }
        None => CoreRunState::Stopped,
    }
}

/// Reads and parses the PID file. Missing or malformed files yield `None`.
pub fn read_record(pid_path: &Path) -> Option<PidRecord> {
    let contents = std::fs::read_to_string(pid_path).ok()?;
    PidRecord::parse(&contents).ok()
}

fn describe_status(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("退出码 {code}"),
        None => "被信号终止".to_string(),
    }
}

/// Sends a signal to `pid` through the system `kill` command.
#[cfg(unix)]
fn send_signal(pid: u32, signal: &str) -> Result<(), String> {
    let status = std::process::Command::new("kill")
        .args([signal, &pid.to_string()])
        .status()
        .map_err(|error| format!("发送 {signal} 失败：{error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("发送 {signal} 到进程 {pid} 失败"))
    }
}

/// Stops the managed core: SIGTERM, then SIGKILL after `grace` if still alive.
///
/// The identity is re-checked before every signal so a reused PID is never killed.
/// Returns `Ok(false)` when the process was not running (nothing to stop).
pub fn stop_managed(pid: u32, expected: &Path, grace: std::time::Duration) -> Result<bool, String> {
    if !is_managed_process(pid, expected) {
        return Ok(false);
    }
    #[cfg(unix)]
    {
        send_signal(pid, "-TERM")?;

        let deadline = std::time::Instant::now() + grace;
        while std::time::Instant::now() < deadline {
            if !is_managed_process(pid, expected) {
                return Ok(true);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        if is_managed_process(pid, expected) {
            send_signal(pid, "-KILL")?;
        }
        Ok(true)
    }
    // Windows has no SIGTERM, and a core without a console cannot be sent a
    // CTRL_BREAK either, so the process is ended directly.
    #[cfg(windows)]
    {
        terminate_process(pid)?;
        let deadline = std::time::Instant::now() + grace;
        while std::time::Instant::now() < deadline {
            if !is_managed_process(pid, expected) {
                return Ok(true);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(true)
    }
}

/// Ends the process at once.
#[cfg(windows)]
fn terminate_process(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    // SAFETY: the handle is opened for ending the process only, and it is
    // closed right after.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|error| format!("打不开进程 {pid}：{error}"))?;
        let ended = TerminateProcess(handle, 0);
        let _ = CloseHandle(handle);
        ended.map_err(|error| format!("停不掉进程 {pid}：{error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_pid_record() {
        let record = PidRecord {
            pid: 4242,
            executable: PathBuf::from("/data/core/mihomo"),
        };
        let parsed = PidRecord::parse(&record.to_file_contents()).unwrap();
        assert_eq!(parsed, record);
    }

    #[test]
    fn keeps_only_the_tail_of_output() {
        assert_eq!(tail_lines("a\nb\nc", 2), "b\nc");
        assert_eq!(tail_lines("a\nb", 5), "a\nb");
        assert_eq!(tail_lines("", 3), "");
    }

    #[test]
    fn rejects_malformed_pid_records() {
        assert!(PidRecord::parse("").is_err());
        assert!(PidRecord::parse("not-a-number\n/x\n").is_err());
        assert!(PidRecord::parse("123\n").is_err());
        assert!(PidRecord::parse("123\n\n").is_err());
    }

    /// Paths are compared the way the system compares them: Windows does not
    /// tell the cases of a path apart, Unix does.
    #[test]
    fn paths_are_compared_the_way_the_system_compares_them() {
        let expected = Path::new("/data/core/mihomo");
        let other_case = Path::new("/DATA/Core/Mihomo");
        assert_eq!(
            is_managed_executable(other_case, expected),
            cfg!(windows),
            "Windows has to accept another case, Unix must not"
        );
    }

    /// A console program that stays alive for about half a minute.
    #[cfg(windows)]
    fn long_running_child() -> std::process::Child {
        std::process::Command::new("cmd")
            .args(["/c", "ping", "-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("cmd starts")
    }

    /// The path of a running process is read on Windows, without `ps`.
    #[cfg(windows)]
    #[test]
    fn the_path_of_a_running_process_is_read_on_windows() {
        let mut child = long_running_child();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let observed = observed_executable(child.id());
        let _ = child.kill();
        let _ = child.wait();
        let observed = observed.expect("the path of the running process");
        assert!(
            observed
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with("cmd.exe"),
            "{observed:?}"
        );
    }

    /// A process the program started is stopped on Windows, without `kill`.
    #[cfg(windows)]
    #[test]
    fn a_process_the_program_started_is_stopped_on_windows() {
        let mut child = long_running_child();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let expected = observed_executable(child.id()).expect("the path of the process");
        let stopped = stop_managed(child.id(), &expected, std::time::Duration::from_secs(5));
        let gone = !is_managed_process(child.id(), &expected);
        let _ = child.wait();
        assert!(stopped.unwrap(), "the process was not stopped");
        assert!(gone, "the process is still there");
    }

    #[test]
    fn accepts_only_the_exact_managed_path() {
        let expected = Path::new("/home/u/Library/Application Support/clashhub/core/mihomo");
        assert!(is_managed_executable(expected, expected));
        assert!(!is_managed_executable(
            Path::new("/home/u/Library/Application Support/clashbar/core/mihomo"),
            expected
        ));
        assert!(!is_managed_executable(Path::new("mihomo"), expected));
    }

    #[cfg(unix)]
    #[test]
    fn stops_a_managed_process_started_from_its_own_path() {
        use std::os::unix::fs::PermissionsExt as _;
        use std::time::Duration;

        let dir = std::env::temp_dir().join(format!(
            "clashhub-proc-test-{}/core dir",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let executable = dir.join("fakecore");
        std::fs::copy("/bin/sleep", &executable).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut child = std::process::Command::new(&executable)
            .arg("300")
            .spawn()
            .unwrap();
        let pid = child.id();
        std::thread::sleep(Duration::from_millis(300));

        assert!(is_managed_process(pid, &executable));
        assert!(!is_managed_process(pid, &dir.join("other")));

        let stopped = stop_managed(pid, &executable, Duration::from_secs(5)).unwrap();
        assert!(stopped);
        let _ = child.wait();
        assert!(!is_managed_process(pid, &executable));

        assert!(!stop_managed(pid, &executable, Duration::from_secs(1)).unwrap());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[cfg(unix)]
    fn managed_fixture(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("clashhub-probe-test-{}-{name}", std::process::id()));
        let core = root.join("core dir");
        std::fs::create_dir_all(&core).unwrap();
        let executable = core.join("fakecore");
        std::fs::copy("/bin/sleep", &executable).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
        let pid_path = core.join("mihomo.pid");
        let log_path = core.join("mihomo.log");
        (root, executable, pid_path, log_path)
    }

    #[cfg(unix)]
    #[test]
    fn probe_reports_running_then_exited_after_unexpected_death() {
        use std::time::Duration;
        let (root, executable, pid_path, log_path) = managed_fixture("exit");
        std::fs::write(&log_path, "line one\nfatal: port in use\n").unwrap();

        let mut child = std::process::Command::new(&executable)
            .arg("300")
            .spawn()
            .unwrap();
        let pid = child.id();
        std::fs::write(
            &pid_path,
            PidRecord {
                pid,
                executable: executable.clone(),
            }
            .to_file_contents(),
        )
        .unwrap();
        assert_eq!(
            probe_recorded(&executable, &pid_path, &log_path),
            CoreRunState::Running { pid }
        );

        let _ = child.kill();
        let _ = child.wait();
        std::thread::sleep(Duration::from_millis(100));

        match probe_recorded(&executable, &pid_path, &log_path) {
            CoreRunState::Exited { output, .. } => assert!(output.contains("port in use")),
            other => panic!("expected Exited, got {other:?}"),
        }
        assert!(!pid_path.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn graceful_stop_is_not_reported_as_exit() {
        use std::time::Duration;
        let (root, executable, pid_path, log_path) = managed_fixture("stop");
        let mut child = std::process::Command::new(&executable)
            .arg("300")
            .spawn()
            .unwrap();
        let pid = child.id();
        std::fs::write(
            &pid_path,
            PidRecord {
                pid,
                executable: executable.clone(),
            }
            .to_file_contents(),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(200));

        assert!(stop_recorded(&executable, &pid_path, Duration::from_secs(5)).unwrap());
        let _ = child.wait();
        assert_eq!(
            probe_recorded(&executable, &pid_path, &log_path),
            CoreRunState::Stopped
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn foreign_record_is_discarded_not_adopted() {
        let (root, executable, pid_path, log_path) = managed_fixture("foreign");
        let other = root.join("other").join("mihomo");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(
            &pid_path,
            PidRecord {
                pid: std::process::id(),
                executable: other,
            }
            .to_file_contents(),
        )
        .unwrap();

        assert_eq!(
            probe_recorded(&executable, &pid_path, &log_path),
            CoreRunState::Stopped
        );
        assert!(!pid_path.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn record_is_trusted_only_for_matching_path() {
        let expected = Path::new("/data/core/mihomo");
        let same = PidRecord {
            pid: 1,
            executable: PathBuf::from("/data/core/mihomo"),
        };
        let other = PidRecord {
            pid: 1,
            executable: PathBuf::from("/other/core/mihomo"),
        };
        assert!(record_matches_core(&same, expected));
        assert!(!record_matches_core(&other, expected));
    }
}
