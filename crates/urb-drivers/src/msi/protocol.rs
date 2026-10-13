//! Das Mystic-Light-Protokoll der 185-Byte-Generation.
//!
//! Dieses Modul fasst nur Bytes an, nie die Hardware. Dadurch laesst sich die
//! komplette Paketerzeugung ohne angeschlossenes Mainboard testen, was bei
//! einem Protokoll ohne oeffentliche Spezifikation die einzige Moeglichkeit
//! ist, Regressionen ueberhaupt zu bemerken.
//!
//! Die Byte-Belegung stammt aus der Umsetzung im OpenRGB-Projekt, siehe
//! `docs/protokolle/msi-mystic-light.html` im Repo.
//!
//! Wichtig: Das letzte Byte des Konfigurationspakets weist die Firmware an, die
//! Einstellungen in ihren Flash-Speicher zu uebernehmen. Fuer dieses Board sind
//! Faelle dokumentiert, in denen genau das die Beleuchtung dauerhaft
//! lahmgelegt hat. Es bleibt deshalb ueberall auf null, ausser der Nutzer
//! verlangt das Sichern ausdruecklich.

use urb_core::{EffectKind, Rgb};

/// Report-Kennung des Konfigurationspakets. Les- und schreibbar.
pub const REPORT_CONFIG: u8 = 0x52;
/// Laenge des Konfigurationspakets einschliesslich Report-Kennung.
pub const CONFIG_LEN: usize = 185;

/// Report-Kennung des Direktmodus-Pakets. Nur schreibbar.
pub const REPORT_PER_LED: u8 = 0x53;
/// Laenge des Direktmodus-Pakets einschliesslich Report-Kennung.
pub const PER_LED_LEN: usize = 725;
/// Anzahl Farbtripel im Direktmodus-Paket.
pub const PER_LED_CAPACITY: usize = 240;
/// Erstes Farbbyte im Direktmodus-Paket, davor liegen Kennung und Kopf.
pub const PER_LED_DATA_OFFSET: usize = 5;

/// Position des Flash-Bytes im Konfigurationspaket.
const OFFSET_SAVE: usize = 184;

/// Effektnummern der Firmware.
///
/// Die Firmware kennt deutlich mehr Nummern, aufgenommen sind nur die, die
/// urblightning tatsaechlich verwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MsiMode {
    Disable = 0,
    Static = 1,
    Breathing = 2,
    Flashing = 3,
    ColorShift = 22,
    ColorWave = 23,
    RainbowWave = 26,
    /// Kein Effekt, sondern der Schalter fuer den Direktmodus.
    Direct = 0x25,
}

impl MsiMode {
    /// Ob die Firmware in diesem Modus die mitgeschickten Farbwerte verwendet.
    ///
    /// Regenbogenmodi erzeugen ihre Farben selbst und ignorieren die Farbbytes.
    /// Wird das Kennzeichen trotzdem gesetzt, bleibt die Zone einfarbig stehen.
    fn uses_custom_color(self) -> bool {
        !matches!(self, MsiMode::Disable | MsiMode::RainbowWave)
    }
}

/// Bildet einen urblightning-Effekt auf einen Firmware-Effekt ab.
///
/// `None` bedeutet, dass die Firmware nichts hinreichend Aehnliches kann. Der
/// Effekt wird dann von der Effektmaschine gerechnet und ueber den Direktmodus
/// geschrieben. Die Zuordnung ist bewusst zurueckhaltend: lieber ein Effekt in
/// Software, der genau so aussieht wie auf allen anderen Geraeten, als ein
/// Firmware-Effekt, der ungefaehr passt.
pub fn native_mode(kind: EffectKind) -> Option<MsiMode> {
    match kind {
        EffectKind::Off => Some(MsiMode::Disable),
        EffectKind::Static => Some(MsiMode::Static),
        EffectKind::Breathing => Some(MsiMode::Breathing),
        EffectKind::Flash => Some(MsiMode::Flashing),
        EffectKind::ColorCycle => Some(MsiMode::ColorShift),
        EffectKind::Wave => Some(MsiMode::ColorWave),
        EffectKind::Rainbow => Some(MsiMode::RainbowWave),
        EffectKind::ColorBreathing | EffectKind::Twinkle => None,
    }
}

