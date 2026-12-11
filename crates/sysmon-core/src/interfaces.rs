//! Which Network Interfaces are physical, VPN or virtual.

use crate::sample::InterfaceKind;

const VPN_PREFIXES: &[&str] = &["tun", "tap", "wg", "ppp", "tailscale", "utun", "zt", "ipsec", "nordlynx", "proton"];

const VIRTUAL_PREFIXES: &[&str] = &[
    "lo", "docker", "veth", "br-", "virbr", "vnet", "vmnet", "vboxnet", "cni", "flannel", "cali", "podman",
    "lxc", "lxdbr", "kube", "awdl", "llw", "bridge", "gif", "stf", "anpi", "ap1", "dummy", "ifb", "sit",
    "Loopback", "vEthernet", "isatap", "Teredo",
];

/// Classifies an interface by its name and, where the OS says so (Linux:
/// `/sys/class/net/<name>/device` exists; Windows: the interface's
/// `HardwareInterface` flag), whether it is backed by hardware.
pub fn classify(name: &str, has_device: Option<bool>) -> InterfaceKind {
    let lower = name.to_lowercase();
    if VPN_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return InterfaceKind::Vpn;
    }
    match has_device {
        Some(true) => InterfaceKind::Physical,
        Some(false) => InterfaceKind::Virtual,
        None if VIRTUAL_PREFIXES.iter().any(|p| name.starts_with(p)) => InterfaceKind::Virtual,
        None => InterfaceKind::Physical,
    }
}

/// Whether an interface of this kind shows without "show all interfaces".
pub fn shown_by_default(kind: InterfaceKind) -> bool {
    kind != InterfaceKind::Virtual
}

#[cfg(test)]
mod tests {
    use super::*;
    use InterfaceKind::*;

    #[test]
    fn linux_uses_the_device_link() {
        assert_eq!(classify("enp3s0", Some(true)), Physical);
        assert_eq!(classify("wlan0", Some(true)), Physical);
        assert_eq!(classify("docker0", Some(false)), Virtual);
        assert_eq!(classify("lo", Some(false)), Virtual);
        assert_eq!(classify("wg0", Some(false)), Vpn);
        assert_eq!(classify("tailscale0", Some(false)), Vpn);
    }

    #[test]
    fn elsewhere_uses_names() {
        assert_eq!(classify("en0", None), Physical);
        assert_eq!(classify("utun3", None), Vpn);
        assert_eq!(classify("lo0", None), Virtual);
        assert_eq!(classify("awdl0", None), Virtual);
        assert_eq!(classify("vEthernet (WSL)", None), Virtual);
        assert_eq!(classify("Wi-Fi", None), Physical);
    }

    #[test]
    fn windows_uses_the_hardware_flag() {
        assert_eq!(classify("Ethernet", Some(true)), Physical);
        assert_eq!(classify("VMware Network Adapter VMnet8", Some(false)), Virtual);
        assert_eq!(classify("VirtualBox Host-Only Network", Some(false)), Virtual);
        assert_eq!(classify("Tailscale", Some(false)), Vpn);
    }

    #[test]
    fn only_virtual_ones_are_hidden() {
        assert!(shown_by_default(Physical));
        assert!(shown_by_default(Vpn));
        assert!(!shown_by_default(Virtual));
    }
}
