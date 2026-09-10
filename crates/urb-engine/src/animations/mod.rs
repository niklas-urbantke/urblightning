//! Die einzelnen Effekte.
//!
//! Getrennt nach der Frage, ob ein Effekt die Zone einheitlich einfaerbt oder
//! einzelne LEDs unterschiedlich behandelt. Die einheitlichen Effekte geben nur
//! eine Farbe zurueck, die raeumlichen schreiben in den Zonenpuffer.

pub mod spatial;
pub mod uniform;