/// Kennzeichenbits im Byte fuer Geschwindigkeit und Helligkeit.
mod speed_brightness {
    pub const SPEED_MASK: u8 = 0x03;
    pub const BRIGHTNESS_SHIFT: u8 = 2;
    pub const BRIGHTNESS_MASK: u8 = 0x1F;
    /// Onboard-Beleuchtung folgt der Einstellung des JRGB-Headers.
    pub const SYNC_JRGB: u8 = 0x80;
}

/// Kennzeichenbits im Farbkennzeichen-Byte.
mod color_flags {
    pub const SYNC_ONBOARD: u8 = 0x01;
    pub const SYNC_JRAINBOW1: u8 = 0x02;
    pub const SYNC_JRAINBOW2: u8 = 0x04;
    pub const SYNC_JCORSAIR: u8 = 0x08;
    pub const SYNC_JPIPE1: u8 = 0x10;
    pub const SYNC_JPIPE2: u8 = 0x20;
    pub const USE_CUSTOM_COLOR: u8 = 0x80;

    /// Direktmodus, bei dem alle Zonen ueber ein gemeinsames Paket versorgt werden.
    pub const PER_LED_FULL_SYNC: u8 = USE_CUSTOM_COLOR
        | SYNC_ONBOARD
        | SYNC_JRAINBOW1
        | SYNC_JRAINBOW2
        | SYNC_JCORSAIR
        | SYNC_JPIPE1
        | SYNC_JPIPE2;
}

/// Hoechster Helligkeitsschritt, den die Firmware annimmt. Entspricht 100 Prozent.
const BRIGHTNESS_STEPS: u8 = 10;
/// Hoechster Geschwindigkeitsschritt. Die Firmware kennt nur langsam, mittel, schnell.
const SPEED_STEPS: u8 = 2;

/// Packt Geschwindigkeit und Helligkeit in ihr gemeinsames Byte.
fn encode_speed_brightness(speed: f32, brightness: f32) -> u8 {
    let speed_step = (speed.clamp(0.0, 1.0) * SPEED_STEPS as f32).round() as u8;
    let brightness_step = (brightness.clamp(0.0, 1.0) * BRIGHTNESS_STEPS as f32).round() as u8;

    ((brightness_step & speed_brightness::BRIGHTNESS_MASK) << speed_brightness::BRIGHTNESS_SHIFT)
        | (speed_step & speed_brightness::SPEED_MASK)
}

/// Lage einer Zone im Konfigurationspaket.
#[derive(Debug, Clone, Copy)]
struct ZoneLayout {
    /// Erstes Byte des Zonenblocks.
    offset: usize,
    /// Byte fuer die LED-Anzahl, nur bei den adressierbaren Headern vorhanden.
    led_count_offset: Option<usize>,
    /// Weitere Blocks, die denselben Inhalt bekommen muessen.
    ///
    /// Die Onboard-Beleuchtung besteht aus mehreren Leuchtpunkten, die die
    /// Firmware einzeln fuehrt. Ein Effekt auf der Zone muss in alle
    /// hineingeschrieben werden, sonst leuchtet nur der erste.
    slaves: &'static [usize],
}

/// Die Zonen, die das Board MS-7C56 tatsaechlich besitzt.
///
/// Das Paketformat sieht deutlich mehr Zonen vor, etwa einen zweiten
/// 12-Volt-Header und Corsair-Luefteranschluesse. Dieses Board hat sie nicht,
/// deshalb werden sie gar nicht erst angeboten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsiZone {
    /// 12-Volt-Header, nicht adressierbar, eine Farbe fuer den ganzen Streifen.
    JRgb1,
    /// 5-Volt-Header fuer adressierbare Streifen, bis zu 200 LEDs.
    JRainbow1,
    /// 5-Volt-Header fuer adressierbare Streifen, bis zu 240 LEDs.
    JRainbow2,
    /// Beleuchtung auf der Platine selbst, sechs Leuchtpunkte.
    Onboard,
}

/// Onboard-Leuchtpunkte im Direktmodus.
pub const ONBOARD_LED_COUNT: usize = 6;
/// Groesste Streifenlaenge, bis zu der alle Zonen ueber ein gemeinsames
/// Direktmodus-Paket laufen koennen.
pub const SYNC_MODE_STRIP_LIMIT: usize = 40;

