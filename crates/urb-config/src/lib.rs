//! Ablage von Profilen und Einstellungen im Konfigurationsverzeichnis.
//!
//! Einstiegspunkt ist [`ConfigStore`]. Die Schicht kennt keine Hardware und
//! keine Oberflaeche, sie uebersetzt nur zwischen den Typen aus `urb-core` und
//! JSON-Dateien auf der Platte.

pub mod autostart;
pub mod json_file;
pub mod paths;
pub mod settings;
pub mod store;

pub use autostart::{Autostart, HIDDEN_ARGUMENT};
pub use paths::ConfigPaths;
pub use settings::{AppSettings, OpenRgbBridgeSettings};
pub use store::ConfigStore;
