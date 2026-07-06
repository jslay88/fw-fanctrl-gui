//! Fan RPM readings from the kernel hwmon interface.

mod sysfs;

pub use sysfs::SysfsHwmonReader;

/// Abstraction over fan RPM readings, mockable for tests.
#[cfg_attr(test, mockall::automock)]
pub trait HwmonReader: Send + Sync {
    /// Returns the current RPM of each fan, in fan index order.
    /// Returns an empty vector when no readable fan sensor exists.
    fn fan_rpms(&self) -> Vec<u32>;
}
