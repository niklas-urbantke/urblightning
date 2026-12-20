//! Das Beleuchtungsprotokoll der Trust GXT 871 ZORA.
//!
//! Die Angaben stammen nicht aus einer Vermutung, sondern aus der
//! Herstellersoftware selbst: sie ist eine Electron-Anwendung, deren
//! JavaScript die Pakete im Klartext zusammenbaut. Die Byte-Belegung liess
//! sich daraus vollstaendig ablesen und deckt sich mit dem HID-Deskriptor des
//! angeschlossenen Geraets, der genau einen Feature-Report der Kennung 0x07
//! mit 519 Nutzbytes ausweist.
//!
//! Der Baustein stammt vom Auftragshersteller G-SPY, die Firmware-Reihe heisst
//! dort "Strike". Einzelheiten stehen in `docs/protokolle/trust-zora.html`.
//!
//! # Sicherheit
//!
//! Dieselbe Report-Kennung fuehrt auch zum Ladeprogramm der Firmware. Die
//! betreffenden Kommandos sind in [`forbidden`] aufgefuehrt und werden von
//! diesem Modul unter keinen Umstaenden erzeugt. Ein falsches Firmware-Paket
//! macht die Tastatur unbrauchbar.

use urb_core::{EffectKind, Rgb};

/// Report-Kennung aller Beleuchtungspakete.
pub const REPORT_ID: u8 = 0x07;

/// Gesamtlaenge eines Pakets einschliesslich Report-Kennung.
pub const PACKET_LEN: usize = 520;

/// Erstes Nutzbyte. Davor liegen Kennung, Kommando und Argumente.
pub const PAYLOAD_OFFSET: usize = 8;

/// Anzahl Leuchtstellen im Tastenraster.
///
/// Mehr als das Geraet Tasten hat: die Firmware fuehrt ein festes Raster, in
/// dem nicht jede Stelle belegt ist. Ueberzaehlige Stellen bleiben wirkungslos.
pub const LED_SLOTS: usize = 126;

/// Kommandos, die dieses Modul verwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Konfigurationsblock schreiben.
    WriteConfig = 0x02,
    /// Ein Bild mit einer Farbe je Leuchtstelle.
    PerKeyFrame = 0x07,
    /// Aktuellen Konfigurationsblock anfordern.
    ReadConfig = 0x82,
    /// Einstellungen dauerhaft im Geraet ablegen.
    SaveProfile = 0xA6,
}

/// Kommandos, die niemals gesendet werden duerfen.
///
/// Sie fuehren in das Ladeprogramm der Firmware oder schreiben Firmware-Bloecke.
/// Die Liste steht hier, damit sie beim Lesen des Moduls nicht zu uebersehen
/// ist, und wird von [`assert_command_is_safe`] geprueft.
pub mod forbidden {
    /// Wechsel in das Ladeprogramm.
    pub const ENTER_BOOTLOADER: u8 = 0x30;
    /// Schreiben eines Firmware-Blocks.
    pub const WRITE_FIRMWARE_BLOCK: u8 = 0x32;
    /// Auslieferungszustand herstellen. Laeuft ueber das Ladeprogramm.
    pub const FACTORY_RESET: u8 = 0x01;

    pub const ALL: [u8; 3] = [ENTER_BOOTLOADER, WRITE_FIRMWARE_BLOCK, FACTORY_RESET];
}

/// Bricht ab, wenn ein Kommando in die Firmware schreiben wuerde.
///
/// Die Pruefung laeuft auch im Auslieferungsstand mit. Der Aufwand ist ein
/// Vergleich gegen drei Zahlen, der Schaden im Fehlerfall ist eine unbrauchbare
/// Tastatur.
pub fn assert_command_is_safe(command: u8) {
    assert!(
        !forbidden::ALL.contains(&command),
        "Kommando 0x{command:02x} schreibt Firmware und darf nicht gesendet werden"
    );
}

