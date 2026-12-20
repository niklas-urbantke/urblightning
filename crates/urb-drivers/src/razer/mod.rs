//! Razer-Peripherie.
//!
//! Derzeit die Maus Mamba Elite am Kabel. Aufgeteilt wie bei den uebrigen
//! Treibern:
//!
//! - [`protocol`] baut die 90-Byte-Berichte und fasst nur Bytes an
//! - [`model`] beschreibt, welches Modell welche Zonen hat
//! - [`link`] erledigt Frage und Antwort ueber den Feature-Report
//! - [`driver`] erkennt das Geraet und setzt Effekte um
//!
//! **Herkunft der Protokollkenntnis:** zwei voneinander unabhaengige, offene
//! Quellen, die in jedem Punkt uebereinstimmen. Der Kerneltreiber OpenRazer
//! (`razermouse_driver.c`, `razerchromacommon.c`) und die Geraetetabelle von
//! OpenRGB (`RazerDevices.cpp`) nennen beide die Transaktionskennung `0x1F`,
//! die Matrix 1 mal 20 und dieselbe Reihenfolge der Leuchtstellen. Geraten
//! wurde nichts.

pub mod driver;
pub mod link;
pub mod model;
pub mod protocol;

/// Herstellerkennung Razer.
pub const VENDOR_ID: u16 = 0x1532;

/// Mamba Elite, die verkabelte Ausfuehrung.
pub const PRODUCT_MAMBA_ELITE: u16 = 0x006C;

/// Auf diesem Interface liegt der Steuerkanal. Die uebrigen Interfaces nehmen
/// die Berichte nicht an.
pub const CONTROL_INTERFACE: i32 = 0;

/// Usage Page und Usage des Steuerkanals. Razer legt ihn auf die Sammlung der
/// Maus selbst, nicht auf eine herstellereigene.
pub const CONTROL_USAGE_PAGE: u16 = 0x0001;
pub const CONTROL_USAGE: u16 = 0x0002;

pub use driver::{RazerMouseFactory, DRIVER_NAME};
