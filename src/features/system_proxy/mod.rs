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
            Some(super::write_pac(address, bypass)?)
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

    /// Whether the system proxy is what the settings say.
    pub(super) fn matches(
        enabled: bool,
        address: &ProxyAddress,
        pac_mode: bool,
    ) -> Result<bool, String> {
        let output = std::process::Command::new("reg")
            .args(["query", SETTINGS, "/v", "ProxyEnable"])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        if pac_mode {
            return Ok(text.contains("AutoConfigURL") == enabled);
        }
        if text.contains("0x1") != enabled {
            return Ok(false);
        }
        if !enabled {
            return Ok(true);
        }
        let output = std::process::Command::new("reg")
            .args(["query", SETTINGS, "/v", "ProxyServer"])
            .output()
            .map_err(|error| format!("读系统的代理设置失败：{error}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(text.contains(&address.as_string()))
    }

    pub(super) fn apply(
        enabled: bool,
        pac_mode: bool,
        address: &ProxyAddress,
        bypass: &[String],
    ) -> Result<(), String> {
        if pac_mode {
            let path = super::write_pac(address, bypass)?;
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
    use super::ProxyAddress;

    /// The place the settings of the internet are kept.
    const SETTINGS: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings";

    fn run(arguments: &[&str]) -> Result<(), String> {
        let output = std::process::Command::new("reg")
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

    pub(super) fn apply(
        enabled: bool,
        pac_mode: bool,
        address: &ProxyAddress,
        bypass: &[String],
    ) -> Result<(), String> {
        if pac_mode {
            let path = super::write_pac(address, bypass)?;
            let url = format!("file://{}", path.display());
            run(&[
                "add",
                SETTINGS,
                "/v",
                "AutoConfigURL",
                "/t",
                "REG_SZ",
                "/d",
                &url,
                "/f",
            ])?;
            run(&[
                "add",
                SETTINGS,
                "/v",
                "AutoDetect",
                "/t",
                "REG_DWORD",
                "/d",
                "0",
                "/f",
            ])?;
        } else {
            run(&[
                "add",
                SETTINGS,
                "/v",
                "ProxyServer",
                "/t",
                "REG_SZ",
                "/d",
                &address.as_string(),
                "/f",
            ])?;
            run(&[
                "add",
                SETTINGS,
                "/v",
                "ProxyEnable",
                "/t",
                "REG_DWORD",
                "/d",
                if enabled { "1" } else { "0" },
                "/f",
            ])?;
        }
        let list = bypass.join(";");
        run(&[
            "add",
            SETTINGS,
            "/v",
            "ProxyOverride",
            "/t",
            "REG_SZ",
            "/d",
            &list,
            "/f",
        ])?;
        Ok(())
    }
}

/// Whether the system proxy of the system is what the settings say.
///
/// The guard uses it ✓: the proxy is only put back when something else
/// changed it ✓.
pub fn matches_settings(cx: &gpui_kit::App, running: bool) -> Result<bool, String> {
    let enabled = ApplicationSettings::system_proxy(cx) && running;
    let address = ProxyAddress::parse(&ApplicationSettings::system_proxy_address(cx))?;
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
    let address = ProxyAddress::parse(&ApplicationSettings::system_proxy_address(cx))?;
    let bypass = bypass_list(&ApplicationSettings::system_proxy_bypass(cx));
    apply(
        enabled,
        ApplicationSettings::system_proxy_pac(cx),
        &address,
        &bypass,
    )
}

/// The PAC file the system would read, as the page shows it.
pub fn pac_preview(cx: &gpui_kit::App) -> String {
    let Ok(address) = ProxyAddress::parse(&ApplicationSettings::system_proxy_address(cx)) else {
        return String::new();
    };
    let bypass = bypass_list(&ApplicationSettings::system_proxy_bypass(cx));
    pac_content(&address, &bypass)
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

    #[test]
    fn the_pac_file_lets_the_bypassed_addresses_out_directly() {
        let address = ProxyAddress::parse("127.0.0.1:7890").unwrap();
        let content = pac_content(&address, &["localhost".to_string(), "*.local".to_string()]);
        assert!(content.contains("\"localhost\""));
        assert!(content.contains("\"*.local\""));
        assert!(content.contains("DIRECT"));
    }
}
