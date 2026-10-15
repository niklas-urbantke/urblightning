//! Gespeicherte Beleuchtungsprofile.
//!
//! Ein Profil haelt fest, welcher Effekt auf welcher Zone laufen soll. Es wird
//! bewusst ueber `DeviceId` und Zonenindex adressiert und nicht ueber
//! Geraetepfade, damit ein Profil auch dann noch passt, wenn ein Geraet an
//! einem anderen USB-Anschluss steckt.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::device::DeviceId;
use crate::effect::EffectSettings;

/// Zuordnung Zonenindex zu Effekt fuer ein einzelnes Geraet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceProfile {
    /// Effekte je Zone. Zonen ohne Eintrag bleiben unveraendert.
    pub zones: BTreeMap<usize, EffectSettings>,
    /// Vom Nutzer korrigierte LED-Anzahl fuer Zonen, die sich nicht selbst
    /// vermessen koennen. Betrifft in der Praxis nur die ARGB-Header.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub zone_led_counts: BTreeMap<usize, usize>,
    /// Geraet in diesem Profil ueberspringen, ohne es aus dem Profil zu loeschen.
    #[serde(default)]
    pub disabled: bool,
}

/// Ein benanntes Profil ueber alle Geraete hinweg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Dateiformat-Version. Erlaubt spaetere Migrationen ohne Datenverlust.
    #[serde(default = "Profile::current_version")]
    pub version: u32,
    pub devices: BTreeMap<DeviceId, DeviceProfile>,
    /// Wenn gesetzt, gilt dieser Effekt fuer alle Zonen aller Geraete und die
    /// Eintraege unter `devices` werden ignoriert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_effect: Option<EffectSettings>,
}

impl Profile {
    pub const CURRENT_VERSION: u32 = 1;

    fn current_version() -> u32 {
        Self::CURRENT_VERSION
    }

    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: Self::CURRENT_VERSION,
            devices: BTreeMap::new(),
            global_effect: None,
        }
    }

    /// Profil, das alle Geraete gemeinsam auf einen Effekt setzt.
    pub fn synced(name: impl Into<String>, effect: EffectSettings) -> Self {
        Self {
            global_effect: Some(effect),
            ..Self::new(name)
        }
    }

    /// Der Effekt, der fuer eine bestimmte Zone gilt.
    ///
    /// Der globale Effekt hat Vorrang, damit die Synchronisierungsansicht nicht
    /// jede Zone einzeln ueberschreiben muss.
    pub fn effect_for(&self, device: &DeviceId, zone: usize) -> Option<&EffectSettings> {
        if let Some(global) = &self.global_effect {
            return Some(global);
        }
        let device_profile = self.devices.get(device)?;
        if device_profile.disabled {
            return None;
        }
        device_profile.zones.get(&zone)
    }

    pub fn set_effect(&mut self, device: DeviceId, zone: usize, effect: EffectSettings) {
        self.devices
            .entry(device)
            .or_default()
            .zones
            .insert(zone, effect);
    }

    /// Begrenzt alle enthaltenen Effekte auf gueltige Werte.
    pub fn normalized(mut self) -> Self {
        self.global_effect = self.global_effect.map(EffectSettings::normalized);
        for device in self.devices.values_mut() {
            for effect in device.zones.values_mut() {
                *effect = std::mem::take(effect).normalized();
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::effect::EffectKind;

    fn device() -> DeviceId {
        DeviceId::new("test", 0x1234, 0x5678, 0)
    }

    #[test]
    fn global_effect_wins_over_zone_effect() {
        let mut profile = Profile::new("Test");
        profile.set_effect(device(), 0, EffectSettings::solid(Rgb::new(255, 0, 0)));
        profile.global_effect = Some(EffectSettings::solid(Rgb::new(0, 255, 0)));

        assert_eq!(
            profile.effect_for(&device(), 0).unwrap().color(0),
            Rgb::new(0, 255, 0)
        );
    }

    #[test]
    fn disabled_devices_report_no_effect() {
        let mut profile = Profile::new("Test");
        profile.set_effect(device(), 0, EffectSettings::solid(Rgb::WHITE));
        profile.devices.get_mut(&device()).unwrap().disabled = true;

        assert!(profile.effect_for(&device(), 0).is_none());
    }

    #[test]
    fn normalizing_reaches_nested_effects() {
        let mut profile = Profile::new("Test");
        profile.set_effect(
            device(),
            0,
            EffectSettings {
                kind: EffectKind::Wave,
                colors: vec![],
                speed: 9.0,
                brightness: 1.0,
                direction: Default::default(),
                device_effect: None,
            },
        );

        let profile = profile.normalized();
        let effect = profile.effect_for(&device(), 0).unwrap();
        assert_eq!(effect.speed, 1.0);
        assert_eq!(effect.colors.len(), 2);
    }
}
