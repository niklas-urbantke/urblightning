//! Die Effektmaschine.
//!
//! Aufbau von unten nach oben:
//!
//! - [`timing`] uebersetzt Zeit und Regler in eine Phase zwischen 0 und 1
//! - [`animations`] enthaelt die einzelnen Effekte
//! - [`renderer`] waehlt anhand der Effektart die passende Zeichenroutine
//! - [`planner`] entscheidet, ob ein Geraet seinen Effekt selbst rechnet
//! - [`engine`] setzt Profile auf den Geraeten um
//! - [`worker`] laesst das Ganze in einem eigenen Faden laufen
//!
//! Die unteren vier Ebenen sind frei von Hardware und Zeitmessung und lassen
//! sich vollstaendig testen.

pub mod animations;
pub mod engine;
pub mod planner;
pub mod renderer;
pub mod timing;
pub mod worker;

pub use engine::{DeviceFailure, LightingEngine};
pub use planner::{plan, DevicePlan, RenderMode};
pub use renderer::render;
pub use timing::RenderContext;
pub use worker::{EngineCommand, EngineHandle, EngineSnapshot};
