//! The system proxy: the settings of the computer that the traffic goes
//! through the core.
//!
//! The program tells the system which proxy to use, so the programs on this
//! computer go through the core without being told. Three things are
//! configured:
//!
//! - **the address** the system is told to use ✓ (the host and the port of
//!   the core ✓),
//! - **the mode** ✓: a fixed address ✓, or a PAC file ✓ that says where to
//!   send every address ✓,
//! - **the bypass** ✓: the addresses that go out directly ✓.
//!
//! The guard watches the setting of the system ✓: when something else
//! changes it, the program puts it back ✓. That is what the guard interval
//! is for ✓.
//!
//! The PAC file is written next to the other files of the program ✓, so the
//! system can read it ✓.

use std::path::PathBuf;

use crate::features::application_config::ApplicationSettings;

/// The name of the PAC file in the data directory of the program.
const PAC_FILE: &str = "proxy.pac";

/// The proxy the system is told to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyAddress {
    /// The host the system is told to use.
    pub host: String,
    /// The port the system is told to use.
    pub port: u16,
}

impl ProxyAddress {
    /// Reads the address, which is written as `host:port`.
    ///
    /// The port has to be there ✓: without it the system would use some
    /// other port ✓ and the traffic would not arrive ✓.
    pub fn parse(address: &str) -> Result<Self, String> {
        let address = address.trim();
        let (host, port) = address
            .rsplit_once(':')
            .ok_or_else(|| format!("代理地址要写成「主机:端口」，现在是「{address}」"))?;
        let host = host.trim();
        if host.is_empty() {
            return Err(format!("代理地址里没有主机：「{address}」"));
        }
        let port: u16 = port
            .trim()
            .parse()
            .map_err(|_| format!("代理地址里的端口不是数字：「{address}」"))?;
        Ok(Self {
            host: host.to_string(),
            port,
        })
    }

    /// The address as the system wants it: `host:port`.
    pub fn as_string(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// The same host, another port.
    pub fn with_port(&self, port: u16) -> Self {
        Self {
            host: self.host.clone(),
            port,
        }
    }
}

/// The port the system proxy points at.
///
/// The core listens on `mixed-port`, so the proxy points there. The port of the
/// setting is only used when the core has no such port.
pub fn core_port(mixed_port: f64, fallback: u16) -> u16 {
    if mixed_port > 0.0 && mixed_port <= f64::from(u16::MAX) {
        mixed_port as u16
    } else {
        fallback
    }
}

/// The address the system proxy points at: the host of the setting and the port
/// of the core.
fn address_from_settings(cx: &gpui_kit::App) -> Result<ProxyAddress, String> {
    let mixed_port = cx
        .global::<crate::features::mihomo_config::MihomoSettings>()
        .number_at("mixed-port");
    address_for(&ApplicationSettings::system_proxy_address(cx), mixed_port)
}

/// The address of the proxy for a setting and the port of the core.
///
/// The host is the one of the setting, the port is the one of the core.
pub fn address_for(setting: &str, mixed_port: f64) -> Result<ProxyAddress, String> {
    let address = ProxyAddress::parse(setting)?;
    Ok(address.with_port(core_port(mixed_port, address.port)))
}

/// The PAC file the system reads when it is in the PAC mode.
///
/// The file sends everything to the proxy ✓, and the addresses of the bypass
/// list go out directly ✓.
pub fn pac_content(address: &ProxyAddress, bypass: &[String]) -> String {
    let mut content = String::from(
        "// This file is written by the program. It sends everything to the proxy.\n\
         function FindProxyForURL(url, host) {\n",
    );
    let bypassed = bypass
        .iter()
        .map(|entry| format!("\"{}\"", entry.replace('"', "\\\"")))
        .collect::<Vec<String>>()
        .join(", ");
    if !bypassed.is_empty() {
        content.push_str(&format!(
            "  var bypass = [{bypassed}];\n  for (var i = 0; i < bypass.length; i++) {{\n    if (host === bypass[i] || shExpMatch(host, bypass[i])) {{ return \"DIRECT\"; }}\n  }}\n"
        ));
    }
    // Everything else goes through the proxy: there is no quiet way out, so
    // the traffic that should go through the proxy does go through it.
    content.push_str(&format!(
        "  return \"PROXY {}\";\n}}\n",
        address.as_string()
    ));
    content
}

/// The file the PAC mode writes, in the data directory of the program.
pub fn pac_path() -> Result<PathBuf, String> {
    Ok(crate::features::core_manager::app_data_dir()
        .map_err(|error| format!("找不到程序的数据目录：{error}"))?
        .join(PAC_FILE))
}

/// Writes the PAC file and returns its path.
pub fn write_pac(address: &ProxyAddress, bypass: &[String]) -> Result<PathBuf, String> {
    let path = pac_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("建 PAC 文件的目录失败：{error}"))?;
    }
    std::fs::write(&path, pac_content(address, bypass))
        .map_err(|error| format!("写 PAC 文件失败：{error}"))?;
    Ok(path)
}

