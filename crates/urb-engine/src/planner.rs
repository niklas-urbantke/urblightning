//! Entscheidet je Geraet, wer den Effekt rechnet.
//!
//! Der Direktmodus ist bei praktisch jeder Hardware eine Eigenschaft des
//! gesamten Geraets und nicht einer einzelnen Zone: sobald ein Geraet Frames
//! entgegennimmt, gilt das fuer alle seine Zonen. Deshalb faellt die
//! Entscheidung hier auch fuer das ganze Geraet und nicht je Zone.
//!
//! Die Regel lautet: so viel wie moeglich in der Firmware, weil das Geraet dann
//! auch ohne laufende Anwendung richtig leuchtet. Nur wenn mindestens eine Zone
//! einen Effekt bekommt, den die Firmware nicht kennt, wandert das ganze Geraet
//! in den Direktmodus.

use urb_core::{DeviceId, DeviceInfo, EffectKind, EffectSettings, Profile};

/// Wer die Farbwerte erzeugt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    /// Die Firmware. Laeuft weiter, wenn urblightning beendet wird.
    Firmware,
    /// Die Effektmaschine. Braucht eine laufende Anwendung.
    Software,
}

/// Was mit einem Geraet geschehen soll.
#[derive(Debug, Clone, PartialEq)]
pub struct DevicePlan {
    pub device: DeviceId,
    pub mode: RenderMode,
    /// Effekt je Zonenindex, in der Reihenfolge der Zonen des Geraets.
    pub zones: Vec<(usize, EffectSettings)>,
}

impl DevicePlan {
    /// Ob der Plan fortlaufend neue Bilder braucht.
    ///
    /// Ein statischer Effekt im Direktmodus wird nur einmal geschrieben. Das
    /// spart bei Geraeten, die ohnehin am USB-Bus haengen, spuerbar Last.
    pub fn needs_continuous_frames(&self) -> bool {
        self.mode == RenderMode::Software
            && self.zones.iter().any(|(_, effect)| effect.kind.is_animated())
    }
}

/// Baut fuer jedes bekannte Geraet einen Plan aus dem Profil.
///
/// Geraete ohne Eintrag im Profil tauchen nicht im Ergebnis auf und bleiben
/// unangetastet. Das ist Absicht: ein Profil, das nur die Tastatur regelt, soll
/// die Mainboardbeleuchtung nicht zurueckstellen.
pub fn plan(devices: &[DeviceInfo], profile: &Profile) -> Vec<DevicePlan> {
    devices.iter().filter_map(|device| plan_device(device, profile)).collect()
}

fn plan_device(device: &DeviceInfo, profile: &Profile) -> Option<DevicePlan> {
    // Erkannte, aber nicht ansteuerbare Geraete bekommen keinen Plan. Sie
    // wuerden sonst bei jedem Profilwechsel denselben Fehler melden.
    if !device.capabilities.controllable {
        return None;
    }

    let assigned: Vec<(usize, EffectSettings)> = device
        .zones
        .iter()
        .filter_map(|zone| {
            profile
                .effect_for(&device.id, zone.index)
                .map(|effect| (zone.index, own_effects_only(device, effect.clone())))
        })
        .collect();

    if assigned.is_empty() {
        return None;
    }

    let mode = choose_mode(device, &assigned);
    let zones = match mode {
        RenderMode::Software => assigned,
        // In der Firmware muss jeder Effekt auf etwas abgebildet werden, das sie kennt
        RenderMode::Firmware => assigned
            .into_iter()
            .map(|(index, effect)| (index, fit_to_firmware(device, effect)))
            .collect(),
    };

    Some(DevicePlan { device: device.id.clone(), mode, zones })
}

