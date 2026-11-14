//! The network interfaces of this computer.
//!
//! The core goes out through one of the interfaces of the computer, so the
//! settings of the core let the user pick one. The interfaces are read from
//! the system; the list can be read again (the user plugged in a cable, a VPN
//! came up).

use gpui_kit::App;
use gpui_kit::Global;

/// Whether the interfaces of the computer can be read.
///
/// The interfaces are read from the system; on the platforms where that is
/// not done yet, the settings page falls back to a text field.
pub const SUPPORTED: bool = cfg!(unix);

/// One network interface of the computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkInterface {
    /// The name of the interface, as the system calls it (`en0`).
    pub name: String,
    /// Whether the interface has an IPv4 address.
    pub has_ipv4: bool,
    /// Whether the interface has an IPv6 address.
    pub has_ipv6: bool,
    /// Whether the interface is the loopback of the computer.
    ///
    /// The core cannot go out through the loopback: it answers every node
    /// with 503.
    pub is_loopback: bool,
}

/// The interfaces of the computer, as they were read the last time.
#[derive(Clone, Debug, Default)]
pub struct NetworkInterfaces {
    /// The interfaces, the ones with an address first.
    pub items: Vec<NetworkInterface>,
}

impl Global for NetworkInterfaces {}

impl NetworkInterfaces {
    /// Reads the interfaces of the computer again.
    pub fn refresh(cx: &mut App) {
        cx.global_mut::<Self>().items = list();
        cx.refresh_windows();
    }
}

/// Reads the interfaces of the computer.
pub fn init(cx: &mut App) {
    cx.set_global(NetworkInterfaces { items: list() });
}

/// The interfaces of the computer.
///
/// The system gives one entry per address of an interface; the entries of one
/// interface are put together, so the interface appears once. The interfaces
/// with an address come first, because those are the ones the core can go
/// out through.
#[cfg(unix)]
pub fn list() -> Vec<NetworkInterface> {
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut head) } != 0 {
        return Vec::new();
    }
    let mut interfaces: Vec<NetworkInterface> = Vec::new();
    let mut current = head;
    while !current.is_null() {
        // SAFETY: the list is the one `getifaddrs` filled; every entry points
        // to the next one, and the last one points to nothing.
        let entry = unsafe { &*current };
        if !entry.ifa_name.is_null() {
            // SAFETY: the name is a string that ends with a zero byte.
            let name = unsafe { std::ffi::CStr::from_ptr(entry.ifa_name) }
                .to_string_lossy()
                .to_string();
            // SAFETY: the address is a socket address, or nothing.
            let (has_ipv4, has_ipv6) = if entry.ifa_addr.is_null() {
                (false, false)
            } else {
                let family = unsafe { &*entry.ifa_addr }.sa_family as u16;
                (
                    family == libc::AF_INET as u16,
                    family == libc::AF_INET6 as u16,
                )
            };
            match interfaces
                .iter_mut()
                .find(|interface| interface.name == name)
            {
                Some(interface) => {
                    interface.has_ipv4 |= has_ipv4;
                    interface.has_ipv6 |= has_ipv6;
                }
                None => interfaces.push(NetworkInterface {
                    is_loopback: is_loopback_name(&name),
                    name,
                    has_ipv4,
                    has_ipv6,
                }),
            }
        }
        current = entry.ifa_next;
    }
    // SAFETY: the list is the one `getifaddrs` filled.
    unsafe { libc::freeifaddrs(head) };
    // The interfaces with an address come first; the rest is by name.
    interfaces.sort_by(|left, right| {
        right
            .has_ipv4
            .cmp(&left.has_ipv4)
            .then_with(|| left.name.cmp(&right.name))
    });
    interfaces
}

/// Whether the name is the name of the loopback of the computer.
///
/// The loopback is called `lo` on Linux and `lo0` on macOS and BSD.
fn is_loopback_name(name: &str) -> bool {
    match name.strip_prefix("lo") {
        Some(rest) => rest.is_empty() || rest.chars().all(|letter| letter.is_ascii_digit()),
        None => false,
    }
}

/// The interfaces of the computer.
///
/// The interfaces of Windows are not read yet: the settings page falls back to
/// a text field there.
#[cfg(not(unix))]
pub fn list() -> Vec<NetworkInterface> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::{is_loopback_name, list};

    #[test]
    fn the_computer_has_interfaces() {
        // Every computer that runs the program has at least one interface (the
        // loopback at least).
        let interfaces = list();
        assert!(!interfaces.is_empty());
    }

    #[test]
    fn every_interface_has_a_name() {
        for interface in list() {
            assert!(!interface.name.is_empty());
        }
    }

    #[test]
    fn every_interface_appears_once() {
        // The system gives one entry per address of an interface; the
        // interface itself must appear only once in the list.
        let interfaces = list();
        let mut names: Vec<String> = interfaces
            .iter()
            .map(|interface| interface.name.clone())
            .collect();
        names.sort();
        let count = names.len();
        names.dedup();
        assert_eq!(
            count,
            names.len(),
            "the same interface is in the list twice"
        );
    }

    #[test]
    fn the_interfaces_with_an_address_come_first() {
        let interfaces = list();
        let last_without = interfaces
            .iter()
            .rposition(|interface| !interface.has_ipv4)
            .map(|at| at + 1)
            .unwrap_or(0);
        for interface in interfaces.iter().skip(last_without) {
            assert!(
                interface.has_ipv4,
                "{} has no address and comes before one that has",
                interface.name
            );
        }
    }

    #[test]
    fn the_loopback_is_told_from_the_others() {
        assert!(is_loopback_name("lo"));
        assert!(is_loopback_name("lo0"));
        assert!(!is_loopback_name("en0"));
        assert!(!is_loopback_name("low"));
        assert!(!is_loopback_name("lotus"));
    }
}
