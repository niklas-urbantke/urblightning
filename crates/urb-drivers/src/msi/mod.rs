//! MSI Mystic Light.
//!
//! Aufgeteilt in das reine Protokoll und den Treiber, der es ueber HID
//! verschickt. Die Trennung existiert, damit das Protokoll ohne Mainboard
//! testbar bleibt.

pub mod driver;
pub mod protocol;

pub use driver::{MysticLightDevice, MysticLightFactory, DRIVER_NAME};