/// Die sieben Farben, die die Firmware-Effekte kennen.
///
/// Die Firmware speichert keine Farbwerte, sondern nur einen Platz in dieser
/// Liste. Wer einen Firmware-Effekt in einer anderen Farbe will, braucht den
/// Direktmodus, in dem jede Leuchtstelle einen freien Farbwert bekommt.
pub const PALETTE: [Rgb; 7] = [
    Rgb::new(0xFF, 0xFF, 0xFF),
    Rgb::new(0xFF, 0x00, 0x00),
    Rgb::new(0xFF, 0xA5, 0x00),
    Rgb::new(0x00, 0xFF, 0x00),
    Rgb::new(0x00, 0x7F, 0xFF),
    Rgb::new(0x00, 0x00, 0xFF),
    Rgb::new(0x8B, 0x00, 0xFF),
];

/// Platz, der die Firmware ihre Farben selbst waehlen laesst.
const PALETTE_MULTICOLOR: u8 = 7;

/// Sucht den Platz in der Palette, der einer Farbe am naechsten kommt.
///
/// Verglichen wird der quadratische Abstand im RGB-Raum. Fuer sieben weit
/// auseinanderliegende Farben reicht das aus, ein wahrnehmungsgerechter
/// Farbraum wuerde am Ergebnis nichts aendern.
pub fn nearest_palette_index(color: Rgb) -> u8 {
    let distance = |candidate: &Rgb| {
        let dr = candidate.r as i32 - color.r as i32;
        let dg = candidate.g as i32 - color.g as i32;
        let db = candidate.b as i32 - color.b as i32;
        dr * dr + dg * dg + db * db
    };

    PALETTE
        .iter()
        .enumerate()
        .min_by_key(|(_, candidate)| distance(candidate))
        .map(|(index, _)| index as u8)
        .unwrap_or(0)
}

/// Effekte, die die Firmware selbst rechnet.
///
/// Die Nummer ist die Position in der Liste der Herstellersoftware. Aufgenommen
/// sind nur die, auf die urblightning etwas abbildet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FirmwareEffect {
    NeonStream = 0,
    TwinklingStars = 2,
    RainbowRoulette = 3,
    ColorLoop = 7,
    Respiratory = 8,
    ConstantOn = 9,
    FlashAway = 12,
}

/// Bildet einen urblightning-Effekt auf einen Firmware-Effekt ab.
///
/// `Off` fehlt bewusst: Ausschalten geschieht ueber die Helligkeit, nicht ueber
/// einen eigenen Effekt. Die Firmware kennt keinen Aus-Zustand, wohl aber die
/// Helligkeitsstufe null.
pub fn firmware_effect(kind: EffectKind) -> Option<FirmwareEffect> {
    match kind {
        EffectKind::Off | EffectKind::Static => Some(FirmwareEffect::ConstantOn),
        EffectKind::Breathing => Some(FirmwareEffect::Respiratory),
        EffectKind::ColorCycle => Some(FirmwareEffect::ColorLoop),
        EffectKind::Rainbow => Some(FirmwareEffect::RainbowRoulette),
        EffectKind::Wave => Some(FirmwareEffect::NeonStream),
        EffectKind::Flash => Some(FirmwareEffect::FlashAway),
        EffectKind::Twinkle => Some(FirmwareEffect::TwinklingStars),
        // Kennt die Firmware nicht, rechnet urblightning im Direktmodus
        EffectKind::ColorBreathing | EffectKind::RainbowStill => None,
    }
}

/// Hoechste Helligkeitsstufe der Firmware. Null bedeutet aus.
const BRIGHTNESS_MAX: u8 = 4;
/// Geschwindigkeitsstufen der Firmware, beginnend bei eins.
const SPEED_MIN: u8 = 1;
const SPEED_MAX: u8 = 4;

/// Lage der Felder im Konfigurationsblock, gerechnet ab Pufferanfang.
mod config {
    pub const EFFECT: usize = 9;
    pub const BRIGHTNESS: usize = 10;
    pub const SPEED: usize = 11;
    /// Jeder Effekt hat einen eigenen Farbplatz. Der Index des Effekts wird
    /// aufaddiert.
    pub const COLOR_BASE: usize = 12;
    pub const WIN_LOCK: usize = 28;
    pub const DIRECTION: usize = 29;
}

/// Ein Paket, wie es an das Geraet geht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    bytes: [u8; PACKET_LEN],
}

