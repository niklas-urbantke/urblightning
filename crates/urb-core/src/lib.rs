//! Domaenenmodell von urblightning.
//!
//! Diese Kiste kennt keine Hardware und kein Dateisystem. Sie beschreibt nur,
//! was ein Geraet ist, was ein Effekt ist und wie ein Profil aussieht. Alle
//! anderen Kisten bauen darauf auf:
//!
//! - `urb-drivers` spricht die Hardware an und liefert `DeviceInfo`
//! - `urb-engine` rechnet aus `EffectSettings` fortlaufend `ZoneFrame`
//! - `urb-config` legt `Profile` auf der Platte ab
//! - `src-tauri` verbindet alles und reicht es an die Oberflaeche weiter

pub mod catalog;
pub mod color;
pub mod device;
pub mod effect;
pub mod error;
pub mod frame;
pub mod profile;
pub mod setting;

pub use catalog::{DeviceModel, ModelKey, ModelSelection, UsbId};
pub use color::{Hsv, Rgb};
pub use device::{Capabilities, DeviceEffect, DeviceId, DeviceInfo, DeviceKind, Zone, ZoneKind};
pub use effect::{Direction, EffectKind, EffectSettings};
pub use error::{Error, Result};
pub use frame::{DeviceFrame, ZoneFrame};
pub use profile::{DeviceProfile, Profile};
pub use setting::{DeviceSetting, SettingKind, SettingOption};
