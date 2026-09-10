//! Das Beleuchtungsprotokoll der Trust GXT 923 YBAR.
//!
//! Die Angaben stammen aus der Herstellersoftware. Anders als bei der Tastatur
//! ist sie nativ geschrieben, die Belegung wurde also aus dem Maschinencode und
//! den XML-Dateien der Oberflaeche gewonnen. Einzelheiten und Herkunft stehen in
//! `docs/protokolle/trust-ybar.html`.
//!
//! # Dieses Modul wird noch nicht verwendet
//!
//! Der Treiber daneben erkennt die Maus bislang nur. Der Grund ist nicht dieses
//! Modul, sondern der Profilblock: die Maus kennt keinen fluechtigen
//! Schreibweg, jede Aenderung geht als vollstaendiger Block in ihren
//! Dauerspeicher, und lesen laesst er sich nicht. Solange der Bauplan der
//! uebrigen rund 470 Byte fehlt, wuerde ein Schreibvorgang DPI-Stufen und
//! Tastenbelegung loeschen.
//!
//! Was hier steht, ist gesichert und getestet. Es fehlt ausschliesslich der
//! Inhalt des Profilblocks jenseits der Beleuchtung.

use urb_core::{EffectKind, Rgb};

/// Laenge des Kopfes, der als Feature-Report geschickt wird.
pub const HEADER_LEN: usize = 8;

/// Laenge eines Nutzdatenpakets ueber den Ausgangsendpunkt.
pub const CHUNK_LEN: usize = 64;

/// Laenge des Profilblocks.
pub const PROFILE_LEN: usize = 512;

/// Pause nach jedem einzelnen Paket, in Millisekunden.
///
/// Die Herstellersoftware wartet ausnahmslos so lange, in beiden Stufen. Der
/// Wert wird uebernommen, weil sich nicht feststellen laesst, ob die Firmware
/// darauf angewiesen ist.
pub const INTER_PACKET_DELAY_MS: u64 = 20;

/// Die Kommandos, die die Herstellersoftware verwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    Idle = 0x00,
    SelectProfile = 0x01,
    ProfileBlock = 0x02,
    MacroBlock = 0x04,
    Commit = 0x08,
    Unlock = 0x0E,
}

/// Die einzigen Kommandos, die gesendet werden duerfen.
///
/// Bewusst als Erlaubnisliste und nicht als Sperrliste. In dieser Software gibt
/// es zwar nachweislich keine Firmware-Kommandos, aber was ein unbekanntes
/// Kommando in der Firmware ausloest, laesst sich nicht feststellen. Ein Zugang
/// zum Ladeprogramm ist damit nie auszuschliessen.
pub const ALLOWED_COMMANDS: [u8; 6] = [0x00, 0x01, 0x02, 0x04, 0x08, 0x0E];

/// Die einzigen Laengen, die vorkommen.
pub const ALLOWED_LENGTHS: [u16; 3] = [0x0008, 0x0040, 0x0200];

/// Nutzdaten des Entsperrkommandos.
pub const UNLOCK_PAYLOAD: [u8; 5] = [0x5A, 0x86, 0x86, 0x86, 0xA5];

/// Argument des Vorlaufs, der dem eigentlichen Schreiben vorausgeht.
pub const PREFLIGHT_ARGUMENT: u8 = 0x66;

/// Bricht ab, wenn Kommando oder Laenge nicht in der Erlaubnisliste stehen.
pub fn assert_allowed(command: u8, payload_len: u16) {
    assert!(
        ALLOWED_COMMANDS.contains(&command),
        "Kommando 0x{command:02x} ist nicht freigegeben und darf nicht gesendet werden"
    );
    assert!(
        ALLOWED_LENGTHS.contains(&payload_len),
        "Laenge {payload_len} ist nicht freigegeben und darf nicht gesendet werden"
    );
}

