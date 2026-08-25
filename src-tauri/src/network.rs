use if_addrs::{get_if_addrs, IfAddr};

/// Substrings that identify virtual/tunnel adapters we never want to bind
/// to or advertise — Hyper-V switches, VPN clients, container bridges, etc.
/// Extend this list if a specific OEM/vendor NIC leaks through on your
/// target hardware.
const VIRTUAL_ADAPTER_HINTS: &[&str] = &[
    "vEthernet",
    "VirtualBox",
    "VMware",
    "Loopback",
    "Hyper-V",
    "Docker",
    "TAP",
    "Tailscale",
    "ZeroTier",
    "Bluetooth",
];

/// Returns the best-guess LAN/hotspot IPv4 address for this machine.
///
/// Strategy: enumerate all interfaces, drop loopback + link-local +
/// anything matching a known virtual-adapter name, and return the first
/// remaining IPv4. On a typical Windows laptop hosting a Mobile Hotspot,
/// this resolves to the hotspot's gateway address (commonly in the
/// 192.168.137.0/24 range).
pub fn get_local_ipv4() -> Option<String> {
    let interfaces = get_if_addrs().ok()?;

    interfaces
        .into_iter()
        .filter(|iface| {
            !iface.is_loopback()
                && !VIRTUAL_ADAPTER_HINTS
                    .iter()
                    .any(|hint| iface.name.to_lowercase().contains(&hint.to_lowercase()))
        })
        .find_map(|iface| match iface.addr {
            IfAddr::V4(v4) if !v4.ip.is_link_local() => Some(v4.ip.to_string()),
            _ => None,
        })
}