/// Laesst einen Verweis auf die eigene Effektliste nur fuer das Geraet stehen,
/// das ihn kennt.
///
/// Ein solcher Verweis kann bei einem anderen Geraet landen, etwa wenn alle
/// Geraete gemeinsam geschaltet werden. Dann gilt dort der allgemeine Effekt.
fn own_effects_only(device: &DeviceInfo, mut effect: EffectSettings) -> EffectSettings {
    if let Some(id) = effect.device_effect {
        if device.device_effect(id).is_none() {
            effect.device_effect = None;
        }
    }
    effect
}

/// Waehlt den Modus fuer ein Geraet.
fn choose_mode(device: &DeviceInfo, assigned: &[(usize, EffectSettings)]) -> RenderMode {
    if !device.capabilities.direct_mode {
        return RenderMode::Firmware;
    }

    let all_supported = assigned
        .iter()
        .all(|(_, effect)| device.supports_hardware(effect.kind));

    if all_supported {
        RenderMode::Firmware
    } else {
        RenderMode::Software
    }
}

/// Ersetzt einen Effekt, den die Firmware nicht kennt, durch den naechstbesten.
///
/// Greift nur bei Geraeten ohne Direktmodus. Dort gibt es keine Alternative,
/// und eine dunkle Zone waere das schlechtere Ergebnis als ein Effekt, der
/// nicht ganz dem entspricht, was in der Oberflaeche steht.
fn fit_to_firmware(device: &DeviceInfo, effect: EffectSettings) -> EffectSettings {
    if device.supports_hardware(effect.kind) {
        return effect;
    }

    // Reihenfolge nach Aehnlichkeit: erst ein bewegter Ersatz, dann Standlicht
    const FALLBACKS: [EffectKind; 3] = [EffectKind::Breathing, EffectKind::Static, EffectKind::Off];
    let replacement = FALLBACKS
        .into_iter()
        .find(|kind| device.supports_hardware(*kind))
        .unwrap_or(EffectKind::Static);

    tracing::debug!(
        "{}: Effekt {} wird durch {} ersetzt, die Firmware kennt ihn nicht",
        device.id,
        effect.kind.label(),
        replacement.label()
    );

    EffectSettings { kind: replacement, ..effect }.normalized()
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::{Capabilities, DeviceKind, Rgb, Zone};

    fn device(id: &str, hardware_effects: Vec<EffectKind>, direct_mode: bool) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId::from_raw(id),
            name: id.to_string(),
            vendor: "Test".into(),
            kind: DeviceKind::Other,
            driver: "test".into(),
            transport: "test".into(),
            zones: vec![Zone::single(0, "A"), Zone::linear(1, "B", 10, false)],
            capabilities: Capabilities {
                hardware_effects,
                direct_mode,
                ..Default::default()
            },
            note: None,
            settings: Vec::new(),
        }
    }

    fn effect(kind: EffectKind) -> EffectSettings {
        EffectSettings { kind, ..Default::default() }
    }

    #[test]
    fn foreign_device_effects_fall_back_to_the_general_effect() {
        let mut keyboard = device("tastatur", vec![EffectKind::Static, EffectKind::Breathing], false);
        keyboard.capabilities.device_effects =
            vec![urb_core::DeviceEffect::new(23, "Regentropfen", EffectKind::Breathing, true, true)];
        let mouse = device("maus", vec![EffectKind::Static, EffectKind::Breathing], false);

        let effect = EffectSettings { device_effect: Some(23), ..effect(EffectKind::Breathing) };
        let plans = plan(&[keyboard, mouse], &Profile::synced("Alles", effect));

        assert_eq!(plans[0].zones[0].1.device_effect, Some(23));
        assert_eq!(plans[1].zones[0].1.device_effect, None);
        assert_eq!(plans[1].zones[0].1.kind, EffectKind::Breathing);
    }

    #[test]
    fn devices_without_a_profile_entry_are_left_alone() {
        let devices = vec![device("a", vec![EffectKind::Static], true)];
        assert!(plan(&devices, &Profile::new("Leer")).is_empty());
    }

    #[test]
    fn fully_supported_effects_stay_in_the_firmware() {
        let devices = vec![device("a", vec![EffectKind::Static, EffectKind::Breathing], true)];
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("a"), 0, effect(EffectKind::Static));
        profile.set_effect(DeviceId::from_raw("a"), 1, effect(EffectKind::Breathing));

        let plans = plan(&devices, &profile);
        assert_eq!(plans[0].mode, RenderMode::Firmware);
        assert_eq!(plans[0].zones.len(), 2);
    }

    #[test]
    fn one_unsupported_zone_moves_the_whole_device_to_software() {
        let devices = vec![device("a", vec![EffectKind::Static], true)];
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("a"), 0, effect(EffectKind::Static));
        profile.set_effect(DeviceId::from_raw("a"), 1, effect(EffectKind::Twinkle));

        let plans = plan(&devices, &profile);
        assert_eq!(plans[0].mode, RenderMode::Software);
        // Im Direktmodus bleiben die Effekte unveraendert erhalten
        assert_eq!(plans[0].zones[1].1.kind, EffectKind::Twinkle);
    }

    #[test]
    fn without_direct_mode_unsupported_effects_are_replaced() {
        let devices = vec![device("a", vec![EffectKind::Static, EffectKind::Breathing], false)];
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("a"), 0, effect(EffectKind::Twinkle));

        let plans = plan(&devices, &profile);
        assert_eq!(plans[0].mode, RenderMode::Firmware);
        assert_eq!(plans[0].zones[0].1.kind, EffectKind::Breathing);
    }

    #[test]
    fn replacement_keeps_the_chosen_colour() {
        let devices = vec![device("a", vec![EffectKind::Static], false)];
        let mut profile = Profile::new("Test");
        profile.set_effect(
            DeviceId::from_raw("a"),
            0,
            EffectSettings { kind: EffectKind::Twinkle, colors: vec![Rgb::new(7, 8, 9)], ..Default::default() },
        );

        let plans = plan(&devices, &profile);
        assert_eq!(plans[0].zones[0].1.kind, EffectKind::Static);
        assert_eq!(plans[0].zones[0].1.color(0), Rgb::new(7, 8, 9));
    }

    #[test]
    fn a_global_effect_reaches_every_zone_of_every_device() {
        let devices = vec![
            device("a", vec![EffectKind::Static], true),
            device("b", vec![EffectKind::Static], true),
        ];
        let profile = Profile::synced("Alles", effect(EffectKind::Static));

        let plans = plan(&devices, &profile);
        assert_eq!(plans.len(), 2);
        assert!(plans.iter().all(|entry| entry.zones.len() == 2));
    }

    #[test]
    fn static_software_effects_do_not_need_a_running_loop() {
        let devices = vec![device("a", vec![], true)];
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("a"), 0, effect(EffectKind::Static));

        let plans = plan(&devices, &profile);
        assert_eq!(plans[0].mode, RenderMode::Software);
        assert!(!plans[0].needs_continuous_frames());
    }

    #[test]
    fn devices_without_a_known_protocol_are_never_written_to() {
        let mut info = device("stumm", vec![EffectKind::Static], false);
        info.capabilities.controllable = false;
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("stumm"), 0, effect(EffectKind::Static));

        assert!(plan(&[info], &profile).is_empty());
    }

    #[test]
    fn a_global_effect_also_spares_uncontrollable_devices() {
        let mut info = device("stumm", vec![EffectKind::Static], false);
        info.capabilities.controllable = false;

        assert!(plan(&[info], &Profile::synced("Alles", effect(EffectKind::Static))).is_empty());
    }

    #[test]
    fn animated_software_effects_need_a_running_loop() {
        let devices = vec![device("a", vec![], true)];
        let mut profile = Profile::new("Test");
        profile.set_effect(DeviceId::from_raw("a"), 0, effect(EffectKind::Rainbow));

        assert!(plan(&devices, &profile)[0].needs_continuous_frames());
    }
}