/// Baut den Kopf, der als Feature-Report vorausgeschickt wird.
///
/// Die Bytes 2 bis 5 bleiben null. Bei verwandten Geraeten steht dort eine
/// Adresse, dieses Modell verwendet sie nicht.
pub fn header(command: Command, argument: u8, payload_len: u16) -> [u8; HEADER_LEN] {
    assert_allowed(command as u8, payload_len);

    let mut bytes = [0_u8; HEADER_LEN];
    bytes[0] = command as u8;
    bytes[1] = argument;
    bytes[6] = payload_len as u8;
    bytes[7] = (payload_len >> 8) as u8;
    bytes
}

/// Die Effekte, die die Firmware dieses Modells kennt.
///
/// Die Auswahlliste der Herstellersoftware hat sechzehn Plaetze, fuer dieses
/// Modell sind aber nur diese fuenf sichtbar geschaltet. Die uebrigen gehoeren
/// zu anderen Modellen derselben Reihe und duerfen nicht gesendet werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MouseEffect {
    Off = 0,
    Pulse = 1,
    Static = 2,
    Breathing = 3,
    StreamBreathing = 4,
}

impl MouseEffect {
    /// Hoechste zulaessige Nummer. Darueber liegen Effekte fremder Modelle.
    pub const MAX_ID: u8 = 4;

    pub const ALL: [MouseEffect; 5] = [
        MouseEffect::Off,
        MouseEffect::Pulse,
        MouseEffect::Static,
        MouseEffect::Breathing,
        MouseEffect::StreamBreathing,
    ];
}

/// Bildet einen urblightning-Effekt auf einen Firmware-Effekt ab.
///
/// `None` heisst: die Maus kann das nicht. Anders als bei den uebrigen Geraeten
/// gibt es keinen Ausweg ueber einen Direktmodus, weil jedes Bild ein
/// Schreibvorgang in den Dauerspeicher waere.
pub fn firmware_effect(kind: EffectKind) -> Option<MouseEffect> {
    match kind {
        EffectKind::Off => Some(MouseEffect::Off),
        EffectKind::Static => Some(MouseEffect::Static),
        EffectKind::Breathing => Some(MouseEffect::Breathing),
        EffectKind::Flash => Some(MouseEffect::Pulse),
        EffectKind::ColorCycle => Some(MouseEffect::StreamBreathing),
        EffectKind::Rainbow | EffectKind::Wave | EffectKind::Twinkle => None,
    }
}

/// Woher ein Effekt seine Farbe nimmt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColorSource {
    /// Die im Eintrag hinterlegte Farbe.
    Custom = 0,
    /// Die Farbe der aktuellen DPI-Stufe.
    DpiStage = 1,
    /// Ein fortlaufender Farbverlauf, den die Firmware selbst erzeugt.
    Stream = 2,
}

/// Hoechste Stufe fuer Helligkeit und Tempo.
pub const LEVEL_MAX: u8 = 4;

/// Laenge eines Eintrags der Effekttabelle.
pub const RECORD_LEN: usize = 6;

/// Ein Eintrag der Effekttabelle, sechs Byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingRecord {
    pub source: ColorSource,
    /// Helligkeitsstufe, 0 bis 4.
    pub brightness: u8,
    /// Tempostufe, 0 bis 4.
    pub speed: u8,
    pub color: Rgb,
}

impl LightingRecord {
    pub fn to_bytes(self) -> [u8; RECORD_LEN] {
        let color = limit_blue(self.color);
        [
            self.source as u8,
            self.brightness.min(LEVEL_MAX),
            self.speed.min(LEVEL_MAX),
            color.r,
            color.g,
            color.b,
        ]
    }
}

/// Rechnet den Regler auf die fuenf Stufen der Firmware um.
pub fn encode_level(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * LEVEL_MAX as f32).round() as u8
}

