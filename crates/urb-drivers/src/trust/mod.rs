//! Trust-Peripherie.
//!
//! Die beiden Geraete stehen unterschiedlich da:
//!
//! - Die Tastatur GXT 871 ZORA wird vollstaendig angesteuert. Ihr Protokoll
//!   liess sich aus der Herstellersoftware ablesen, die eine Electron-Anwendung
//!   ist und die Pakete in unverschluesseltem JavaScript zusammensetzt.
//! - Die Maus GXT 923 YBAR wird nur erkannt. Fuer sie liegt kein Protokoll vor,
//!   und geratene Pakete koennen die Firmware zerstoeren.
//!
//! [`inspect`] liest Konfigurationsbloecke aus, ohne etwas zu schreiben. Das
//! ist der Weg, auf dem auch die Maus noch dazukommen kann.

pub mod inspect;
pub mod keyboard;
pub mod mouse;

pub use keyboard::TrustKeyboardFactory;
pub use mouse::TrustMouseFactory;
