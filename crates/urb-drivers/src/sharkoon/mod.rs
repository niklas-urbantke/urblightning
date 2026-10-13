//! Sharkoon-Peripherie.
//!
//! Derzeit die Maus SKILLER SGM50W auf einem Compx-Funkbaustein. Aufgeteilt
//! wie bei den uebrigen Treibern:
//!
//! - [`protocol`] fasst nur Bytes an und ist ohne Hardware testbar
//! - [`lighting`] beschreibt den Beleuchtungsblock im Einstellungsspeicher
//! - [`link`] erledigt Frage und Antwort ueber das Steuerinterface
//! - [`driver`] erkennt das Geraet und setzt Effekte um
//!
//! Dass der Einstellungsspeicher so belegt ist wie bei den anderen Maeusen auf
//! diesem Baustein, ist an der Hardware geprueft: alle Pruefsummen stimmen,
//! und ein geschriebener Beleuchtungsblock wird sichtbar uebernommen. Zum
//! Nachsehen gibt es die Werkzeuge `sharkoon-inspect` (liest nur) und
//! `sharkoon-led` (setzt probehalber einen Modus).

pub mod driver;
pub mod lighting;
pub mod link;
pub mod protocol;

/// Herstellerkennung. Gehoert nicht Sharkoon selbst, sondern dem
/// Auftragshersteller, taucht aber nur bei Sharkoon-Geraeten auf.
pub const VENDOR_ID: u16 = 0x260D;

/// SGM50W ueber Kabel. So steht es im Aktualisierungswerkzeug des Herstellers,
/// an der Hardware noch nicht gesehen.
pub const PRODUCT_SGM50W_WIRED: u16 = 0x1124;

/// SGM50W ueber den Funkempfaenger. An der Hardware bestaetigt.
pub const PRODUCT_SGM50W_RECEIVER: u16 = 0x1125;

/// Das Interface mit dem Steuerkanal. Auf Interface 0 liegt nur die Maus.
pub const CONTROL_INTERFACE: i32 = 1;

pub use driver::{SharkoonMouseFactory, DRIVER_NAME};
