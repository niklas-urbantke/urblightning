//! Das Registerprotokoll der ENE-Steuerbausteine auf RGB-Speicherriegeln.
//!
//! Quelle ist der Treiber `Controllers/ENESMBusController` von OpenRGB, der
//! diese Riegel seit Jahren ansteuert. Auf dem Zielrechner sitzen zwei
//! T-Force-Delta-Riegel mit der Kennung `AUDA0-E6K5-0101`, die OpenRGB dort
//! bereits bei jeder Anmeldung beschreibt.
//!
//! # Zugriff
//!
//! Der Baustein hat einen eigenen 16-Bit-Adressraum. Eine Adresse wird als
//! SMBus-Wort an Befehl `0x00` geschrieben, mit vertauschten Bytes. Danach
//! liest Befehl `0x81` ein Byte, Befehl `0x01` schreibt eines und Befehl
//! `0x03` schreibt einen Block von hoechstens drei Byte.
//!
//! # Sicherheit
//!
//! Der Wert `0xAA` im Uebernahmeregister legt den Zustand im Flash des Riegels
//! ab. Das ist nicht noetig und wird nie gesendet, siehe [`forbidden`].
//! Ebenso bleibt die Adresse eines Riegels unangetastet, ausser beim Verteilen
//! nach dem Einschalten, das genau dem Ablauf von OpenRGB folgt.

use urb_core::{EffectKind, Rgb};

/// SMBus-Befehl: Registeradresse setzen, als Wort mit vertauschten Bytes.
pub const COMMAND_ADDRESS: u8 = 0x00;
/// SMBus-Befehl: ein Byte an die gesetzte Adresse schreiben.
pub const COMMAND_WRITE_BYTE: u8 = 0x01;
/// SMBus-Befehl: einen Block an die gesetzte Adresse schreiben.
pub const COMMAND_WRITE_BLOCK: u8 = 0x03;
/// SMBus-Befehl: ein Byte von der gesetzten Adresse lesen.
pub const COMMAND_READ_BYTE: u8 = 0x81;

/// Laengster Block, den der Baustein am SMBus annimmt.
pub const MAX_BLOCK: usize = 3;

/// Kennung des Bausteins, 16 Byte, mit Null beendet.
pub const REG_DEVICE_NAME: u16 = 0x1000;
/// Tabelle mit der Bestueckung, 64 Byte.
pub const REG_CONFIG_TABLE: u16 = 0x1C00;
/// Lage der LED-Zahl in der Tabelle.
pub const CONFIG_LED_COUNT: u16 = 0x02;
/// Farben im Direktmodus, ab Version 2 des Bausteins.
pub const REG_COLORS_DIRECT: u16 = 0x8100;
/// Farben fuer die eingebauten Effekte, ab Version 2 des Bausteins.
pub const REG_COLORS_EFFECT: u16 = 0x8160;
/// Eins schaltet den Direktmodus ein, null die eingebauten Effekte.
pub const REG_DIRECT: u16 = 0x8020;
pub const REG_MODE: u16 = 0x8021;
pub const REG_SPEED: u16 = 0x8022;
pub const REG_DIRECTION: u16 = 0x8023;
/// Uebernahmeregister: nach Effektwechseln eins schreiben.
pub const REG_APPLY: u16 = 0x80A0;
/// Steckplatz, dessen Riegel die naechste Adresse bekommt.
pub const REG_SLOT_INDEX: u16 = 0x80F8;
/// Neue Busadresse des gewaehlten Riegels, um ein Bit nach links geschoben.
pub const REG_I2C_ADDRESS: u16 = 0x80F9;

/// Wert fuer das Uebernahmeregister.
pub const APPLY: u8 = 0x01;

/// Werte, die niemals gesendet werden duerfen.
pub mod forbidden {
    /// Im Uebernahmeregister: Zustand in den Flash des Riegels schreiben.
    pub const SAVE_TO_FLASH: u8 = 0xAA;
}

/// Bricht ab, wenn ein Schreibvorgang den Flash des Riegels anfasst.
pub fn assert_write_is_safe(register: u16, value: u8) {
    assert!(
        !(register == REG_APPLY && value == forbidden::SAVE_TO_FLASH),
        "ENE: Sichern in den Flash ist gesperrt"
    );
}

/// Alle Riegel melden sich nach dem Einschalten an dieser Adresse.
pub const POWER_ON_ADDRESS: u16 = 0x77;

/// Die Adressen, auf die Riegel verteilt werden, in der Reihenfolge von
/// OpenRGB. Weitere Adressen der Liste dort gehoeren zu anderen Bausteinen
/// und werden hier nicht abgefragt.
pub const RAM_ADDRESSES: [u16; 8] = [0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77];

/// Steckplaetze, die beim Verteilen abgefragt werden.
pub const SLOT_COUNT: u8 = 8;

/// Bausteine, deren Registerlage am Geraet bestaetigt ist.
///
/// Andere Fassungen haben die Farben an anderer Stelle. Sie werden erkannt,
/// aber nicht angesteuert, bis jemand sie an echter Hardware prueft.
pub const SUPPORTED_VERSIONS: [&str; 1] = ["AUDA0-E6K5-0101"];

/// Die Registeradresse so, wie sie als SMBus-Wort gesendet wird.
pub fn address_word(register: u16) -> u16 {
    register.swap_bytes()
}

