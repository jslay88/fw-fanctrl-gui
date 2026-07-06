//! Battery charging state from the kernel `power_supply` interface.

mod sysfs;

pub use sysfs::SysfsPowerReader;

use serde::{Deserialize, Serialize};

/// Simplified battery power state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerState {
    Charging,
    Discharging,
    /// On AC without actively charging (battery full or in maintenance).
    AcIdle,
    Unknown,
}

/// Abstraction over battery state readings, mockable for tests.
#[cfg_attr(test, mockall::automock)]
pub trait PowerReader: Send + Sync {
    /// Returns the current battery power state.
    fn power_state(&self) -> PowerState;

    /// Returns the battery charge percentage (0-100), if available.
    fn capacity(&self) -> Option<u8>;
}
