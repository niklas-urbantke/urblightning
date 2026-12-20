//! Hardwaretreiber fuer urblightning.
//!
//! Aufbau:
//!
//! - [`driver`] beschreibt, was ein Treiber koennen muss
//! - [`transport`] buendelt den Weg zur Hardware ueber HID, den SMBus fuehrt [`ene`] selbst
//! - [`registry`] sammelt alle Treiber ein und haelt die geoeffneten Geraete
//! - die uebrigen Module sind je ein Hersteller
//!
//! Jeder Treiber trennt das Protokoll vom Transport. Das Protokoll fasst nur
//! Bytes an und ist damit ohne die betreffende Hardware testbar, was bei
//! Geraeten ohne oeffentliche Spezifikation die einzige Absicherung gegen
//! stille Regressionen ist.

pub mod driver;
pub mod ene;
pub mod msi;
pub mod qmk;
pub mod razer;
pub mod registry;
pub mod sharkoon;
pub mod transport;
pub mod trust;

pub use driver::{DriverFactory, ProbeContext, RgbDevice};
pub use registry::DeviceRegistry;
