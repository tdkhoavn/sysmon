//! What only Windows tells: which Network Interfaces are backed by hardware.

use std::collections::HashMap;

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

/// Each interface's name (its alias, as `sysinfo` names it) and whether
/// Windows calls it a hardware interface; `None` if Windows does not say.
pub fn hardware_interfaces() -> Option<HashMap<String, bool>> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: GetIfTable2 allocates the table, which is read within its
    // NumEntries and freed once.
    unsafe {
        GetIfTable2(&mut table).ok().ok()?;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let map = rows
            .iter()
            .map(|row| {
                let len = row.Alias.iter().position(|c| *c == 0).unwrap_or(row.Alias.len());
                (String::from_utf16_lossy(&row.Alias[..len]), is_hardware(row.InterfaceAndOperStatusFlags._bitfield))
            })
            .collect();
        FreeMibTable(table as *const _);
        Some(map)
    }
}

/// `HardwareInterface` is the first bit of `InterfaceAndOperStatusFlags`.
fn is_hardware(flags: u8) -> bool {
    flags & 1 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_hardware_bit() {
        assert!(is_hardware(0b0000_0101));
        assert!(!is_hardware(0b0000_0100));
    }

    /// Every Windows has a loopback interface, never a hardware one.
    #[test]
    fn loopback_is_not_hardware() {
        let map = hardware_interfaces().expect("GetIfTable2");
        let loopback = map.iter().find(|(name, _)| name.starts_with("Loopback")).expect("a loopback interface");
        assert!(!loopback.1);
    }
}
