//! Die Effekte der RGB-Matrix auf der Sharkoon SKILLER SGK50 S3.
//!
//! In QMK ergibt sich die Nummer eines Effekts aus der Reihenfolge in
//! `quantum/rgb_matrix/animations/rgb_matrix_effects.inc`, gezaehlt werden nur
//! die eingebauten. Welche eingebaut sind, steht in `keyboard.json` der
//! Tastatur im QMK-Repository. Die Liste hier ist daraus abgeleitet und am
//! Geraet bestaetigt: VIA zeigt dieselben 45 Eintraege in derselben
//! Reihenfolge, und die Effekte 5, 12, 13 und 23 sahen aus wie erwartet.
//!
//! Sharkoons Firmware kennt eine Nummer mehr als die oeffentliche Fassung,
//! am Geraet ermittelt: eine zu grosse Nummer begrenzt QMK auf die hoechste
//! vorhandene, und das war 45. Eigene Effekte haengt QMK hinten an, die
//! Nummern davor verschieben sich also nicht. Nummer 45 ist nirgends
//! dokumentiert, auch VIA bietet sie nicht an. Am Geraet angesehen: es
//! leuchten nur WASD und die Pfeiltasten, eine Beleuchtung fuer Spiele.

use urb_core::{DeviceEffect, EffectKind};

/// Nummer, mit der VIA die Beleuchtung abschaltet.
pub const OFF: u8 = 0;

/// Hoechste Effektnummer dieser Firmware.
pub const HIGHEST: u8 = 45;

/// Die eingebauten Effekte: Nummer, Name, naechstliegender allgemeiner
/// Effekt, ob die gewaehlte Farbe wirkt, ob das Tempo wirkt.
const TABLE: [(u8, &str, EffectKind, bool, bool); 46] = [
    (0, "Aus", EffectKind::Off, false, false),
    (1, "Einfarbig", EffectKind::Static, true, false),
    (2, "Buchstaben und Sondertasten", EffectKind::Static, true, true),
    (3, "Verlauf oben–unten", EffectKind::Wave, true, true),
    (4, "Verlauf links–rechts", EffectKind::Wave, true, true),
    (5, "Atmen", EffectKind::Breathing, true, true),
    (6, "Band, Sättigung", EffectKind::Wave, true, true),
    (7, "Band, Helligkeit", EffectKind::Wave, true, true),
    (8, "Windrad, Sättigung", EffectKind::Wave, true, true),
    (9, "Windrad, Helligkeit", EffectKind::Wave, true, true),
    (10, "Spirale, Sättigung", EffectKind::Wave, true, true),
    (11, "Spirale, Helligkeit", EffectKind::Wave, true, true),
    (12, "Farbwechsel", EffectKind::ColorCycle, false, true),
    (13, "Regenbogen links–rechts", EffectKind::Rainbow, false, true),
    (14, "Regenbogen oben–unten", EffectKind::Rainbow, false, true),
    (15, "Regenbogen-Winkel", EffectKind::Rainbow, false, true),
    (16, "Regenbogen außen–innen", EffectKind::Rainbow, false, true),
    (17, "Regenbogen außen–innen, doppelt", EffectKind::Rainbow, false, true),
    (18, "Regenbogen-Windrad", EffectKind::Rainbow, false, true),
    (19, "Regenbogen-Spirale", EffectKind::Rainbow, false, true),
    (20, "Doppeltes Leuchtfeuer", EffectKind::Wave, true, true),
    (21, "Regenbogen-Leuchtfeuer", EffectKind::Rainbow, false, true),
    (22, "Regenbogen-Windräder", EffectKind::Rainbow, false, true),
    (23, "Regentropfen", EffectKind::Twinkle, true, true),
    (24, "Bunte Regentropfen", EffectKind::Twinkle, false, true),
    (25, "Farbton atmen", EffectKind::Breathing, true, true),
    (26, "Farbton-Pendel", EffectKind::Wave, true, true),
    (27, "Farbton-Welle", EffectKind::Wave, true, true),
    (28, "Pixel-Regen", EffectKind::Twinkle, false, true),
    (29, "Pixel-Fluss", EffectKind::Rainbow, false, true),
    (30, "Pixel-Fraktal", EffectKind::Twinkle, false, true),
    (31, "Tipp-Wärmebild", EffectKind::Twinkle, false, true),
    (32, "Digitaler Regen", EffectKind::Twinkle, false, true),
    (33, "Reaktiv, einfach", EffectKind::Twinkle, true, true),
    (34, "Reaktiv", EffectKind::Twinkle, true, true),
    (35, "Reaktiv, breit", EffectKind::Twinkle, true, true),
    (36, "Reaktiv, breit, mehrfach", EffectKind::Twinkle, true, true),
    (37, "Reaktiv, Kreuz", EffectKind::Twinkle, true, true),
    (38, "Reaktiv, Kreuz, mehrfach", EffectKind::Twinkle, true, true),
    (39, "Reaktiv, Nexus", EffectKind::Twinkle, true, true),
    (40, "Reaktiv, Nexus, mehrfach", EffectKind::Twinkle, true, true),
    (41, "Spritzer", EffectKind::Twinkle, false, true),
    (42, "Spritzer, mehrfach", EffectKind::Twinkle, false, true),
    (43, "Einfarbige Spritzer", EffectKind::Twinkle, true, true),
    (44, "Einfarbige Spritzer, mehrfach", EffectKind::Twinkle, true, true),
    (45, "WASD und Pfeiltasten", EffectKind::Static, true, false),
];

