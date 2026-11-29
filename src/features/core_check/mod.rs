//! Asks the core whether it accepts a runtime configuration.
//!
//! The node groups and the policy groups become proxy groups of the core, and
//! the rules point at those groups. A name that is taken, a group without
//! members or a rule that points at a group that does not exist are all
//! refused by the core — but only when it starts. This module catches that
//! before the change is saved, by writing the configuration to a temporary file
//! and letting the core read it (`mihomo -t`).

use std::path::{Path, PathBuf};

use serde_yaml::Value;

use crate::features::core_manager;

/// The prefix of the temporary configuration's name.
///
/// The name carries the process id and a counter, so two checks never write to
/// the same file. The file is removed when the check is done.
pub const CHECK_FILE_PREFIX: &str = "runtime.check";

/// Counts the temporary configurations, so two checks in the same process do
/// not share a file.
static CHECK_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Asks the core whether it accepts a runtime configuration.
///
/// The configuration is written to a temporary file in the application data
/// directory and checked with `mihomo -t`. The reason the core gives is
/// returned as the error.
///
/// A core that is not installed is not an error: there is nothing to check
/// with, so the configuration is accepted.
pub fn check(value: &Value) -> Result<(), String> {
    let Ok(executable) = core_manager::mihomo_path() else {
        return Ok(());
    };
    let Ok(data_dir) = core_manager::app_data_dir() else {
        return Ok(());
    };
    check_with_core(&executable, &data_dir, value)
}

/// Asks the core at this path whether it accepts a runtime configuration.
///
/// The core reads the configuration from a temporary file in the data
/// directory, so the relative paths in it (the geo data, for instance) resolve
/// the same way they do for the configuration the core really runs.
pub fn check_with_core(executable: &Path, data_dir: &Path, value: &Value) -> Result<(), String> {
    let path = temporary_path(data_dir);
    let yaml = crate::features::runtime_config::format_yaml(value)?;
    if let Err(error) = std::fs::write(&path, yaml) {
        return Err(format!("无法写入临时配置：{error}"));
    }
    let result = core_manager::process::validate_config(executable, data_dir, &path);
    // The temporary configuration is of no use afterwards, whether the core
    // accepted it or not.
    let _ = std::fs::remove_file(&path);
    match result {
        Ok(()) => Ok(()),
        Err(output) => Err(reason_from_output(&output)),
    }
}

/// The path of the temporary configuration.
///
/// Every check gets its own file, so a check that runs while another one is
/// still going does not read the other's configuration.
pub fn temporary_path(data_dir: &Path) -> PathBuf {
    let counter = CHECK_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    data_dir.join(format!(
        "{CHECK_FILE_PREFIX}.{}.{counter}.yaml",
        std::process::id()
    ))
}

/// The reason the core gives for refusing a configuration.
///
/// The core logs its errors as `level=error msg="..."`, with a timestamp in
/// front. Only the message is of use to the user, so the rest is dropped. The
/// messages of several errors are joined.
pub fn reason_from_output(output: &str) -> String {
    let reasons: Vec<String> = output.lines().filter_map(error_message).collect();
    if reasons.is_empty() {
        // The core did not say what was wrong; show what it did say.
        let trimmed = output.trim();
        return if trimmed.is_empty() {
            "内核没有说明原因".to_string()
        } else {
            trimmed.to_string()
        };
    }
    format!("内核校验未通过：{}", reasons.join("；"))
}

