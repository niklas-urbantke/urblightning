//! Der Beleuchtungsblock im Einstellungsspeicher der SGM50W.
//!
//! Sieben Byte ab Adresse `0xA0`:
//!
//! ```text
//! [Modus] [Rot] [Gruen] [Blau] [Tempo] [Helligkeit] [Pruefsumme]
//! ```
//!
//! Die Pruefsumme ist dieselbe wie die des Paketrahmens, nur ueber die sechs
//! Bytes davor. Tempo und Helligkeit sind keine linearen Werte, sondern Eintraege
//! aus festen Tabellen der Compx-Referenz, zehn Stufen je Regler. Am Geraet
//! bestaetigt: im Auslieferungszustand stehen dort beide Male `0x96`, also
//! Stufe sechs.
//!
//! Der Block passt in ein einzelnes Schreibpaket. Geschrieben wird deshalb nur
//! er, alles andere im Speicher bleibt unberuehrt: DPI-Stufen,
//! Tastenbelegung und Abfragerate behaelt die Maus so, wie sie sie hat.

use urb_core::{EffectKind, Rgb};

use crate::sharkoon::protocol::checksum;

/// Adresse des Blocks.
pub const ADDRESS: u16 = 0x00A0;

/// Laenge des Blocks einschliesslich Pruefsumme.
pub const LEN: usize = 7;

/// Stufen je Regler.
pub const LEVELS: usize = 10;

/// Tempo fuer alle Modi ausser Fliessen, Stufe eins zuerst.
const SPEED: [u8; LEVELS] = [0xFF, 0xE6, 0xD2, 0xBE, 0xAA, 0x96, 0x82, 0x6E, 0x46, 0x28];
/// Helligkeit fuer alle Modi ausser Fliessen.
const BRIGHTNESS: [u8; LEVELS] = [0x2D, 0x32, 0x4B, 0x64, 0x7D, 0x96, 0xAF, 0xC8, 0xE1, 0xFF];
/// Tempo im Modus Fliessen.
const SPEED_FLOW: [u8; LEVELS] = [0x0A, 0x09, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01];
/// Helligkeit im Modus Fliessen.
const BRIGHTNESS_FLOW: [u8; LEVELS] = [0x48, 0x5C, 0x70, 0x84, 0x98, 0xAC, 0xC0, 0xD4, 0xE8, 0xFC];

/// Die Modi der Firmware mit ihrer Nummer im Speicher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    /// Farbverlauf ueber die Leuchtdioden.
    Flow = 0,
    /// Eine Farbe, die auf- und abblendet.
    Breathing = 1,
    /// Eine feste Farbe.
    Static = 2,
    /// Alle Leuchtdioden gemeinsam durch den Farbkreis. Am Geraet bestaetigt.
    Neon = 3,
    Off = 4,
    /// Lauflicht ueber die sieben Leuchtdioden. Laeuft an der SGM50W durch alle
    /// Farben und uebergeht die gewaehlte, am Geraet beobachtet. Die ersten
    /// beiden Leuchtdioden gehen dabei gemeinsam an, danach stockt es kurz:
    /// das Muster rechnet die Firmware, darauf gibt es keinen Einfluss.
    Scrolling = 5,
    /// Atmen, mit jedem Atemzug eine andere Farbe.
    ColorBreathing = 7,
}

impl Mode {
    pub const ALL: [Mode; 7] = [
        Mode::Flow,
        Mode::Breathing,
        Mode::Static,
        Mode::Neon,
        Mode::Off,
        Mode::Scrolling,
        Mode::ColorBreathing,
    ];

    pub fn from_raw(raw: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| *mode as u8 == raw)
    }

    fn tables(self) -> (&'static [u8; LEVELS], &'static [u8; LEVELS]) {
        if self == Mode::Flow {
            (&SPEED_FLOW, &BRIGHTNESS_FLOW)
        } else {
            (&SPEED, &BRIGHTNESS)
        }
    }
}

/// Bildet einen urblightning-Effekt auf einen Modus der Firmware ab.
pub fn firmware_mode(kind: EffectKind) -> Option<Mode> {
    match kind {
        EffectKind::Off => Some(Mode::Off),
        EffectKind::Static => Some(Mode::Static),
        EffectKind::Breathing => Some(Mode::Breathing),
        EffectKind::ColorCycle => Some(Mode::Neon),
        EffectKind::ColorBreathing => Some(Mode::ColorBreathing),
        EffectKind::Rainbow => Some(Mode::Flow),
        // Naechstliegender Eintrag: ein wanderndes Lauflicht
        EffectKind::Wave => Some(Mode::Scrolling),
        EffectKind::Flash | EffectKind::Twinkle | EffectKind::RainbowStill => None,
    }
}

