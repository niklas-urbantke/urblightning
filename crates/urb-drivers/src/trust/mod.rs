//! Trust-Peripherie: Tastatur GXT 871 ZORA und Maus GXT 923 YBAR.
//!
//! Beide Geraete werden erkannt, aber nicht angesteuert. Fuer keines von beiden
//! ist ein Beleuchtungsprotokoll veroeffentlicht, und bei Tastaturen dieser
//! Bauart ist belegt, dass Pakete aehnlicher Modelle Geraete unbrauchbar
//! gemacht haben. Geraten wird deshalb nichts.
//!
//! [`inspect`] liest die Konfigurationsbloecke aus, ohne etwas zu schreiben.
//! Das ist der erste Schritt, um das Protokoll zu entschluesseln, und
//! ungefaehrlich.

pub mod driver;
pub mod inspect;

pub use driver::{TrustKeyboardFactory, TrustMouseFactory, KEYBOARD_DRIVER_NAME, MOUSE_DRIVER_NAME};
