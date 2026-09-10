//! Maus Trust GXT 923 YBAR.
//!
//! [`protocol`] enthaelt die gesicherte Byte-Belegung, [`driver`] erkennt das
//! Geraet. Verbunden sind beide noch nicht: der Profilblock ist nur im
//! Beleuchtungsteil entschluesselt, und die Maus laesst sich nicht auslesen.
//! Ein unvollstaendig erzeugter Block wuerde DPI-Stufen und Tastenbelegung
//! loeschen. Die Begruendung steht ausfuehrlich im Kopf von [`driver`].

pub mod driver;
pub mod protocol;

pub use driver::{TrustMouseFactory, DRIVER_NAME};