/// Umrechnung von Bildschirmfarben auf die Leuchtdioden der Maus.
///
/// Die Leuchtdioden setzen jeden Wert linear in Licht um, ein Bildschirm
/// dagegen ueber eine Gammakurve. Ohne Umrechnung leuchten kleine Anteile viel
/// zu stark: das Rot `#E01B24` aus der Farbauswahl von GNOME traegt elf Prozent
/// Gruen und vierzehn Prozent Blau in sich und wurde an der Maus rosa.
///
/// Dazu kommt, dass die drei Farben der Leuchtdiode unterschiedlich hell
/// wirken, Gruen deutlich staerker als Blau. Die Verstaerkung je Kanal gleicht
/// das aus. Beide Werte sind am Geraet abgeglichen, nicht berechnet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    /// Exponent der Kurve. Fuer Leuchtdioden ist 2,8 gebraeuchlich, staerker
    /// als die 2,2 eines Bildschirms.
    pub gamma: f32,
    /// Anteil je Kanal in Rot, Gruen, Blau, von 0.0 bis 1.0.
    pub gains: [f32; 3],
}

impl Default for Calibration {
    fn default() -> Self {
        Self { gamma: 2.8, gains: [1.0, 1.0, 1.0] }
    }
}

impl Calibration {
    /// Bildschirmfarbe in Ansteuerwerte.
    pub fn to_led(&self, color: Rgb) -> Rgb {
        let channel = |value: u8, gain: f32| {
            ((value as f32 / 255.0).powf(self.gamma) * gain.clamp(0.0, 1.0) * 255.0).round() as u8
        };
        Rgb::new(
            channel(color.r, self.gains[0]),
            channel(color.g, self.gains[1]),
            channel(color.b, self.gains[2]),
        )
    }

    /// Ansteuerwerte zurueck in eine Bildschirmfarbe, fuer gelesene Bloecke.
    pub fn from_led(&self, color: Rgb) -> Rgb {
        let channel = |value: u8, gain: f32| {
            if gain <= 0.0 {
                return 0;
            }
            let linear = (value as f32 / 255.0 / gain).clamp(0.0, 1.0);
            (linear.powf(1.0 / self.gamma) * 255.0).round() as u8
        };
        Rgb::new(
            channel(color.r, self.gains[0]),
            channel(color.g, self.gains[1]),
            channel(color.b, self.gains[2]),
        )
    }
}

/// Der naechste Modus in der Runde der Beleuchtungstaste.
///
/// Die Firmware selbst schaltet nur Neon, Farbatmen, Lauflicht und Fliessen
/// durch. Solange urblightning laeuft, kommen Statisch und Atmen dazu, in der
/// Reihenfolge der Oberflaeche. Aus gehoert nicht zur Runde.
pub fn button_next(mode: Mode) -> Option<Mode> {
    match mode {
        Mode::Static => Some(Mode::Breathing),
        Mode::Breathing => Some(Mode::Neon),
        Mode::Neon => Some(Mode::ColorBreathing),
        Mode::ColorBreathing => Some(Mode::Scrolling),
        Mode::Scrolling => Some(Mode::Flow),
        Mode::Flow => Some(Mode::Static),
        Mode::Off => None,
    }
}

/// Ob die Firmware den naechsten Schritt der Runde selbst vollzieht.
///
/// Nach Fliessen setzt sie zwar Neon, die erweiterte Runde will dort aber
/// Statisch, das schreibt urblightning.
pub fn firmware_steps_itself(mode: Mode) -> bool {
    matches!(mode, Mode::Neon | Mode::ColorBreathing | Mode::Scrolling)
}

/// Der Block, den die Firmware beim Weiterschalten mit der Taste schreibt.
///
/// Am Geraet mitgeschnitten. Die Farbe setzt sie dabei auf ihr Rot zurueck,
/// Tempo und Helligkeit sind je Modus fest.
pub fn firmware_preset(mode: Mode) -> Option<[u8; LEN]> {
    match mode {
        Mode::Neon => Some([0x03, 0xFF, 0x00, 0x00, 0x96, 0x96, 0x27]),
        Mode::ColorBreathing => Some([0x07, 0xFF, 0x00, 0x00, 0x96, 0x96, 0x23]),
        Mode::Scrolling => Some([0x05, 0xFF, 0x00, 0x00, 0x32, 0x96, 0x89]),
        Mode::Flow => Some([0x00, 0xFF, 0x00, 0x00, 0x03, 0xFC, 0x57]),
        Mode::Static | Mode::Breathing | Mode::Off => None,
    }
}