/// Die Effektliste, wie die Oberflaeche sie anbietet.
pub fn device_effects() -> Vec<DeviceEffect> {
    TABLE
        .iter()
        .map(|(id, label, kind, color, speed)| {
            let entry = DeviceEffect::new(u16::from(*id), *label, *kind, *color, *speed);
            if for_kind(*kind) == Some(*id) {
                entry.primary()
            } else {
                entry
            }
        })
        .collect()
}

/// Ob ein Effekt die gewaehlte Farbe verwendet.
pub fn uses_color(id: u8) -> bool {
    TABLE.iter().find(|entry| entry.0 == id).is_some_and(|entry| entry.3)
}

/// Der Effekt, auf den ein allgemeiner Effekt abgebildet wird.
pub fn for_kind(kind: EffectKind) -> Option<u8> {
    match kind {
        EffectKind::Off => Some(OFF),
        EffectKind::Static => Some(1),
        EffectKind::Breathing => Some(5),
        EffectKind::ColorCycle => Some(12),
        EffectKind::Rainbow => Some(13),
        EffectKind::Wave => Some(27),
        EffectKind::Twinkle => Some(23),
        EffectKind::ColorBreathing | EffectKind::Flash | EffectKind::RainbowStill => None,
    }
}

/// Die allgemeinen Effekte, die die Firmware darstellt.
pub const HARDWARE_KINDS: [EffectKind; 7] = [
    EffectKind::Off,
    EffectKind::Static,
    EffectKind::Breathing,
    EffectKind::ColorCycle,
    EffectKind::Rainbow,
    EffectKind::Wave,
    EffectKind::Twinkle,
];

/// Umkehrung: allgemeiner Effekt und, falls noetig, der eigene Eintrag.
///
/// Ist die Nummer genau die, auf die ein allgemeiner Effekt abgebildet wird,
/// zaehlt nur der allgemeine. Sonst steht der eigene Eintrag dabei, damit die
/// Oberflaeche ihn in der Liste zeigt.
pub fn describe(id: u8) -> (EffectKind, Option<u16>) {
    let entry = TABLE.iter().find(|entry| entry.0 == id);
    let kind = entry.map_or(EffectKind::Static, |entry| entry.2);
    if for_kind(kind) == Some(id) {
        (kind, None)
    } else {
        (kind, Some(u16::from(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete_and_in_order() {
        for (index, entry) in TABLE.iter().enumerate() {
            assert_eq!(entry.0 as usize, index);
        }
        assert_eq!(TABLE.last().unwrap().0, HIGHEST);
    }

    #[test]
    fn every_kind_of_the_table_is_a_hardware_kind() {
        for entry in TABLE {
            assert!(HARDWARE_KINDS.contains(&entry.2), "{} hat {:?}", entry.1, entry.2);
        }
    }

    #[test]
    fn each_general_effect_has_exactly_one_primary_entry() {
        let entries = device_effects();
        for kind in HARDWARE_KINDS {
            let primaries = entries.iter().filter(|entry| entry.primary && entry.kind == kind).count();
            assert_eq!(primaries, 1, "{kind:?}");
        }
    }

    #[test]
    fn general_effects_map_to_their_own_entry_and_back() {
        for kind in HARDWARE_KINDS {
            let id = for_kind(kind).unwrap();
            assert_eq!(describe(id), (kind, None));
        }
        assert_eq!(describe(24), (EffectKind::Twinkle, Some(24)));
    }
}