impl MsiZone {
    /// Alle Zonen in der Reihenfolge, in der die Oberflaeche sie anzeigt.
    pub const ALL: [MsiZone; 4] = [
        MsiZone::Onboard,
        MsiZone::JRgb1,
        MsiZone::JRainbow1,
        MsiZone::JRainbow2,
    ];

    fn layout(self) -> ZoneLayout {
        match self {
            MsiZone::JRgb1 => ZoneLayout {
                offset: 1,
                led_count_offset: None,
                slaves: &[],
            },
            MsiZone::JRainbow1 => ZoneLayout {
                offset: 31,
                led_count_offset: Some(41),
                slaves: &[],
            },
            MsiZone::JRainbow2 => ZoneLayout {
                offset: 42,
                led_count_offset: Some(52),
                slaves: &[],
            },
            MsiZone::Onboard => ZoneLayout {
                offset: 74,
                led_count_offset: None,
                slaves: &[84, 94, 104, 114, 124, 134],
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MsiZone::JRgb1 => "JRGB1",
            MsiZone::JRainbow1 => "JRAINBOW1",
            MsiZone::JRainbow2 => "JRAINBOW2",
            MsiZone::Onboard => "Onboard",
        }
    }

    /// Ob die Zone einzeln ansteuerbare LEDs hat.
    pub fn is_addressable(self) -> bool {
        matches!(self, MsiZone::JRainbow1 | MsiZone::JRainbow2)
    }

    /// Groesste Streifenlaenge, die die Firmware fuer diese Zone annimmt.
    pub fn max_led_count(self) -> usize {
        match self {
            MsiZone::JRgb1 => 1,
            MsiZone::JRainbow1 => 200,
            MsiZone::JRainbow2 => 240,
            MsiZone::Onboard => ONBOARD_LED_COUNT,
        }
    }
}

/// Das Konfigurationspaket, Report 0x52.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPacket {
    bytes: [u8; CONFIG_LEN],
}

impl ConfigPacket {
    /// Ein Paket im Auslieferungszustand: alle Zonen statisch und dunkel.
    ///
    /// Wird nur als Ausgangspunkt fuer den Direktmodus gebraucht. Im normalen
    /// Betrieb wird immer der tatsaechliche Zustand vom Board gelesen, weil das
    /// Paket auch Zonen enthaelt, die urblightning gar nicht anfasst.
    pub fn blank() -> Self {
        let mut bytes = [0_u8; CONFIG_LEN];
        bytes[0] = REPORT_CONFIG;
        for zone in MsiZone::ALL {
            let layout = zone.layout();
            bytes[layout.offset] = MsiMode::Static as u8;
            for &slave in layout.slaves {
                bytes[slave] = MsiMode::Static as u8;
            }
        }
        Self { bytes }
    }

    /// Uebernimmt ein vom Board gelesenes Paket.
    pub fn from_bytes(bytes: [u8; CONFIG_LEN]) -> Self {
        let mut packet = Self { bytes };
        // Die Report-Kennung fehlt je nach Treiber im gelesenen Puffer
        packet.bytes[0] = REPORT_CONFIG;
        packet
    }

    pub fn as_bytes(&self) -> &[u8; CONFIG_LEN] {
        &self.bytes
    }

    /// Setzt das Flash-Byte. Siehe die Warnung im Modulkopf.
    pub fn set_save(&mut self, save: bool) {
        self.bytes[OFFSET_SAVE] = u8::from(save);
    }

    /// Schreibt einen Effekt in eine Zone, einschliesslich aller Nebenwirkungen.
    ///
    /// Die Firmware erwartet, dass beim Wechsel auf einen der aufwendigeren
    /// Effekte zusaetzlich Kopplungsbits in der Onboard-Zone gesetzt werden.
    /// Ohne sie bleibt ein Teil der Beleuchtung auf dem vorherigen Effekt
    /// stehen, was wie ein sporadischer Fehler aussieht.
    pub fn set_zone_effect(
        &mut self,
        zone: MsiZone,
        mode: MsiMode,
        primary: Rgb,
        secondary: Rgb,
        speed: f32,
        brightness: f32,
    ) {
        let layout = zone.layout();
        let speed_brightness = encode_speed_brightness(speed, brightness);
        let mut flags = color_flags::SYNC_ONBOARD;
        if mode.uses_custom_color() {
            flags |= color_flags::USE_CUSTOM_COLOR;
        }

        self.write_zone_block(layout.offset, mode, primary, secondary, speed_brightness, flags);
        for &slave in layout.slaves {
            self.write_zone_block(slave, mode, primary, secondary, speed_brightness, flags);
        }

        self.update_onboard_coupling(mode);
    }