/// Die Leistungsbremse der Herstellersoftware.
///
/// Ist Rot oder Gruen kraeftig, wird Blau vor dem Senden gedaempft. Vermutlich
/// begrenzt das die Stromaufnahme der Leuchtdioden. Der Schritt wird
/// nachgebildet, damit dieselbe Farbe herauskommt wie mit der
/// Herstellersoftware.
pub fn limit_blue(color: Rgb) -> Rgb {
    const THRESHOLD: u8 = 100;
    if color.r > THRESHOLD || color.g > THRESHOLD {
        Rgb::new(color.r, color.g, ((color.b as u16 * 6) / 10) as u8)
    } else {
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_carries_command_and_little_endian_length() {
        let head = header(Command::ProfileBlock, 0x01, 0x0200);
        assert_eq!(head[0], 0x02);
        assert_eq!(head[1], 0x01);
        assert_eq!(&head[2..6], &[0, 0, 0, 0]);
        assert_eq!(head[6], 0x00);
        assert_eq!(head[7], 0x02);
    }

    #[test]
    fn short_payloads_encode_their_length_too() {
        let head = header(Command::Unlock, 0x00, 0x0008);
        assert_eq!(head[6], 0x08);
        assert_eq!(head[7], 0x00);
    }

    #[test]
    #[should_panic(expected = "nicht freigegeben")]
    fn unknown_commands_are_rejected() {
        assert_allowed(0x30, 0x0008);
    }

    #[test]
    #[should_panic(expected = "nicht freigegeben")]
    fn unknown_lengths_are_rejected() {
        assert_allowed(0x02, 0x0100);
    }

    #[test]
    fn every_command_in_the_enum_is_allowed() {
        for command in [
            Command::Idle,
            Command::SelectProfile,
            Command::ProfileBlock,
            Command::MacroBlock,
            Command::Commit,
            Command::Unlock,
        ] {
            assert!(ALLOWED_COMMANDS.contains(&(command as u8)));
        }
    }

    #[test]
    fn no_effect_exceeds_the_highest_allowed_number() {
        for effect in MouseEffect::ALL {
            assert!(effect as u8 <= MouseEffect::MAX_ID);
        }
    }

    #[test]
    fn spatial_effects_have_no_equivalent() {
        assert_eq!(firmware_effect(EffectKind::Rainbow), None);
        assert_eq!(firmware_effect(EffectKind::Wave), None);
        assert_eq!(firmware_effect(EffectKind::Twinkle), None);
        assert_eq!(firmware_effect(EffectKind::Static), Some(MouseEffect::Static));
    }





    #[test]
    fn levels_cover_all_five_steps() {
        assert_eq!(encode_level(0.0), 0);
        assert_eq!(encode_level(1.0), 4);
        assert_eq!(encode_level(0.5), 2);
        assert_eq!(encode_level(9.0), 4);
        assert_eq!(encode_level(-1.0), 0);
    }

    #[test]
    fn levels_are_capped_when_written() {
        let record = LightingRecord {
            source: ColorSource::Custom,
            brightness: 200,
            speed: 200,
            color: Rgb::BLACK,
        };
        assert_eq!(record.to_bytes()[1], LEVEL_MAX);
        assert_eq!(record.to_bytes()[2], LEVEL_MAX);
    }

    #[test]
    fn blue_is_damped_only_next_to_a_strong_channel() {
        // Kraeftiges Rot bremst Blau
        assert_eq!(limit_blue(Rgb::new(255, 0, 200)), Rgb::new(255, 0, 120));
        // Kraeftiges Gruen ebenso
        assert_eq!(limit_blue(Rgb::new(0, 255, 100)), Rgb::new(0, 255, 60));
        // Reines Blau bleibt unangetastet
        assert_eq!(limit_blue(Rgb::new(0, 0, 255)), Rgb::new(0, 0, 255));
        // Genau auf der Schwelle noch nicht
        assert_eq!(limit_blue(Rgb::new(100, 100, 200)), Rgb::new(100, 100, 200));
    }


}