impl Packet {
    /// Legt ein Paket mit Kommando und Argument an.
    pub fn new(command: Command, argument: u8) -> Self {
        assert_command_is_safe(command as u8);

        let mut bytes = [0_u8; PACKET_LEN];
        bytes[0] = REPORT_ID;
        bytes[1] = command as u8;
        bytes[2] = argument;
        Self { bytes }
    }

    pub fn as_bytes(&self) -> &[u8; PACKET_LEN] {
        &self.bytes
    }

    /// Setzt Kommando und Argument um, damit derselbe Block anders verschickt
    /// werden kann.
    pub fn retarget(&mut self, command: Command, argument: u8) {
        assert_command_is_safe(command as u8);
        self.bytes[0] = REPORT_ID;
        self.bytes[1] = command as u8;
        self.bytes[2] = argument;
    }

    /// Traegt einen Firmware-Effekt samt Farbe, Helligkeit und Tempo ein.
    pub fn set_firmware_effect(
        &mut self,
        effect: FirmwareEffect,
        color: Rgb,
        brightness: f32,
        speed: f32,
        multicolor: bool,
    ) {
        let index = effect as u8;
        self.bytes[config::EFFECT] = index;
        self.bytes[config::BRIGHTNESS] = encode_brightness(brightness);
        self.bytes[config::SPEED] = encode_speed(speed);

        let slot = if multicolor {
            PALETTE_MULTICOLOR
        } else {
            nearest_palette_index(color)
        };
        self.bytes[config::COLOR_BASE + index as usize] = slot;
    }

    /// Setzt die Helligkeit ohne den Effekt anzufassen.
    pub fn set_brightness(&mut self, brightness: f32) {
        self.bytes[config::BRIGHTNESS] = encode_brightness(brightness);
    }

    /// Setzt die Laufrichtung raeumlicher Firmware-Effekte.
    pub fn set_direction(&mut self, reversed: bool) {
        self.bytes[config::DIRECTION] = u8::from(reversed);
    }

    /// Ob die Windows-Taste gesperrt ist. Nur gelesen, nie veraendert: das ist
    /// eine Einstellung des Nutzers und geht die Beleuchtung nichts an.
    pub fn win_lock(&self) -> bool {
        self.bytes[config::WIN_LOCK] != 0
    }

    /// Traegt ein Bild mit einer Farbe je Leuchtstelle ein.
    ///
    /// Die Farbkanaele liegen nicht als Tripel hintereinander, sondern in drei
    /// getrennten Bloecken: erst alle Rotwerte, dann alle Gruenwerte, dann alle
    /// Blauwerte.
    pub fn set_frame(&mut self, colors: &[Rgb]) {
        let red = PAYLOAD_OFFSET;
        let green = red + LED_SLOTS;
        let blue = green + LED_SLOTS;

        for (slot, color) in colors.iter().take(LED_SLOTS).enumerate() {
            self.bytes[red + slot] = color.r;
            self.bytes[green + slot] = color.g;
            self.bytes[blue + slot] = color.b;
        }
    }
}

/// Rechnet den Helligkeitsregler auf die fuenf Stufen der Firmware um.
fn encode_brightness(brightness: f32) -> u8 {
    (brightness.clamp(0.0, 1.0) * BRIGHTNESS_MAX as f32).round() as u8
}

/// Rechnet den Geschwindigkeitsregler auf die vier Stufen der Firmware um.
fn encode_speed(speed: f32) -> u8 {
    let span = (SPEED_MAX - SPEED_MIN) as f32;
    SPEED_MIN + (speed.clamp(0.0, 1.0) * span).round() as u8
}

/// Die Bestaetigung, die das Geraet auf ein Kommando schickt.
///
/// Sie kommt ueber den Interrupt-Endpunkt und ist neun Byte lang. Mehr gibt das
/// Geraet niemals heraus: es beantwortet keinen einzigen Lesebefehl. Die
/// Bestaetigung ist damit die einzige Rueckmeldung ueberhaupt und wird zum
/// Erkennen verwendet, weil ein Geraet, das ein Kommando quittiert, mit
/// Sicherheit die erwartete Firmware traegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    pub command: u8,
    pub argument: u8,
}

/// Report-Kennung, unter der die Bestaetigung eintrifft.
pub const ACK_REPORT_ID: u8 = 0x04;
/// Laenge der Bestaetigung einschliesslich Kennung.
pub const ACK_LEN: usize = 9;

