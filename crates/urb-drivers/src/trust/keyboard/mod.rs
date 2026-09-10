//! Tastatur Trust GXT 871 ZORA.
//!
//! Getrennt in das reine Protokoll und den Treiber darauf. Das Protokoll
//! fasst nur Bytes an und ist ohne angeschlossene Tastatur testbar.

pub mod driver;
pub mod protocol;

pub use driver::{TrustKeyboardFactory, ZoraKeyboard, DRIVER_NAME};