/// Liest die Kennung aus den 16 Byte ab `REG_DEVICE_NAME`.
pub fn parse_version(raw: &[u8; 16]) -> String {
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

/// Die eingebauten Effekte des Bausteins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EneMode {
    Off = 0,
    Static = 1,
    Breathing = 2,
    Flashing = 3,
    SpectrumCycle = 4,
    Rainbow = 5,
    ChaseFade = 7,
    Chase = 9,
    RandomFlicker = 13,
}

impl EneMode {
    pub fn from_raw(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Off,
            1 => Self::Static,
            2 => Self::Breathing,
            3 => Self::Flashing,
            4 => Self::SpectrumCycle,
            5 => Self::Rainbow,
            7 => Self::ChaseFade,
            9 => Self::Chase,
            13 => Self::RandomFlicker,
            _ => return None,
        })
    }

    /// Der allgemeine Effekt, dem dieser am naechsten kommt.
    pub fn kind(self) -> EffectKind {
        match self {
            Self::Off => EffectKind::Off,
            Self::Static => EffectKind::Static,
            Self::Breathing => EffectKind::Breathing,
            Self::Flashing => EffectKind::Flash,
            Self::SpectrumCycle => EffectKind::ColorCycle,
            Self::Rainbow => EffectKind::Rainbow,
            Self::ChaseFade | Self::Chase => EffectKind::Wave,
            Self::RandomFlicker => EffectKind::Twinkle,
        }
    }

    /// Ob der Effekt die Farbregister verwendet.
    pub fn uses_colors(self) -> bool {
        matches!(self, Self::Static | Self::Breathing | Self::Flashing | Self::ChaseFade | Self::Chase)
    }
}

/// Der eingebaute Effekt fuer einen allgemeinen Effekt.
pub fn native_mode(kind: EffectKind) -> Option<EneMode> {
    match kind {
        EffectKind::Off => Some(EneMode::Off),
        EffectKind::Static => Some(EneMode::Static),
        EffectKind::Breathing => Some(EneMode::Breathing),
        EffectKind::Flash => Some(EneMode::Flashing),
        EffectKind::ColorCycle => Some(EneMode::SpectrumCycle),
        EffectKind::Rainbow => Some(EneMode::Rainbow),
        // Eine Welle in der gewaehlten Farbe kommt dem Lauflicht mit Auslaufen am naechsten
        EffectKind::Wave => Some(EneMode::ChaseFade),
        EffectKind::Twinkle => Some(EneMode::RandomFlicker),
        // Einen stehenden Regenbogen kennt die Firmware nicht, er wird gerechnet
        EffectKind::ColorBreathing | EffectKind::RainbowStill => None,
    }
}

/// Tempo von 0.0 (langsam) bis 1.0 (schnell) auf die fuenf Stufen des
/// Bausteins. Dort ist null die schnellste und vier die langsamste.
pub fn speed_value(speed: f32) -> u8 {
    let steps = (speed.clamp(0.0, 1.0) * 4.0).round() as u8;
    4 - steps
}

/// Umkehrung von [`speed_value`].
pub fn speed_from_value(value: u8) -> f32 {
    f32::from(4 - value.min(4)) / 4.0
}

/// Farben in der Reihenfolge des Bausteins: Rot, Blau, Gruen.
pub fn color_bytes(colors: &[Rgb]) -> Vec<u8> {
    colors.iter().flat_map(|color| [color.r, color.b, color.g]).collect()
}

/// Umkehrung von [`color_bytes`] fuer eine einzelne Farbe.
pub fn color_from_bytes(bytes: [u8; 3]) -> Rgb {
    Rgb::new(bytes[0], bytes[2], bytes[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_address_is_sent_byte_swapped() {
        assert_eq!(address_word(REG_DEVICE_NAME), 0x0010);
        assert_eq!(address_word(REG_APPLY), 0xA080);
    }

    #[test]
    fn colors_are_red_blue_green() {
        assert_eq!(color_bytes(&[Rgb::new(1, 2, 3)]), vec![1, 3, 2]);
        assert_eq!(color_from_bytes([1, 3, 2]), Rgb::new(1, 2, 3));
    }

    #[test]
    fn speed_runs_backwards_on_the_chip() {
        assert_eq!(speed_value(1.0), 0);
        assert_eq!(speed_value(0.0), 4);
        assert_eq!(speed_value(0.5), 2);
        assert_eq!(speed_from_value(speed_value(0.75)), 0.75);
    }

    #[test]
    fn version_string_ends_at_the_first_zero() {
        let mut raw = [0_u8; 16];
        raw[..15].copy_from_slice(b"AUDA0-E6K5-0101");
        assert_eq!(parse_version(&raw), "AUDA0-E6K5-0101");
    }

    #[test]
    fn every_native_mode_maps_back_to_its_kind() {
        for kind in [
            EffectKind::Off,
            EffectKind::Static,
            EffectKind::Breathing,
            EffectKind::Flash,
            EffectKind::ColorCycle,
            EffectKind::Rainbow,
            EffectKind::Wave,
            EffectKind::Twinkle,
        ] {
            let mode = native_mode(kind).unwrap();
            assert_eq!(EneMode::from_raw(mode as u8), Some(mode));
            assert_eq!(mode.kind(), kind);
        }
    }

    #[test]
    #[should_panic(expected = "gesperrt")]
    fn saving_to_flash_is_refused() {
        assert_write_is_safe(REG_APPLY, forbidden::SAVE_TO_FLASH);
    }
}
