//! OS backends for Caffeinate.
//!
//! | Concern      | macOS                       | Windows                           | Linux                                  |
//! |--------------|-----------------------------|-----------------------------------|----------------------------------------|
//! | Keep awake   | IOPM assertions (keepawake) | SetThreadExecutionState (keepawake)| logind / ScreenSaver inhibit (keepawake)|
//! | Lid closed   | IOKit `AppleClamshellState` | `GUID_LIDSWITCH_STATE_CHANGE`     | logind `LidClosed`                      |
//! | On AC power  | IOPS providing source       | `GetSystemPowerStatus`            | `/sys/class/power_supply`               |
//! | Processes    | sysinfo + libproc (TTY)     | sysinfo                           | sysinfo + `/proc/<pid>/stat` (TTY)      |

mod apps;
mod keep_awake;
mod power;
mod processes;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(windows)]
mod windows;

pub use apps::{installed_apps, resolve_executable, running_apps, AppCandidate};
pub use keep_awake::OsKeepAwake;
pub use power::{is_lid_closed, is_on_ac_power};
pub use processes::{process_tree, OsSensors};

#[cfg(target_os = "macos")]
pub use crate::macos::bundle_of;
#[cfg(windows)]
pub use crate::windows::execution_state;