/// The values of the internet settings the system proxy uses.
///
/// Only Windows keeps the system proxy there, but the rules about what they
/// have to say are plain, so they live here where they can be tested.
///
/// Only the Windows module and the tests use them: on the other systems they
/// are not built at all, so the linter does not call them dead code.
#[cfg(any(windows, test))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct InternetSettings {
    /// `ProxyEnable`: whether the fixed address is used.
    proxy_enable: bool,
    /// `ProxyServer`: the fixed address, when there is one.
    proxy_server: Option<String>,
    /// `ProxyOverride`: the addresses that go out directly.
    proxy_override: Option<String>,
    /// `AutoConfigURL`: the PAC file the system reads, when there is one.
    auto_config_url: Option<String>,
}

/// The address of the PAC file the way the system reads it:
/// `file:///C:/dir/proxy.pac`.
#[cfg(any(windows, test))]
fn pac_file_url(path: &std::path::Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

/// Whether the settings of the system are what the program wants them to be.
///
/// The fixed address and the PAC file are two ways of saying the same thing, so
/// only one of them is in use while the proxy is on. With the proxy off nothing
/// of the program is in use; a PAC file of another program is left alone in the
/// fixed mode, because the program only turns its own proxy off.
#[cfg(any(windows, test))]
fn is_what_is_wanted(
    enabled: bool,
    pac_mode: bool,
    address: &ProxyAddress,
    pac_url: Option<&str>,
    current: &InternetSettings,
) -> bool {
    if !enabled {
        return !current.proxy_enable && (!pac_mode || current.auto_config_url.is_none());
    }
    if pac_mode {
        return !current.proxy_enable && current.auto_config_url.as_deref() == pac_url;
    }
    current.proxy_enable
        && current.auto_config_url.is_none()
        && current.proxy_server.as_deref() == Some(address.as_string().as_str())
}

/// Tells the system to use the proxy, or to stop using it.
///
/// The PAC mode writes the PAC file and points the system at it ✓; the fixed
/// mode tells the system the address of the proxy ✓. Either way the bypass
/// list is the same ✓.
pub fn apply(
    enabled: bool,
    pac_mode: bool,
    address: &ProxyAddress,
    bypass: &[String],
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::apply(enabled, pac_mode, address, bypass);
    #[cfg(target_os = "linux")]
    return linux::apply(enabled, pac_mode, address, bypass);
    #[cfg(target_os = "windows")]
    return windows::apply(enabled, pac_mode, address, bypass);
    #[allow(unreachable_code)]
    Err("这个系统上还不能设置系统代理".to_string())
}

/// The system proxy of macOS.
#[cfg(target_os = "macos")]
mod macos {
    use super::ProxyAddress;
    use std::process::Command;

    /// The network services of the system, the ones that are on.
    fn services() -> Result<Vec<String>, String> {
        let output = Command::new("networksetup")
            .arg("-listallnetworkservices")
            .output()
            .map_err(|error| format!("读系统的网络服务失败：{error}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        // The first line says that the services follow, and a service that is
        // turned off is written with an asterisk in front of its name.
        Ok(text
            .lines()
            .skip(1)
            .map(|line| line.trim())
            .filter(|line| !line.is_empty() && !line.starts_with('*'))
            .map(|line| line.to_string())
            .collect())
    }

    /// Runs the commands of the system proxy.
    ///
    /// The settings of the network services are the system's own ✓, so they
    /// may only be changed by an administrator ✓. The program asks for the
    /// password of the system ✓, the way the other programs of the system do
    /// ✓.
    fn run(program: &str, arguments: &[&str]) -> Result<(), String> {
        let mut command = vec![program.to_string()];
        command.extend(arguments.iter().map(|argument| argument.to_string()));
        let script = command
            .iter()
            .map(|part| part.replace('\\', "\\\\").replace('"', "\\\""))
            .collect::<Vec<String>>()
            .join(" ");
        let output = Command::new("osascript")
            .arg("-e")
            .arg(format!(
                "do shell script \"{script}\" with administrator privileges"
            ))
            .output()
            .map_err(|error| format!("跑 osascript 失败：{error}"))?;
        if !output.status.success() {
            return Err(format!(
                "改系统的代理设置失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(())
    }

    /// Whether the system proxy of the system is what the settings say.
    pub(super) fn matches(
        enabled: bool,
        address: &ProxyAddress,
        pac_mode: bool,
    ) -> Result<bool, String> {
        for service in services()? {
            if pac_mode {
                let output = Command::new("networksetup")
                    .arg("-getautoproxyurl")
                    .arg(&service)
                    .output()
                    .map_err(|error| format!("读系统的自动代理失败：{error}"))?;
                let text = String::from_utf8_lossy(&output.stdout);
                if text.contains("Enabled: Yes") != enabled {
                    return Ok(false);
                }
                continue;
            }
            let output = Command::new("networksetup")
                .arg("-getwebproxy")
                .arg(&service)
                .output()
                .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
            let text = String::from_utf8_lossy(&output.stdout);
            let enabled = text.contains("Enabled: Yes");
            let server = text
                .lines()
                .find_map(|line| line.strip_prefix("Server: "))
                .unwrap_or_default()
                .trim();
            let port = text
                .lines()
                .find_map(|line| line.strip_prefix("Port: "))
                .unwrap_or_default()
                .trim();
            if text.contains("Enabled: Yes") != enabled {
                return Ok(false);
            }
            if enabled && (server != address.host || port != address.port.to_string()) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The bypass list, as the system wants it: one entry after another.
    fn bypass_arguments(bypass: &[String]) -> Vec<String> {
        bypass.iter().map(|entry| entry.to_string()).collect()
    }

    pub(super) fn apply(
        enabled: bool,
        pac_mode: bool,
        address: &ProxyAddress,
        bypass: &[String],
    ) -> Result<(), String> {
        let services = services()?;
        if services.is_empty() {
            return Err("系统里没有可用的网络服务".to_string());
        }
        // The PAC file is written before the system is pointed at it, so the
        // system never reads a file that is not there yet.
        let pac = if pac_mode {
            Some(super::pac_path()?)
        } else {
            None
        };
        for service in &services {
            if let Some(path) = &pac {
                let url = format!("file://{}", path.display());
                run(
                    "networksetup",
                    &[
                        "-setautoproxyurl",
                        service,
                        &url,
                        "-setautoproxystate",
                        service,
                        "on",
                    ],
                )?;
            } else {
                run(
                    "networksetup",
                    &[
                        "-setwebproxy",
                        service,
                        &address.host,
                        &address.port.to_string(),
                        "-setwebproxystate",
                        service,
                        if enabled { "on" } else { "off" },
                        "-setsecurewebproxy",
                        service,
                        &address.host,
                        &address.port.to_string(),
                        "-setsecurewebproxystate",
                        service,
                        if enabled { "on" } else { "off" },
                        "-setsocksfirewallproxy",
                        service,
                        &address.host,
                        &address.port.to_string(),
                        "-setsocksfirewallproxystate",
                        service,
                        if enabled { "on" } else { "off" },
                    ],
                )?;
            }
            let mut arguments = vec!["-setproxybypassdomains".to_string(), service.to_string()];
            arguments.extend(bypass_arguments(bypass));
            let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
            run("networksetup", &borrowed)?;
        }
        Ok(())
    }
}

/// The system proxy of Linux, which the desktop settings keep.
#[cfg(target_os = "linux")]
mod linux {
    use super::ProxyAddress;

    fn run(arguments: &[&str]) -> Result<(), String> {
        let output = std::process::Command::new("gsettings")
            .args(arguments)
            .output()
            .map_err(|error| format!("跑 gsettings 失败：{error}"))?;
        if !output.status.success() {
            return Err(format!(
                "gsettings 没有成功：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(())
    }

    /// Whether the system proxy is what the settings say.
    pub(super) fn matches(
        enabled: bool,
        address: &ProxyAddress,
        pac_mode: bool,
    ) -> Result<bool, String> {
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.system.proxy", "mode"])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        let mode = String::from_utf8_lossy(&output.stdout);
        if pac_mode {
            return Ok(mode.contains("auto") == enabled);
        }
        if mode.contains("manual") != enabled {
            return Ok(false);
        }
        if !enabled {
            return Ok(true);
        }
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.system.proxy.http", "host"])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        let host = String::from_utf8_lossy(&output.stdout);
        if !host.contains(&address.host) {
            return Ok(false);
        }
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.system.proxy.http", "port"])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        let port = String::from_utf8_lossy(&output.stdout);
        Ok(port.contains(&address.port.to_string()))
    }

    pub(super) fn apply(
        enabled: bool,
        pac_mode: bool,
        address: &ProxyAddress,
        bypass: &[String],
    ) -> Result<(), String> {
        if pac_mode {
            let path = super::pac_path()?;
            let url = format!("file://{}", path.display());
            run(&["set", "org.gnome.system.proxy", "mode", "auto"])?;
            run(&["set", "org.gnome.system.proxy", "autoproxy-url", &url])?;
        } else {
            run(&[
                "set",
                "org.gnome.system.proxy",
                "mode",
                if enabled { "manual" } else { "none" },
            ])?;
            run(&["set", "org.gnome.system.proxy.http", "host", &address.host])?;
            run(&[
                "set",
                "org.gnome.system.proxy.http",
                "port",
                &address.port.to_string(),
            ])?;
            run(&["set", "org.gnome.system.proxy.socks", "host", &address.host])?;
            run(&[
                "set",
                "org.gnome.system.proxy.socks",
                "port",
                &address.port.to_string(),
            ])?;
        }
        let list = bypass
            .iter()
            .map(|entry| entry.as_str())
            .collect::<Vec<&str>>()
            .join(",");
        run(&[
            "set",
            "org.gnome.system.proxy",
            "ignore-hosts",
            &format!("['{list}']"),
        ])?;
        Ok(())
    }
}

/// The system proxy of Windows, which the settings of the internet keep.
#[cfg(target_os = "windows")]
mod windows {
    use super::{is_what_is_wanted, pac_file_url, InternetSettings, ProxyAddress};

    /// The place the settings of the internet are kept.
    const SETTINGS: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings";

    /// `reg` without a console window of its own ✓: the program is a window ✓,
    /// so every console program it starts would show a black window ✓.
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

    /// The data of a value of the settings, when it is there.
    ///
    /// `reg query` answers with one line per value: the name, the type and the
    /// data. A value that is not there makes the command fail.
    fn query(name: &str) -> Result<Option<String>, String> {
        let output = reg_command()
            .args(["query", SETTINGS, "/v", name])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        if !output.status.success() {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.lines().find_map(|line| {
            let rest = line.trim_start().strip_prefix(name)?;
            let mut parts = rest.split_whitespace();
            // The type of the value, then the data.
            let _kind = parts.next()?;
            Some(parts.collect::<Vec<_>>().join(" "))
        }))
    }

    /// The settings of the internet as the system has them.
    fn read() -> Result<InternetSettings, String> {
        Ok(InternetSettings {
            proxy_enable: query("ProxyEnable")?.as_deref() == Some("0x1"),
            proxy_server: query("ProxyServer")?,
            proxy_override: query("ProxyOverride")?,
            auto_config_url: query("AutoConfigURL")?,
        })
    }

    fn set(name: &str, kind: &str, data: &str) -> Result<(), String> {
        run(&["add", SETTINGS, "/v", name, "/t", kind, "/d", data, "/f"])
    }

    /// Removes a value that is there; one that is not there is left alone.
    fn remove(name: &str) -> Result<(), String> {
        if query(name)?.is_some() {
            run(&["delete", SETTINGS, "/v", name, "/f"])?;
        }
        Ok(())
    }

    /// Whether the system proxy is what the settings say.
    pub(super) fn matches(
        enabled: bool,
        address: &ProxyAddress,
        pac_mode: bool,
    ) -> Result<bool, String> {
        let pac_url = if pac_mode {
            Some(pac_file_url(&super::pac_path()?))
        } else {
            None
        };
        Ok(is_what_is_wanted(
            enabled,
            pac_mode,
            address,
            pac_url.as_deref(),
            &read()?,
        ))
    }

    pub(super) fn apply(
        enabled: bool,
        pac_mode: bool,
        address: &ProxyAddress,
        bypass: &[String],
    ) -> Result<(), String> {
        if pac_mode {
            // The PAC file is pointed at while the proxy is on, and taken away
            // when it is off: a PAC file that stays would keep sending the
            // traffic of the system to the core.
            if enabled {
                let path = super::pac_path()?;
                set("AutoConfigURL", "REG_SZ", &pac_file_url(&path))?;
            } else {
                remove("AutoConfigURL")?;
            }
            set("AutoDetect", "REG_DWORD", "0")?;
            // The fixed address says the same thing; it is not used at the same time.
            set("ProxyEnable", "REG_DWORD", "0")?;
            return Ok(());
        }
        if enabled {
            // The fixed address is used, so a PAC file that is still there would
            // take its place.
            remove("AutoConfigURL")?;
            set("AutoDetect", "REG_DWORD", "0")?;
            set("ProxyServer", "REG_SZ", &address.as_string())?;
            set("ProxyOverride", "REG_SZ", &bypass.join(";"))?;
        }
        set("ProxyEnable", "REG_DWORD", if enabled { "1" } else { "0" })?;
        Ok(())
    }
}

/// Whether the system proxy of the system is what the settings say.
///
/// The guard uses it ✓: the proxy is only put back when something else
/// changed it ✓.
pub fn matches_settings(cx: &gpui_kit::App, running: bool) -> Result<bool, String> {
    let enabled = ApplicationSettings::system_proxy(cx) && running;
    let address = address_from_settings(cx)?;
    let pac_mode = ApplicationSettings::system_proxy_pac(cx);
    #[cfg(target_os = "macos")]
    return macos::matches(enabled, &address, pac_mode);
    #[cfg(target_os = "linux")]
    return linux::matches(enabled, &address, pac_mode);
    #[cfg(target_os = "windows")]
    return windows::matches(enabled, &address, pac_mode);
    #[allow(unreachable_code)]
    Ok(false)
}

/// The bypass list, as the settings write it: one address after another.
pub fn bypass_list(text: &str) -> Vec<String> {
    text.split([',', '\n', ' '])
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.to_string())
        .collect()
}

/// Writes the PAC file again, so it holds the address of the core that is
/// in the settings now.
///
/// The file is written whether the PAC mode is on or off, so the file the
/// user opens is never an old one. The system is not touched here.
pub fn refresh_pac(cx: &gpui_kit::App) -> Result<(), String> {
    let address = address_from_settings(cx)?;
    let bypass = bypass_list(&ApplicationSettings::system_proxy_bypass(cx));
    write_pac(&address, &bypass)?;
    Ok(())
}

/// Puts the system proxy on the system again, the way the settings say.
///
/// The core may listen on another port now, so the address the proxy points
/// at is put on the system again: the PAC file is written again and the fixed
/// address is set again. The proxy is only on when the core runs, because it
/// points at the core.
pub fn refresh(cx: &gpui_kit::App) -> Result<(), String> {
    // The file always says what the settings say.
    refresh_pac(cx)?;
    // The system proxy points at the core, so it is only put on when the core
    // is there: otherwise it would point nowhere.
    if crate::features::core_manager::core_is_running() {
        apply_from_settings(cx, true)?;
    }
    Ok(())
}

/// Puts the system proxy on the system, the way the settings say.
///
/// The settings are the ones of the program: whether the proxy is on, which
/// address it points at, whether it is a PAC file and what goes out directly.
///
/// `running` says whether the core runs ✓. The proxy points at the core ✓, so
/// it is only on when the core is there ✓; otherwise the traffic would go
/// nowhere ✓.
pub fn apply_from_settings(cx: &gpui_kit::App, running: bool) -> Result<(), String> {
    let enabled = ApplicationSettings::system_proxy(cx) && running;
    let address = address_from_settings(cx)?;
    let bypass = bypass_list(&ApplicationSettings::system_proxy_bypass(cx));
    // The file is written every time, so it always says what the settings
    // say - also when the system proxy is off, so the file the user opens is
    // not an old one.
    refresh_pac(cx)?;
    apply(
        enabled,
        ApplicationSettings::system_proxy_pac(cx),
        &address,
        &bypass,
    )
}

#[cfg(test)]
mod tests {
    use super::{pac_content, ProxyAddress};

    #[test]
    fn an_address_is_a_host_and_a_port() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        assert_eq!(address.host, "127.0.0.1");
        assert_eq!(address.port, 7890);
        assert_eq!(address.as_string(), "127.0.0.1:7890");
    }

    #[test]
    fn an_address_without_a_port_is_refused() {
        assert!(ProxyAddress::parse("127.0.0.1").is_err());
        assert!(ProxyAddress::parse("127.0.0.1:").is_err());
        assert!(ProxyAddress::parse(":7890").is_err());
        assert!(ProxyAddress::parse("127.0.0.1:abc").is_err());
    }

    #[test]
    fn the_bypass_list_is_one_address_after_another() {
        let list = super::bypass_list("localhost, 127.0.0.1\n*.local");
        assert_eq!(list, vec!["localhost", "127.0.0.1", "*.local"]);
    }

    #[test]
    fn the_pac_file_sends_everything_to_the_proxy() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        let content = pac_content(&address, &[]);
        assert!(content.contains("PROXY 127.0.0.1:7890"));
        // Without a bypass list there is nothing that goes out directly.
        assert!(!content.contains("var bypass"));
    }

    fn settings(
        proxy_enable: bool,
        server: Option<&str>,
        auto_config: Option<&str>,
    ) -> super::InternetSettings {
        super::InternetSettings {
            proxy_enable,
            proxy_server: server.map(str::to_string),
            proxy_override: None,
            auto_config_url: auto_config.map(str::to_string),
        }
    }

    #[test]
    fn the_pac_file_is_addressed_the_way_the_system_reads_it() {
        assert_eq!(
            super::pac_file_url(std::path::Path::new("/home/u/proxy.pac")),
            "file:///home/u/proxy.pac"
        );
        assert_eq!(
            super::pac_file_url(std::path::Path::new(r"C:\Users\u\AppData\proxy.pac")),
            "file:///C:/Users/u/AppData/proxy.pac"
        );
    }

    #[test]
    fn the_fixed_address_is_what_is_wanted_when_it_is_on() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        assert!(super::is_what_is_wanted(
            true,
            false,
            &address,
            None,
            &settings(true, Some("127.0.0.1:7890"), None)
        ));
        // Another address, the switch off, or a PAC file that is still there.
        assert!(!super::is_what_is_wanted(
            true,
            false,
            &address,
            None,
            &settings(true, Some("127.0.0.1:1"), None)
        ));
        assert!(!super::is_what_is_wanted(
            true,
            false,
            &address,
            None,
            &settings(false, Some("127.0.0.1:7890"), None)
        ));
        assert!(!super::is_what_is_wanted(
            true,
            false,
            &address,
            None,
            &settings(true, Some("127.0.0.1:7890"), Some("file:///x.pac"))
        ));
    }

    #[test]
    fn the_pac_file_is_what_is_wanted_when_it_is_on() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        let wanted = "file:///C:/data/proxy.pac";
        assert!(super::is_what_is_wanted(
            true,
            true,
            &address,
            Some(wanted),
            &settings(false, None, Some(wanted))
        ));
        // A fixed proxy that is still on, another file, or none at all.
        assert!(!super::is_what_is_wanted(
            true,
            true,
            &address,
            Some(wanted),
            &settings(true, Some("127.0.0.1:7890"), Some(wanted))
        ));
        assert!(!super::is_what_is_wanted(
            true,
            true,
            &address,
            Some(wanted),
            &settings(false, None, Some("file:///other.pac"))
        ));
        assert!(!super::is_what_is_wanted(
            true,
            true,
            &address,
            Some(wanted),
            &settings(false, None, None)
        ));
    }

    #[test]
    fn nothing_of_the_program_is_wanted_when_it_is_off() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        assert!(super::is_what_is_wanted(
            false,
            false,
            &address,
            None,
            &settings(false, Some("127.0.0.1:7890"), None)
        ));
        assert!(super::is_what_is_wanted(
            false,
            true,
            &address,
            Some("file:///x.pac"),
            &settings(false, None, None)
        ));
        // A fixed proxy or a PAC file that is still in use.
        assert!(!super::is_what_is_wanted(
            false,
            false,
            &address,
            None,
            &settings(true, Some("127.0.0.1:7890"), None)
        ));
        assert!(!super::is_what_is_wanted(
            false,
            true,
            &address,
            Some("file:///x.pac"),
            &settings(false, None, Some("file:///x.pac"))
        ));
        // The PAC file of another program is left alone when the fixed mode is
        // off: the program only turns its own proxy off.
        assert!(super::is_what_is_wanted(
            false,
            false,
            &address,
            None,
            &settings(false, None, Some("file:///other.pac"))
        ));
    }

    /// The port of the proxy is the port of the core.
    #[test]
    fn the_port_of_the_proxy_follows_the_port_of_the_core() {
        assert_eq!(super::core_port(7894.0, 7890), 7894);
        // The core has no mixed port: the port of the setting is used.
        assert_eq!(super::core_port(0.0, 7890), 7890);
        assert_eq!(super::core_port(-1.0, 7890), 7890);
        assert_eq!(super::core_port(70000.0, 7890), 7890);
    }

    /// The host of the setting is kept, the port is the one of the core.
    #[test]
    fn the_address_keeps_the_host_and_takes_the_port_of_the_core() {
        let setting = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        assert_eq!(setting.with_port(7894).as_string(), "127.0.0.1:7894");
    }

    /// The PAC file sends the traffic to the port of the core.
    #[test]
    fn the_pac_file_sends_the_traffic_to_the_port_of_the_core() {
        let address = super::address_for("127.0.0.1:7894", 7890.0).unwrap();
        assert_eq!(address.as_string(), "127.0.0.1:7890");
        let content = pac_content(&address, &["localhost".to_string()]);
        assert!(content.contains("PROXY 127.0.0.1:7890"), "{content}");
    }

    #[test]
    fn the_pac_file_lets_the_bypassed_addresses_out_directly() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        let content = pac_content(&address, &["localhost".to_string(), "*.local".to_string()]);
        assert!(content.contains("\"localhost\""));
        assert!(content.contains("\"*.local\""));
        assert!(content.contains("DIRECT"));
    }
}
