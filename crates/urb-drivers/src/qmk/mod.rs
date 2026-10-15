//! Tastaturen mit QMK-Firmware, angesprochen ueber das Protokoll von VIA.
//!
//! - [`protocol`] fasst nur Bytes an und ist ohne Hardware testbar
//! - [`link`] erledigt Frage und Antwort ueber den Rohkanal
//! - [`effects`] nummeriert die Effekte der Firmware
//! - [`driver`] erkennt die Tastatur und setzt Effekte um
//!
//! Derzeit die Sharkoon SKILLER SGK50 S3. Weitere VIA-Tastaturen brauchen
//! vor allem die Nummern ihrer Effekte, die von den eingebauten Animationen
//! abhaengen.

pub mod driver;
pub mod effects;
pub mod link;
pub mod protocol;

pub use driver::{ViaKeyboardFactory, DRIVER_NAME};

/// Usage Page und Usage des Rohkanals von QMK.
pub const RAW_USAGE_PAGE: u16 = 0xFF60;
pub const RAW_USAGE: u16 = 0x61;

/// Sharkoon SKILLER SGK50 S3 mit der Firmware von Sharkoon. Im QMK-Repository
/// steht `6332:3663`, ausgeliefert wird sie mit Sharkoons eigener Kennung.
pub const SHARKOON_VENDOR_ID: u16 = 0x3555;
pub const PRODUCT_SGK50_S3: u16 = 0x3663;