/// The message of a log line that reports an error, if it is one.
fn error_message(line: &str) -> Option<String> {
    if !line.contains("level=error") {
        return None;
    }
    let start = line.find("msg=\"")? + "msg=\"".len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    let message = rest[..end].trim();
    (!message.is_empty()).then(|| message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_of_an_error_is_the_message_without_the_timestamp() {
        let output = concat!(
            "time=\"2026-11-02T08:15:39.250038000+08:00\" level=info ",
            "msg=\"Start initial configuration in progress\"\n",
            "time=\"2026-11-02T08:15:39.250038000+08:00\" level=error ",
            "msg=\"ProxyGroup 香港: duplicate group name\"\n",
            "configuration file /tmp/x.yaml test failed\n",
        );
        let reason = reason_from_output(output);
        assert!(
            reason.contains("ProxyGroup 香港: duplicate group name"),
            "{reason}"
        );
        assert!(!reason.contains("Start initial configuration"), "{reason}");
        assert!(!reason.contains("level=info"), "{reason}");
        assert!(!reason.contains("test failed"), "{reason}");
    }

    #[test]
    fn several_errors_are_joined() {
        let output = concat!(
            "level=error msg=\"第一个问题\"\n",
            "level=error msg=\"第二个问题\"\n",
        );
        let reason = reason_from_output(output);
        assert!(reason.contains("第一个问题"), "{reason}");
        assert!(reason.contains("第二个问题"), "{reason}");
    }

    #[test]
    fn an_output_without_an_error_is_shown_as_it_is() {
        let reason = reason_from_output("something went wrong\n");
        assert!(reason.contains("something went wrong"), "{reason}");
    }

    #[test]
    fn an_empty_output_gets_a_reason_of_its_own() {
        let reason = reason_from_output("   ");
        assert!(reason.contains("内核没有说明原因"), "{reason}");
    }

    #[test]
    fn the_temporary_configuration_lives_in_the_data_directory() {
        let path = temporary_path(Path::new("/data"));
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(CHECK_FILE_PREFIX), "{name}");
        assert!(name.ends_with(".yaml"), "{name}");
        assert_eq!(path.parent(), Some(Path::new("/data")));
    }

    /// A directory of its own, so the tests do not touch the data directory of
    /// the application.
    fn temporary_data_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "clashhub-core-check-test-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    /// The temporary configurations that are in the data directory.
    fn temporary_files(data_dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(data_dir)
            .unwrap_or_else(|_| std::fs::read_dir(".").unwrap())
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().to_string_lossy().into_owned();
                name.starts_with(CHECK_FILE_PREFIX).then_some(name)
            })
            .collect();
        names.sort();
        names
    }

    /// The core is asked whether it accepts a configuration.
    ///
    /// The test is skipped when the core is not installed, so the suite still
    /// runs on a machine without it.
    #[test]
    fn the_core_refuses_a_configuration_with_two_groups_of_the_same_name() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let data_dir = temporary_data_dir("refuses");
        let config = concat!(
            "mode: rule\n",
            "proxies:\n",
            "  - name: n1\n",
            "    type: socks5\n",
            "    server: 127.0.0.1\n",
            "    port: 1080\n",
            "proxy-groups:\n",
            "  - name: 香港\n",
            "    type: select\n",
            "    proxies: [n1]\n",
            "  - name: 香港\n",
            "    type: select\n",
            "    proxies: [n1]\n",
            "rules:\n",
            "  - MATCH,DIRECT\n",
        );
        let value: serde_yaml::Value = serde_yaml::from_str(config).unwrap();
        let error = check_with_core(&executable, &data_dir, &value).unwrap_err();
        assert!(error.contains("duplicate group name"), "{error}");
        assert!(error.contains("内核校验未通过"), "{error}");

        // The temporary configuration is removed afterwards.
        assert!(temporary_files(&data_dir).is_empty());
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    /// The core accepts a configuration it can run.
    #[test]
    fn the_core_accepts_a_configuration_it_can_run() {
        let Ok(executable) = crate::features::core_manager::mihomo_path_on_this_machine() else {
            return;
        };
        let data_dir = temporary_data_dir("accepts");
        let config = concat!(
            "mode: rule\n",
            "proxies:\n",
            "  - name: n1\n",
            "    type: socks5\n",
            "    server: 127.0.0.1\n",
            "    port: 1080\n",
            "proxy-groups:\n",
            "  - name: 一个组\n",
            "    type: select\n",
            "    proxies: [n1]\n",
            "rules:\n",
            "  - MATCH,DIRECT\n",
        );
        let value: serde_yaml::Value = serde_yaml::from_str(config).unwrap();
        assert_eq!(check_with_core(&executable, &data_dir, &value), Ok(()));
        assert!(temporary_files(&data_dir).is_empty());
        let _ = std::fs::remove_dir_all(&data_dir);
    }
}