    /// Legt die Streifenlaenge einer adressierbaren Zone fest.
    ///
    /// Die Firmware kann die tatsaechliche Laenge nicht messen. Steht hier ein
    /// zu kleiner Wert, bleibt der Rest des Streifens dunkel, bei einem zu
    /// grossen laeuft der Effekt ins Leere und wirkt zu langsam.
    pub fn set_zone_led_count(&mut self, zone: MsiZone, led_count: usize) {
        if let Some(offset) = zone.layout().led_count_offset {
            self.bytes[offset] = led_count.min(zone.max_led_count()) as u8;
        }
    }

    /// Die im Board hinterlegte Streifenlaenge einer adressierbaren Zone.
    ///
    /// `None` bei Zonen ohne Laengenbyte. Der Wert ueberlebt einen Neustart und
    /// ist beim Erkennen die einzige Spur, wie lang der Streifen wirklich ist.
    pub fn zone_led_count(&self, zone: MsiZone) -> Option<usize> {
        zone.layout()
            .led_count_offset
            .map(|offset| self.bytes[offset] as usize)
    }

    fn write_zone_block(
        &mut self,
        offset: usize,
        mode: MsiMode,
        primary: Rgb,
        secondary: Rgb,
        speed_brightness: u8,
        flags: u8,
    ) {
        self.bytes[offset] = mode as u8;
        self.bytes[offset + 1] = primary.r;
        self.bytes[offset + 2] = primary.g;
        self.bytes[offset + 3] = primary.b;
        self.bytes[offset + 4] = speed_brightness;
        self.bytes[offset + 5] = secondary.r;
        self.bytes[offset + 6] = secondary.g;
        self.bytes[offset + 7] = secondary.b;
        self.bytes[offset + 8] = flags;
        // Fuellbyte. Auf diesem Board immer null, nur die Corsair-Zone braucht
        // einen anderen Wert, und die gibt es hier nicht.
        self.bytes[offset + 9] = 0;
    }

    /// Setzt oder loescht die Kopplungsbits in der Onboard-Zone.
    ///
    /// Die Grenze liegt bei Effektnummer 5. Alles darueber sind Effekte, die
    /// die Firmware ueber mehrere Zonen hinweg synchron rechnet und die dafuer
    /// die zusaetzlichen Bits brauchen.
    fn update_onboard_coupling(&mut self, mode: MsiMode) {
        const COUPLED_MODE_THRESHOLD: u8 = 5;
        let onboard = MsiZone::Onboard.layout().offset;
        let needs_coupling = (mode as u8) > COUPLED_MODE_THRESHOLD;
        let pipe_bits = color_flags::SYNC_JPIPE1 | color_flags::SYNC_JPIPE2;

        if needs_coupling {
            self.bytes[onboard + 4] |= speed_brightness::SYNC_JRGB;
            self.bytes[onboard + 8] |= pipe_bits;
        } else {
            self.bytes[onboard + 4] &= !speed_brightness::SYNC_JRGB;
            self.bytes[onboard + 8] &= !pipe_bits;
        }
    }

