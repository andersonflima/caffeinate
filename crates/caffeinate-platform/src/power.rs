/// True while the laptop lid is closed. False when unknown or not a laptop.
pub fn is_lid_closed() -> bool {
    #[cfg(target_os = "macos")]
    return crate::macos::lid_closed();
    #[cfg(target_os = "linux")]
    return crate::linux::lid_closed();
    #[cfg(windows)]
    return crate::windows::lid_closed();
    #[allow(unreachable_code)]
    false
}

/// True on AC power, and when it cannot be determined (desktops).
pub fn is_on_ac_power() -> bool {
    #[cfg(target_os = "macos")]
    return crate::macos::on_ac_power();
    #[cfg(target_os = "linux")]
    return crate::linux::on_ac_power();
    #[cfg(windows)]
    return crate::windows::on_ac_power();
    #[allow(unreachable_code)]
    true
}