/// Umkehrung von [`firmware_mode`]: welcher Effekt einem Modus entspricht.
pub fn effect_kind(mode: Mode) -> Option<EffectKind> {
    match mode {
        Mode::Off => Some(EffectKind::Off),
        Mode::Static => Some(EffectKind::Static),
        Mode::Breathing => Some(EffectKind::Breathing),
        Mode::Neon => Some(EffectKind::ColorCycle),
        Mode::Flow => Some(EffectKind::Rainbow),
        Mode::Scrolling => Some(EffectKind::Wave),
        Mode::ColorBreathing => Some(EffectKind::ColorBreathing),
    }
}

/// Rechnet eine Stufe von eins bis zehn in einen Regler von 0.0 bis 1.0 um.
pub fn fraction_from_level(level: u8) -> f32 {
    f32::from(level.clamp(1, LEVELS as u8) - 1) / (LEVELS as f32 - 1.0)
}

/// Der entschluesselte Block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub mode: Mode,
    /// Die Farbe, wie sie auf dem Bildschirm aussieht. Erst beim Schreiben
    /// wird sie mit [`Calibration::to_led`] auf die Leuchtdioden umgerechnet.
    pub color: Rgb,
    /// Stufe eins bis zehn.
    pub speed: u8,
    /// Stufe eins bis zehn.
    pub brightness: u8,
}

impl Lighting {
    pub fn encode(&self, calibration: &Calibration) -> [u8; LEN] {
        let (speeds, brightnesses) = self.mode.tables();
        let led = calibration.to_led(self.color);
        let mut block = [
            self.mode as u8,
            led.r,
            led.g,
            led.b,
            speeds[level_index(self.speed)],
            brightnesses[level_index(self.brightness)],
            0,
        ];
        block[LEN - 1] = checksum(&block[..LEN - 1]);
        block
    }

    /// Entschluesselt einen gelesenen Block.
    ///
    /// Ein Tabellenwert, den die Liste nicht kennt, wird als naechstliegende
    /// Stufe gelesen, statt den ganzen Block zu verwerfen. Ein unbekannter Modus oder
    /// eine falsche Pruefsumme ergeben dagegen `None`: dann stimmt die Belegung
    /// nicht, und der Block darf nicht als Grundlage fuer Aenderungen dienen.
    pub fn decode(block: &[u8], calibration: &Calibration) -> Option<Self> {
        if block.len() < LEN || block[LEN - 1] != checksum(&block[..LEN - 1]) {
            return None;
        }
        let mode = Mode::from_raw(block[0])?;
        let (speeds, brightnesses) = mode.tables();
        // Die Taste an der Maus schreibt eigene Voreinstellungen, die nicht
        // immer in der Tabelle stehen, beim Lauflicht etwa ein Tempo von 0x32.
        // Dann gilt die naechstliegende Stufe.
        let level = |table: &[u8; LEVELS], raw: u8| {
            let index = (0..LEVELS)
                .min_by_key(|index| (i16::from(table[*index]) - i16::from(raw)).abs())
                .unwrap_or(0);
            index as u8 + 1
        };

        Some(Self {
            mode,
            color: calibration.from_led(Rgb::new(block[1], block[2], block[3])),
            speed: level(speeds, block[4]),
            brightness: level(brightnesses, block[5]),
        })
    }
}

/// Rechnet einen Regler von 0.0 bis 1.0 in eine Stufe von eins bis zehn um.
pub fn level_from_fraction(value: f32) -> u8 {
    let value = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.5 };
    1 + (value * (LEVELS as f32 - 1.0)).round() as u8
}