    /// Baut das Paket, das den Direktmodus scharf schaltet.
    ///
    /// Die Zahlenwerte sind die Werte, die die Herstellersoftware an dieser
    /// Stelle schickt. Sie sind nicht einzeln erklaerbar, ihre Wirkung ist nur
    /// als Ganzes beobachtet.
    pub fn direct_mode_arming(strip_lengths: [usize; 2]) -> Self {
        let mut packet = Self::blank();
        let synced = strip_lengths.iter().all(|&len| len <= SYNC_MODE_STRIP_LIMIT);

        packet.write_zone_block(
            MsiZone::JRgb1.layout().offset,
            MsiMode::Static,
            Rgb::BLACK,
            Rgb::BLACK,
            0x08,
            color_flags::USE_CUSTOM_COLOR,
        );

        for (zone, standalone_length) in [(MsiZone::JRainbow1, 200_usize), (MsiZone::JRainbow2, 240)] {
            let layout = zone.layout();
            let mode = if synced { MsiMode::Static } else { MsiMode::Direct };
            packet.write_zone_block(
                layout.offset,
                mode,
                Rgb::BLACK,
                Rgb::BLACK,
                0x29,
                color_flags::USE_CUSTOM_COLOR,
            );
            let length = if synced { SYNC_MODE_STRIP_LIMIT } else { standalone_length };
            packet.bytes[layout.led_count_offset.expect("Rainbow-Zone hat ein Längenbyte")] = length as u8;
        }

        let onboard = MsiZone::Onboard.layout();
        packet.write_zone_block(
            onboard.offset,
            MsiMode::Direct,
            Rgb::BLACK,
            Rgb::BLACK,
            0x29 | speed_brightness::SYNC_JRGB,
            color_flags::PER_LED_FULL_SYNC,
        );
        for &slave in onboard.slaves {
            packet.write_zone_block(
                slave,
                MsiMode::Static,
                Rgb::BLACK,
                Rgb::BLACK,
                0x28,
                color_flags::USE_CUSTOM_COLOR,
            );
        }

        packet.set_save(false);
        packet
    }

    /// Ob das Board gerade im Direktmodus steht.
    pub fn is_direct_mode(&self) -> bool {
        self.bytes[MsiZone::Onboard.layout().offset] == MsiMode::Direct as u8
    }
}

/// Das Direktmodus-Paket, Report 0x53.
///
/// Ein Paket versorgt im gekoppelten Modus alle Zonen gleichzeitig. Die
/// Reihenfolge der Farbtripel ist fest verdrahtet und richtet sich nach der
/// Bestueckung des Boards.
pub struct PerLedPacket {
    bytes: [u8; PER_LED_LEN],
}

impl PerLedPacket {
    /// Startindex einer Zone im gemeinsamen Farbfeld.
    ///
    /// Die Aufteilung folgt der Bestueckung von MS-7C56: sechs Onboard-Punkte,
    /// dann der eine 12-Volt-Header, dann die beiden adressierbaren Header mit
    /// je 40 Plaetzen.
    pub fn zone_start(zone: MsiZone) -> usize {
        match zone {
            MsiZone::Onboard => 0,
            MsiZone::JRgb1 => ONBOARD_LED_COUNT,
            MsiZone::JRainbow1 => ONBOARD_LED_COUNT + 1,
            MsiZone::JRainbow2 => ONBOARD_LED_COUNT + 1 + SYNC_MODE_STRIP_LIMIT,
        }
    }

    /// Anzahl Plaetze, die eine Zone im gemeinsamen Farbfeld belegt.
    pub fn zone_capacity(zone: MsiZone) -> usize {
        match zone {
            MsiZone::Onboard => ONBOARD_LED_COUNT,
            MsiZone::JRgb1 => 1,
            MsiZone::JRainbow1 | MsiZone::JRainbow2 => SYNC_MODE_STRIP_LIMIT,
        }
    }

    pub fn new() -> Self {
        let mut bytes = [0_u8; PER_LED_LEN];
        bytes[0] = REPORT_PER_LED;
        bytes[1] = 0x25;
        // Kanalwahl 0x06 bedeutet: ein Paket fuer alle Zonen gemeinsam
        bytes[2] = 0x06;
        bytes[3] = 0x00;
        bytes[4] = 0x00;
        Self { bytes }
    }

    /// Schreibt die Farben einer Zone an ihren Platz im Paket.
    ///
    /// Ueberzaehlige Farben werden verworfen. Das ist der Fall, wenn der Nutzer
    /// einen laengeren Streifen eingestellt hat, als der gekoppelte Modus
    /// aufnehmen kann.
    pub fn set_zone_colors(&mut self, zone: MsiZone, colors: &[Rgb]) {
        let start = Self::zone_start(zone);
        let capacity = Self::zone_capacity(zone);

        for (slot, color) in colors.iter().take(capacity).enumerate() {
            let offset = PER_LED_DATA_OFFSET + (start + slot) * 3;
            self.bytes[offset] = color.r;
            self.bytes[offset + 1] = color.g;
            self.bytes[offset + 2] = color.b;
        }
    }