/// Liest eine Bestaetigung, falls die Meldung eine ist.
///
/// Auf demselben Geraeteknoten treffen auch gewoehnliche Tastenanschlaege ein.
/// Die werden hier verworfen, erkennbar an ihrer Report-Kennung.
pub fn parse_ack(report: &[u8]) -> Option<Ack> {
    if report.len() < 4 || report[0] != ACK_REPORT_ID || report[1] != REPORT_ID {
        return None;
    }

    Some(Ack {
        command: report[2],
        argument: report[3],
    })
}

/// Baut das Paket, das die aktuellen Einstellungen dauerhaft ablegt.
///
/// Die beiden Zahlen stammen unveraendert aus der Herstellersoftware. Was sie
/// bedeuten, geht aus ihr nicht hervor.
pub fn save_profile_packet(profile: u8) -> Packet {
    let mut packet = Packet::new(Command::SaveProfile, 0x01);
    packet.bytes[3] = 0x4B;
    packet.bytes[6] = profile.saturating_add(1);
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_has_the_length_from_the_descriptor() {
        // 519 Nutzbytes laut HID-Deskriptor, dazu die Report-Kennung
        assert_eq!(PACKET_LEN, 519 + 1);
        assert_eq!(Packet::new(Command::PerKeyFrame, 0).as_bytes().len(), PACKET_LEN);
    }

    #[test]
    fn the_three_colour_planes_fit_into_the_packet() {
        assert!(PAYLOAD_OFFSET + LED_SLOTS * 3 <= PACKET_LEN);
        // Genau die Grenze aus der Herstellersoftware: letztes Byte bei 385
        assert_eq!(PAYLOAD_OFFSET + LED_SLOTS * 3 - 1, 385);
    }

    #[test]
    fn header_carries_report_id_and_command() {
        let packet = Packet::new(Command::ReadConfig, 0x01);
        assert_eq!(packet.as_bytes()[0], REPORT_ID);
        assert_eq!(packet.as_bytes()[1], 0x82);
        assert_eq!(packet.as_bytes()[2], 0x01);
    }

    #[test]
    #[should_panic(expected = "schreibt Firmware")]
    fn entering_the_bootloader_is_blocked() {
        assert_command_is_safe(forbidden::ENTER_BOOTLOADER);
    }

    #[test]
    #[should_panic(expected = "schreibt Firmware")]
    fn writing_firmware_blocks_is_blocked() {
        assert_command_is_safe(forbidden::WRITE_FIRMWARE_BLOCK);
    }

    #[test]
    fn the_commands_actually_used_pass_the_check() {
        for command in [Command::WriteConfig, Command::PerKeyFrame, Command::ReadConfig, Command::SaveProfile] {
            assert_command_is_safe(command as u8);
        }
    }

    #[test]
    fn no_used_command_collides_with_a_forbidden_one() {
        let used = [
            Command::WriteConfig as u8,
            Command::PerKeyFrame as u8,
            Command::ReadConfig as u8,
            Command::SaveProfile as u8,
        ];
        assert!(!used.iter().any(|command| forbidden::ALL.contains(command)));
    }

    #[test]
    fn frame_is_written_as_three_separate_colour_planes() {
        let mut packet = Packet::new(Command::PerKeyFrame, 0);
        packet.set_frame(&[Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)]);
        let bytes = packet.as_bytes();

        assert_eq!(&bytes[8..10], &[1, 4]);
        assert_eq!(&bytes[8 + LED_SLOTS..10 + LED_SLOTS], &[2, 5]);
        assert_eq!(&bytes[8 + 2 * LED_SLOTS..10 + 2 * LED_SLOTS], &[3, 6]);
    }

    #[test]
    fn frame_ignores_colours_beyond_the_raster() {
        let mut packet = Packet::new(Command::PerKeyFrame, 0);
        packet.set_frame(&vec![Rgb::WHITE; LED_SLOTS * 2]);

        // Hinter dem Blaublock darf nichts stehen
        assert_eq!(packet.as_bytes()[386], 0);
    }

    #[test]
    fn brightness_covers_all_five_steps() {
        assert_eq!(encode_brightness(0.0), 0);
        assert_eq!(encode_brightness(1.0), 4);
        assert_eq!(encode_brightness(0.5), 2);
        assert_eq!(encode_brightness(9.0), 4);
        assert_eq!(encode_brightness(-1.0), 0);
    }

    #[test]
    fn speed_never_falls_below_the_lowest_step() {
        assert_eq!(encode_speed(0.0), SPEED_MIN);
        assert_eq!(encode_speed(1.0), SPEED_MAX);
        assert_eq!(encode_speed(-5.0), SPEED_MIN);
        assert_eq!(encode_speed(5.0), SPEED_MAX);
    }

    #[test]
    fn each_effect_has_its_own_colour_slot() {
        let mut packet = Packet::new(Command::WriteConfig, 0x01);
        packet.set_firmware_effect(FirmwareEffect::Respiratory, Rgb::new(255, 0, 0), 1.0, 1.0, false);

        assert_eq!(packet.as_bytes()[config::EFFECT], 8);
        assert_eq!(packet.as_bytes()[config::BRIGHTNESS], 4);
        assert_eq!(packet.as_bytes()[config::SPEED], 4);
        // Rot liegt auf Platz 1, der Farbplatz des Effekts liegt bei 12 + 8
        assert_eq!(packet.as_bytes()[config::COLOR_BASE + 8], 1);
    }

    #[test]
    fn colour_slots_never_reach_the_win_lock_byte() {
        // Der hoechste verwendete Effekt bestimmt den letzten belegten Farbplatz
        let highest = FirmwareEffect::FlashAway as usize;
        assert!(config::COLOR_BASE + highest < config::WIN_LOCK);
    }

    #[test]
    fn palette_matching_picks_the_obvious_neighbour() {
        assert_eq!(nearest_palette_index(Rgb::new(250, 10, 10)), 1);
        assert_eq!(nearest_palette_index(Rgb::new(10, 250, 10)), 3);
        assert_eq!(nearest_palette_index(Rgb::new(250, 250, 250)), 0);
    }

    #[test]
    fn multicolor_overrides_the_palette_slot() {
        let mut packet = Packet::new(Command::WriteConfig, 0x01);
        packet.set_firmware_effect(FirmwareEffect::RainbowRoulette, Rgb::new(255, 0, 0), 1.0, 0.5, true);

        let slot = config::COLOR_BASE + FirmwareEffect::RainbowRoulette as usize;
        assert_eq!(packet.as_bytes()[slot], PALETTE_MULTICOLOR);
    }

    #[test]
    fn acknowledgement_reports_command_and_argument() {
        // So sieht die Bestaetigung des Geraets tatsaechlich aus
        let report = [0x04, 0x07, 0x82, 0x01, 0x00, 0x00, 0x01, 0xF0, 0x00];
        assert_eq!(parse_ack(&report), Some(Ack { command: 0x82, argument: 0x01 }));
    }

    #[test]
    fn key_presses_are_not_mistaken_for_acknowledgements() {
        // Gewoehnliche Tastenanschlaege kommen ueber denselben Knoten herein
        assert_eq!(parse_ack(&[0x01, 0x00, 0x04, 0x05, 0x00]), None);
        assert_eq!(parse_ack(&[0x02, 0xE2, 0x00]), None);
        // Richtige Kennung, aber nicht unser Report
        assert_eq!(parse_ack(&[0x04, 0x09, 0x82, 0x01]), None);
    }

    #[test]
    fn truncated_reports_do_not_panic() {
        assert_eq!(parse_ack(&[]), None);
        assert_eq!(parse_ack(&[0x04]), None);
        assert_eq!(parse_ack(&[0x04, 0x07, 0x82]), None);
    }

    #[test]
    fn off_and_static_share_the_steady_firmware_effect() {
        assert_eq!(firmware_effect(EffectKind::Off), Some(FirmwareEffect::ConstantOn));
        assert_eq!(firmware_effect(EffectKind::Static), Some(FirmwareEffect::ConstantOn));
    }

    #[test]
    fn save_packet_matches_the_vendor_software() {
        let packet = save_profile_packet(0);
        assert_eq!(packet.as_bytes()[1], 0xA6);
        assert_eq!(packet.as_bytes()[2], 0x01);
        assert_eq!(packet.as_bytes()[3], 0x4B);
        assert_eq!(packet.as_bytes()[6], 1);
    }
}