fn level_index(level: u8) -> usize {
    (level.clamp(1, LEVELS as u8) - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Am 13.10.2026 von der angeschlossenen Maus gelesen: Neon, Rot, Stufe 6.
    const FACTORY: [u8; LEN] = [0x03, 0xFF, 0x00, 0x00, 0x96, 0x96, 0x27];

    #[test]
    fn decodes_the_block_read_from_the_mouse() {
        let lighting = Lighting::decode(&FACTORY, &Calibration::default()).unwrap();

        assert_eq!(lighting.mode, Mode::Neon);
        assert_eq!(lighting.color, Rgb::new(0xFF, 0, 0));
        assert_eq!(lighting.speed, 6);
        assert_eq!(lighting.brightness, 6);
        assert_eq!(lighting.encode(&Calibration::default()), FACTORY);
    }

    #[test]
    fn values_written_by_the_button_land_on_the_nearest_level() {
        // Am Geraet gelesen: Lauflicht nach Druck auf die Taste
        let block = [0x05, 0xFF, 0x00, 0x00, 0x32, 0x96, 0x89];
        let lighting = Lighting::decode(&block, &Calibration::default()).unwrap();

        assert_eq!(lighting.mode, Mode::Scrolling);
        assert_eq!(lighting.speed, 10);
        assert_eq!(lighting.brightness, 6);
    }

    #[test]
    fn broken_or_unknown_blocks_are_rejected() {
        let mut broken = FACTORY;
        broken[6] ^= 1;
        assert!(Lighting::decode(&broken, &Calibration::default()).is_none());

        let mut unknown = FACTORY;
        unknown[0] = 6;
        unknown[6] = checksum(&unknown[..6]);
        assert!(Lighting::decode(&unknown, &Calibration::default()).is_none());
    }

    #[test]
    fn flow_uses_its_own_tables() {
        let lighting = Lighting { mode: Mode::Flow, color: Rgb::BLACK, speed: 10, brightness: 1 };
        let block = lighting.encode(&Calibration::default());

        assert_eq!(block[4], 0x01);
        assert_eq!(block[5], 0x48);
        assert_eq!(Lighting::decode(&block, &Calibration::default()), Some(lighting));
    }

    #[test]
    fn levels_are_clamped() {
        let lighting = Lighting { mode: Mode::Static, color: Rgb::BLACK, speed: 0, brightness: 99 };
        let block = lighting.encode(&Calibration::default());

        assert_eq!(block[4], SPEED[0]);
        assert_eq!(block[5], BRIGHTNESS[LEVELS - 1]);
    }

    #[test]
    fn small_channels_stop_tinting_a_saturated_color() {
        // GNOME-Rot, das ohne Umrechnung an der Maus rosa aussah
        let led = Calibration::default().to_led(Rgb::new(0xE0, 0x1B, 0x24));

        assert!(led.r > 0xB0);
        assert!(led.g <= 3 && led.b <= 3);
    }

    #[test]
    fn full_and_empty_channels_stay_exact() {
        let calibration = Calibration::default();
        assert_eq!(calibration.to_led(Rgb::new(255, 0, 255)), Rgb::new(255, 0, 255));
        assert_eq!(calibration.from_led(Rgb::new(255, 0, 255)), Rgb::new(255, 0, 255));
    }

    #[test]
    fn gains_scale_each_channel() {
        let calibration = Calibration { gamma: 1.0, gains: [1.0, 0.5, 0.0] };
        assert_eq!(calibration.to_led(Rgb::new(255, 255, 255)), Rgb::new(255, 128, 0));
        assert_eq!(calibration.from_led(Rgb::new(255, 128, 0)), Rgb::new(255, 255, 0));
    }

    #[test]
    fn reading_back_a_written_block_reproduces_it() {
        for value in [0_u8, 1, 27, 48, 100, 128, 200, 254, 255] {
            let lighting = Lighting {
                mode: Mode::Static,
                color: Rgb::new(value, 255 - value, value / 2),
                speed: 6,
                brightness: 10,
            };
            let block = lighting.encode(&Calibration::default());
            assert_eq!(Lighting::decode(&block, &Calibration::default()).unwrap().encode(&Calibration::default()), block);
        }
    }

    #[test]
    fn firmware_presets_carry_valid_checksums() {
        for mode in Mode::ALL {
            if let Some(block) = firmware_preset(mode) {
                let decoded = Lighting::decode(&block, &Calibration::default()).unwrap();
                assert_eq!(decoded.mode, mode);
            }
        }
    }

    #[test]
    fn the_button_cycle_visits_every_mode_but_off_once() {
        let mut mode = Mode::Static;
        let mut seen = Vec::new();
        loop {
            seen.push(mode);
            mode = button_next(mode).unwrap();
            if mode == Mode::Static {
                break;
            }
        }
        assert_eq!(seen.len(), Mode::ALL.len() - 1);
        assert!(!seen.contains(&Mode::Off));
        assert_eq!(button_next(Mode::Off), None);
    }

    #[test]
    fn modes_and_effects_map_both_ways() {
        for mode in Mode::ALL {
            if let Some(kind) = effect_kind(mode) {
                assert_eq!(firmware_mode(kind), Some(mode));
            }
        }
    }

    #[test]
    fn levels_survive_the_trip_through_a_fraction() {
        for level in 1..=LEVELS as u8 {
            assert_eq!(level_from_fraction(fraction_from_level(level)), level);
        }
    }

    #[test]
    fn fractions_map_onto_ten_levels() {
        assert_eq!(level_from_fraction(0.0), 1);
        assert_eq!(level_from_fraction(1.0), 10);
        assert_eq!(level_from_fraction(0.5), 6);
        assert_eq!(level_from_fraction(f32::NAN), 6);
    }
}