    pub fn as_bytes(&self) -> &[u8; PER_LED_LEN] {
        &self.bytes
    }
}

impl Default for PerLedPacket {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_lengths_match_the_specification() {
        assert_eq!(ConfigPacket::blank().as_bytes().len(), 185);
        assert_eq!(PerLedPacket::new().as_bytes().len(), 725);
        // Kopf plus 240 Farbtripel
        assert_eq!(PER_LED_DATA_OFFSET + PER_LED_CAPACITY * 3, PER_LED_LEN);
    }

    #[test]
    fn speed_and_brightness_share_one_byte() {
        // Volle Helligkeit, mittlere Geschwindigkeit
        assert_eq!(encode_speed_brightness(0.5, 1.0), (10 << 2) | 1);
        // Volle Helligkeit, langsam
        assert_eq!(encode_speed_brightness(0.0, 1.0), 10 << 2);
        // Dunkel, schnell
        assert_eq!(encode_speed_brightness(1.0, 0.0), 2);
    }

    #[test]
    fn speed_and_brightness_stay_inside_their_bits() {
        let packed = encode_speed_brightness(5.0, 5.0);
        assert_eq!(packed & speed_brightness::SPEED_MASK, SPEED_STEPS);
        assert_eq!(packed >> speed_brightness::BRIGHTNESS_SHIFT, BRIGHTNESS_STEPS);
        // Das Kopplungsbit darf durch Ueberlauf nicht versehentlich gesetzt werden
        assert_eq!(packed & speed_brightness::SYNC_JRGB, 0);
    }

    #[test]
    fn static_effect_lands_at_the_documented_offsets() {
        let mut packet = ConfigPacket::blank();
        packet.set_zone_effect(
            MsiZone::JRainbow1,
            MsiMode::Static,
            Rgb::new(0x11, 0x22, 0x33),
            Rgb::new(0x44, 0x55, 0x66),
            0.0,
            1.0,
        );
        let bytes = packet.as_bytes();

        assert_eq!(bytes[0], REPORT_CONFIG);
        assert_eq!(bytes[31], MsiMode::Static as u8);
        assert_eq!(&bytes[32..35], &[0x11, 0x22, 0x33]);
        assert_eq!(bytes[35], 10 << 2);
        assert_eq!(&bytes[36..39], &[0x44, 0x55, 0x66]);
        assert_eq!(bytes[39] & color_flags::USE_CUSTOM_COLOR, color_flags::USE_CUSTOM_COLOR);
        assert_eq!(bytes[40], 0);
    }

    #[test]
    fn onboard_effect_is_mirrored_into_every_slave_block() {
        let mut packet = ConfigPacket::blank();
        packet.set_zone_effect(
            MsiZone::Onboard,
            MsiMode::Breathing,
            Rgb::new(9, 8, 7),
            Rgb::BLACK,
            0.5,
            1.0,
        );
        let bytes = packet.as_bytes();

        for offset in [74, 84, 94, 104, 114, 124, 134] {
            assert_eq!(bytes[offset], MsiMode::Breathing as u8, "Block bei {offset}");
            assert_eq!(&bytes[offset + 1..offset + 4], &[9, 8, 7], "Block bei {offset}");
        }
    }

    #[test]
    fn coupling_bits_follow_the_effect_number() {
        let onboard = MsiZone::Onboard.layout().offset;
        let pipe_bits = color_flags::SYNC_JPIPE1 | color_flags::SYNC_JPIPE2;

        // Farbwelle liegt ueber der Schwelle und braucht die Kopplung
        let mut packet = ConfigPacket::blank();
        packet.set_zone_effect(MsiZone::JRgb1, MsiMode::ColorWave, Rgb::WHITE, Rgb::BLACK, 0.5, 1.0);
        assert_eq!(packet.as_bytes()[onboard + 4] & speed_brightness::SYNC_JRGB, speed_brightness::SYNC_JRGB);
        assert_eq!(packet.as_bytes()[onboard + 8] & pipe_bits, pipe_bits);

        // Ein einfacher Effekt danach muss die Bits wieder loeschen
        packet.set_zone_effect(MsiZone::JRgb1, MsiMode::Static, Rgb::WHITE, Rgb::BLACK, 0.5, 1.0);
        assert_eq!(packet.as_bytes()[onboard + 4] & speed_brightness::SYNC_JRGB, 0);
        assert_eq!(packet.as_bytes()[onboard + 8] & pipe_bits, 0);
    }

