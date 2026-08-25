use if_addrs::{get_if_addrs, IfAddr};

/// Returns the LAN IPv4 address of whichever network adapter Windows is
/// actively using as its default route — this is always the real,
/// currently-connected network (regular Wi-Fi, mobile hotspot as host,
/// or connected-to-someone-else's-hotspot), regardless of what the
/// adapter happens to be named. This avoids accidentally picking a
/// virtual adapter (VirtualBox, Hyper-V, VPN, etc.) that has no real
/// network behind it.
pub fn get_local_ipv4() -> Option<String> {
    if let Ok(default_iface) = default_net::get_default_interface() {
        if let Some(v4) = default_iface.ipv4.first() {
            return Some(v4.addr.to_string());
        }
    }

    // Fallback for the rare case no default route is found: same
    // name-based filtering as before, just as a safety net.
    let interfaces = get_if_addrs().ok()?;
    const VIRTUAL_ADAPTER_HINTS: &[&str] = &[
        "vEthernet", "VirtualBox", "VMware", "Loopback", "Hyper-V",
        "Docker", "TAP", "Tailscale", "ZeroTier", "Bluetooth",
    ];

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
