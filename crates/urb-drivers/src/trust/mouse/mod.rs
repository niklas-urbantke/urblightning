//! Maus Trust GXT 923 YBAR.
//!
//! Aufgeteilt in drei Teile:
//!
//! - [`protocol`] beschreibt den Weg zum Geraet: Kopf, Kommandos, Effekte
//! - [`profile`] beschreibt den 512-Byte-Block, den die Maus als Ganzes erwartet
//! - [`driver`] erkennt das Geraet
//!
//! Verbunden sind sie noch nicht. Der Grund ist nicht mehr fehlendes Wissen,
//! sondern eine Entscheidung, die dem Nutzer gehoert: die Maus gibt ihren
//! Zustand nicht heraus, also uebernimmt urblightning mit dem ersten
//! Schreibvorgang zwangslaeufig die Zustaendigkeit fuer DPI-Stufen und
//! Tastenbelegung. Naeheres im Kopf von [`profile`].

pub mod driver;
pub mod profile;
pub mod protocol;

pub use driver::{TrustMouseFactory, DRIVER_NAME};