    #[test]
    fn rainbow_mode_does_not_claim_custom_colors() {
        let mut packet = ConfigPacket::blank();
        packet.set_zone_effect(MsiZone::JRainbow1, MsiMode::RainbowWave, Rgb::WHITE, Rgb::BLACK, 0.5, 1.0);
        assert_eq!(packet.as_bytes()[39] & color_flags::USE_CUSTOM_COLOR, 0);
    }

    #[test]
    fn strip_length_is_capped_at_the_firmware_limit() {
        let mut packet = ConfigPacket::blank();
        packet.set_zone_led_count(MsiZone::JRainbow1, 5000);
        assert_eq!(packet.as_bytes()[41], 200);

        packet.set_zone_led_count(MsiZone::JRainbow2, 12);
        assert_eq!(packet.as_bytes()[52], 12);
    }

    #[test]
    fn save_flag_defaults_to_off() {
        let mut packet = ConfigPacket::blank();
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
        packet.set_save(true);
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 1);
        packet.set_save(false);
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
    }

    #[test]
    fn arming_packet_marks_direct_mode_and_never_saves() {
        let packet = ConfigPacket::direct_mode_arming([20, 20]);
        assert!(packet.is_direct_mode());
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
        assert_eq!(packet.as_bytes()[MsiZone::Onboard.layout().offset + 8], color_flags::PER_LED_FULL_SYNC);
    }

    #[test]
    fn long_strips_switch_the_rainbow_zones_to_their_own_channel() {
        let short = ConfigPacket::direct_mode_arming([40, 40]);
        assert_eq!(short.as_bytes()[31], MsiMode::Static as u8);
        assert_eq!(short.as_bytes()[41], SYNC_MODE_STRIP_LIMIT as u8);

        let long = ConfigPacket::direct_mode_arming([60, 40]);
        assert_eq!(long.as_bytes()[31], MsiMode::Direct as u8);
        assert_eq!(long.as_bytes()[41], 200);
    }

    #[test]
    fn zones_do_not_overlap_in_the_per_led_packet() {
        let mut previous_end = 0;
        for zone in [MsiZone::Onboard, MsiZone::JRgb1, MsiZone::JRainbow1, MsiZone::JRainbow2] {
            let start = PerLedPacket::zone_start(zone);
            assert_eq!(start, previous_end, "Lücke oder Überlappung bei {}", zone.label());
            previous_end = start + PerLedPacket::zone_capacity(zone);
        }
        assert!(previous_end <= PER_LED_CAPACITY);
    }

    #[test]
    fn per_led_colors_land_at_their_zone_offset() {
        let mut packet = PerLedPacket::new();
        packet.set_zone_colors(MsiZone::JRainbow1, &[Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)]);

        let start = PER_LED_DATA_OFFSET + PerLedPacket::zone_start(MsiZone::JRainbow1) * 3;
        assert_eq!(&packet.as_bytes()[start..start + 6], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn per_led_ignores_colors_beyond_the_zone_capacity() {
        let mut packet = PerLedPacket::new();
        let overflow = vec![Rgb::WHITE; 100];
        packet.set_zone_colors(MsiZone::JRainbow1, &overflow);

        // Der erste Platz der Folgezone muss unberuehrt bleiben
        let next = PER_LED_DATA_OFFSET + PerLedPacket::zone_start(MsiZone::JRainbow2) * 3;
        assert_eq!(&packet.as_bytes()[next..next + 3], &[0, 0, 0]);
    }

    #[test]
    fn twinkle_has_no_firmware_equivalent() {
        assert_eq!(native_mode(EffectKind::Twinkle), None);
        assert_eq!(native_mode(EffectKind::Static), Some(MsiMode::Static));
        assert_eq!(native_mode(EffectKind::Off), Some(MsiMode::Disable));
    }
}
