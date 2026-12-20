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
        EffectKind::ColorBreathing | EffectKind::Twinkle | EffectKind::RainbowStill => None,
    }
}

/// Umkehrung von [`native_mode`] fuer gelesene Bloecke.
///
/// Effekte, auf die urblightning nicht abbildet, ergeben `None`. Die Zone
/// zeigt dann in der Oberflaeche nichts statt eines falschen Effekts.
pub fn effect_kind(raw_mode: u8) -> Option<EffectKind> {
    [
        EffectKind::Off,
        EffectKind::Static,
        EffectKind::Breathing,
        EffectKind::Flash,
        EffectKind::ColorCycle,
        EffectKind::Wave,
        EffectKind::Rainbow,
    ]
    .into_iter()
    .find(|kind| native_mode(*kind).map(|mode| mode as u8) == Some(raw_mode))
}

/// Ein aus dem Konfigurationspaket gelesener Zonenzustand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneState {
    pub kind: EffectKind,
    pub primary: Rgb,
    pub secondary: Rgb,
    pub speed: f32,
    pub brightness: f32,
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

    /// Direktmodus, bei dem die adressierbaren Header eigene Pakete bekommen.
    /// Gebraucht, sobald ein Streifen laenger ist als das gemeinsame Paket fasst.
    pub const PER_LED_BASIC_SYNC: u8 = USE_CUSTOM_COLOR | SYNC_ONBOARD | SYNC_JPIPE1 | SYNC_JPIPE2;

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

/// Die Zonen des Paketformats, die urblightning ansteuert.
///
/// Welche davon ein Board tatsaechlich besitzt, steht in seinem
/// [`BoardProfile`]. Das Format sieht noch mehr vor, etwa Anschluesse fuer
/// Corsair-Luefter, die keines der bekannten Boards hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsiZone {
    /// 12-Volt-Header, nicht adressierbar, eine Farbe fuer den ganzen Streifen.
    JRgb1,
    /// Zweiter 12-Volt-Header.
    JRgb2,
    /// 5-Volt-Header fuer adressierbare Streifen, bis zu 200 LEDs.
    JRainbow1,
    /// 5-Volt-Header fuer adressierbare Streifen, bis zu 240 LEDs.
    JRainbow2,
    /// Beleuchtung auf der Platine, beim B550 ueber sechs eigene Bloecke.
    Onboard,
    /// Beleuchtung auf der Platine, die beim B650 EDGE ueber den Block JPIPE1
    /// laeuft. Im Direktmodus mehrere einzeln ansteuerbare Punkte.
    JPipe1,
}

/// Groesste Streifenlaenge, bis zu der alle Zonen ueber ein gemeinsames
/// Direktmodus-Paket laufen koennen.
pub const SYNC_MODE_STRIP_LIMIT: usize = 40;

/// Was ein Board an Beleuchtung hat und wie es im Direktmodus verteilt ist.
///
/// Die Werte stammen aus der Boardtabelle von OpenRGB
/// (`MSIMotherboard185Controller.cpp`), die je Produktkennung die Zahl der
/// Onboard-Punkte, der JPIPE-Punkte, der 12-Volt-Header und die vorhandenen
/// Zonen fuehrt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardProfile {
    pub product_id: u16,
    pub model: &'static str,
    /// Die Zonen des Boards in der Reihenfolge der Oberflaeche.
    pub zones: &'static [MsiZone],
    /// Onboard-Punkte, die ueber die Onboard-Bloecke laufen.
    pub onboard_leds: usize,
    /// Punkte am Block JPIPE1.
    pub pipe1_leds: usize,
    /// Vorhandene 12-Volt-Header. Jeder belegt im Direktmodus einen Platz.
    pub jrgb_headers: usize,
    /// Kleinste Firmware-Version, mit der das Paketformat zuverlaessig laeuft.
    /// Null heisst: keine Einschraenkung bekannt.
    pub minimum_firmware: u8,
}

/// Die Boards, die urblightning kennt.
pub const BOARDS: [BoardProfile; 2] = [
    BoardProfile {
        product_id: 0x7C56,
        model: "MSI MPG B550 Gaming Plus",
        zones: &[MsiZone::Onboard, MsiZone::JRgb1, MsiZone::JRainbow1, MsiZone::JRainbow2],
        onboard_leds: 6,
        pipe1_leds: 0,
        jrgb_headers: 1,
        minimum_firmware: 6,
    },
    BoardProfile {
        product_id: 0x7E10,
        model: "MSI MPG B650 EDGE WIFI",
        // JRGB1 und JRGB2 sind am Zielrechner nicht belegt und werden nicht
        // angeboten. Ihre Plaetze im Direktmodus bleiben trotzdem bestehen.
        zones: &[MsiZone::JPipe1, MsiZone::JRainbow1, MsiZone::JRainbow2],
        onboard_leds: 0,
        pipe1_leds: 6,
        jrgb_headers: 2,
        minimum_firmware: 0,
    },
];

impl BoardProfile {
    pub fn find(product_id: u16) -> Option<&'static BoardProfile> {
        BOARDS.iter().find(|board| board.product_id == product_id)
    }

    /// Feste Zahl der Punkte einer nicht verlaengerbaren Zone.
    pub fn fixed_led_count(&self, zone: MsiZone) -> usize {
        match zone {
            MsiZone::Onboard => self.onboard_leds,
            MsiZone::JPipe1 => self.pipe1_leds,
            MsiZone::JRgb1 | MsiZone::JRgb2 => 1,
            MsiZone::JRainbow1 | MsiZone::JRainbow2 => SYNC_MODE_STRIP_LIMIT,
        }
    }
}

impl MsiZone {
    fn layout(self) -> ZoneLayout {
        match self {
            MsiZone::JRgb1 => ZoneLayout {
                offset: 1,
                led_count_offset: None,
                slaves: &[],
            },
            MsiZone::JRgb2 => ZoneLayout {
                offset: 174,
                led_count_offset: None,
                slaves: &[],
            },
            MsiZone::JPipe1 => ZoneLayout {
                offset: 11,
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
            MsiZone::JRgb2 => "JRGB2",
            MsiZone::JRainbow1 => "JRAINBOW1",
            MsiZone::JRainbow2 => "JRAINBOW2",
            MsiZone::Onboard => "Onboard",
            MsiZone::JPipe1 => "Board (JPIPE1)",
        }
    }

    /// Ob die Zone einzeln ansteuerbare LEDs hat.
    pub fn is_addressable(self) -> bool {
        matches!(self, MsiZone::JRainbow1 | MsiZone::JRainbow2)
    }

    /// Groesste Streifenlaenge, die die Firmware fuer eine adressierbare Zone
    /// annimmt. Bei den uebrigen ist es die Zahl ihrer Platzhalter im Paket.
    pub fn max_led_count(self) -> usize {
        match self {
            MsiZone::JRainbow1 => 200,
            MsiZone::JRainbow2 => 240,
            MsiZone::JRgb1 | MsiZone::JRgb2 => 1,
            // Ein Block, die Zahl der Punkte haengt am Board
            MsiZone::Onboard | MsiZone::JPipe1 => 1,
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
    pub fn blank(board: &BoardProfile) -> Self {
        let mut bytes = [0_u8; CONFIG_LEN];
        bytes[0] = REPORT_CONFIG;
        // Der Onboard-Block steuert die Kopplung aller Zonen und den
        // Direktmodus, auch auf Boards ohne eigene Onboard-Punkte
        let zones = board.zones.iter().copied().chain(std::iter::once(MsiZone::Onboard));
        for zone in zones {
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

        self.decouple_headers();
        self.update_onboard_coupling(mode);
    }

    /// Loest die adressierbaren Header vom Onboard-Block.
    ///
    /// Mystic Light kann JRAINBOW1, JRAINBOW2 und den Corsair-Anschluss an den
    /// Onboard-Block koppeln, dann folgen sie dessen Effekt und uebergehen ihre
    /// eigenen Bloecke. Am B650 EDGE stand das so im Board (`0x87`), und das
    /// Einstellen einer einzelnen Zone blieb an diesen Anschluessen wirkungslos.
    /// OpenRGB loest die Kopplung beim Start ebenso.
    fn decouple_headers(&mut self) {
        let onboard = MsiZone::Onboard.layout().offset;
        self.bytes[onboard + 8] &=
            !(color_flags::SYNC_JRAINBOW1 | color_flags::SYNC_JRAINBOW2 | color_flags::SYNC_JCORSAIR);
    }

    /// Laesst den Onboard-Block einer Zone folgen.
    ///
    /// Fuer Boards ohne eigene Onboard-Punkte, wenn eine Zone an JPIPE oder
    /// JRGB eingestellt wird. Der Onboard-Block ist dort trotzdem der Taktgeber
    /// und muss denselben Effekt fuehren, so macht es OpenRGB.
    pub fn lead_onboard_master(&mut self, mode: MsiMode) {
        let onboard = MsiZone::Onboard.layout().offset;
        self.bytes[onboard] = mode as u8;
        self.bytes[onboard + 8] |= color_flags::SYNC_ONBOARD;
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
    /// Der Effekt, der in einer Zone eingestellt ist, soweit urblightning ihn
    /// kennt.
    pub fn zone_state(&self, zone: MsiZone) -> Option<ZoneState> {
        let offset = zone.layout().offset;
        let block = &self.bytes[offset..offset + 10];
        let packed = block[4];
        Some(ZoneState {
            kind: effect_kind(block[0])?,
            primary: Rgb::new(block[1], block[2], block[3]),
            secondary: Rgb::new(block[5], block[6], block[7]),
            speed: f32::from(packed & speed_brightness::SPEED_MASK) / f32::from(SPEED_STEPS),
            brightness: (f32::from((packed >> speed_brightness::BRIGHTNESS_SHIFT) & speed_brightness::BRIGHTNESS_MASK)
                / f32::from(BRIGHTNESS_STEPS))
            .min(1.0),
        })
    }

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
    pub fn direct_mode_arming(board: &BoardProfile, strip_lengths: [usize; 2]) -> Self {
        let mut packet = Self::blank(board);
        let synced = strip_lengths.iter().all(|&len| len <= SYNC_MODE_STRIP_LIMIT);

        packet.write_zone_block(
            MsiZone::JRgb1.layout().offset,
            MsiMode::Static,
            Rgb::BLACK,
            Rgb::BLACK,
            0x08,
            color_flags::USE_CUSTOM_COLOR,
        );

        // JPIPE1, JPIPE2 und JRGB2 setzt OpenRGB fuer alle Boards so. Das B550
        // hat sie nicht, dort sind die Bloecke wirkungslos. Beim B650 EDGE
        // laeuft die Platinenbeleuchtung ueber JPIPE1.
        const JPIPE2_OFFSET: usize = 21;
        for offset in [MsiZone::JPipe1.layout().offset, JPIPE2_OFFSET, MsiZone::JRgb2.layout().offset] {
            packet.write_zone_block(
                offset,
                MsiMode::Static,
                Rgb::BLACK,
                Rgb::BLACK,
                0x2A,
                color_flags::USE_CUSTOM_COLOR,
            );
        }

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
            // Mit eigenen Paketen fuer die Streifen haengen diese nicht mehr am
            // gemeinsamen, wie bei OpenRGB
            if synced { color_flags::PER_LED_FULL_SYNC } else { color_flags::PER_LED_BASIC_SYNC },
        );
        // Alle neun weiteren Onboard-Bloecke, wie bei OpenRGB, auch die drei,
        // die die Onboard-Zone im Normalbetrieb nicht mitfuehrt
        const ONBOARD_BLOCKS: [usize; 9] = [84, 94, 104, 114, 124, 134, 144, 154, 164];
        for slave in ONBOARD_BLOCKS {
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
    /// Die Reihenfolge ist fest: Onboard-Punkte, JPIPE1, JPIPE2, je ein Platz
    /// fuer jeden 12-Volt-Header, dann die beiden adressierbaren Header mit je
    /// 40 Plaetzen. Wie viele Plaetze die ersten belegen, steht im Profil des
    /// Boards. JPIPE2 hat keines der bekannten Boards.
    pub fn zone_start(board: &BoardProfile, zone: MsiZone) -> usize {
        let pipe1 = board.onboard_leds;
        let jrgb = pipe1 + board.pipe1_leds;
        let rainbow1 = jrgb + board.jrgb_headers;
        match zone {
            MsiZone::Onboard => 0,
            MsiZone::JPipe1 => pipe1,
            MsiZone::JRgb1 => jrgb,
            MsiZone::JRgb2 => jrgb + 1,
            MsiZone::JRainbow1 => rainbow1,
            MsiZone::JRainbow2 => rainbow1 + SYNC_MODE_STRIP_LIMIT,
        }
    }

    /// Anzahl Plaetze, die eine Zone im gemeinsamen Farbfeld belegt.
    pub fn zone_capacity(board: &BoardProfile, zone: MsiZone) -> usize {
        board.fixed_led_count(zone)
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

    /// Ein eigenes Paket fuer einen adressierbaren Header, 0 fuer JRAINBOW1,
    /// 1 fuer JRAINBOW2.
    ///
    /// Gebraucht, sobald ein Streifen laenger ist als die 40 Plaetze im
    /// gemeinsamen Paket. Kanalwahl 0x04, danach die Nummer des Headers, so
    /// wie OpenRGB es schickt. Ohne diese Pakete blieb ein laengerer Streifen
    /// im Direktmodus dunkel.
    pub fn for_strip(strip: u8) -> Self {
        let mut packet = Self::new();
        packet.bytes[2] = 0x04;
        packet.bytes[3] = strip;
        packet
    }

    /// Schreibt die Farben eines Streifens ab dem ersten Platz, bis zu 240.
    pub fn set_strip_colors(&mut self, colors: &[Rgb]) {
        for (slot, color) in colors.iter().take(PER_LED_CAPACITY).enumerate() {
            let offset = PER_LED_DATA_OFFSET + slot * 3;
            self.bytes[offset] = color.r;
            self.bytes[offset + 1] = color.g;
            self.bytes[offset + 2] = color.b;
        }
    }

    /// Schreibt die Farben einer Zone an ihren Platz im Paket.
    ///
    /// Ueberzaehlige Farben werden verworfen. Das ist der Fall, wenn der Nutzer
    /// einen laengeren Streifen eingestellt hat, als der gekoppelte Modus
    /// aufnehmen kann.
    pub fn set_zone_colors(&mut self, board: &BoardProfile, zone: MsiZone, colors: &[Rgb]) {
        let start = Self::zone_start(board, zone);
        let capacity = Self::zone_capacity(board, zone);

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

    fn b550() -> &'static BoardProfile {
        BoardProfile::find(0x7C56).unwrap()
    }

    fn b650_edge() -> &'static BoardProfile {
        BoardProfile::find(0x7E10).unwrap()
    }

    #[test]
    fn setting_a_zone_releases_the_header_coupling() {
        // Onboard-Block wie am B650 EDGE gelesen: Kennzeichen 0x87
        let mut bytes = [0_u8; CONFIG_LEN];
        bytes[74..84].copy_from_slice(&[0x01, 0xff, 0x1a, 0x00, 0x28, 0xff, 0x1a, 0x00, 0x87, 0x00]);
        let mut packet = ConfigPacket::from_bytes(bytes);

        packet.set_zone_effect(MsiZone::JRainbow2, MsiMode::Static, Rgb::new(0, 0, 255), Rgb::BLACK, 0.0, 1.0);

        let flags = packet.as_bytes()[74 + 8];
        assert_eq!(flags & (color_flags::SYNC_JRAINBOW1 | color_flags::SYNC_JRAINBOW2), 0);
        assert_eq!(flags & color_flags::SYNC_ONBOARD, color_flags::SYNC_ONBOARD);
        assert_eq!(&packet.as_bytes()[42..46], &[0x01, 0, 0, 255]);
    }

    #[test]
    fn zone_state_reads_what_the_board_reported() {
        // JRAINBOW1 am B650 EDGE, am Geraet gelesen: statisch, ff 1a 00, 0x28
        let mut bytes = [0_u8; CONFIG_LEN];
        bytes[31..42].copy_from_slice(&[0x01, 0xff, 0x1a, 0x00, 0x28, 0xff, 0x1a, 0x00, 0x80, 0x00, 0x10]);
        let packet = ConfigPacket::from_bytes(bytes);

        let state = packet.zone_state(MsiZone::JRainbow1).unwrap();
        assert_eq!(state.kind, EffectKind::Static);
        assert_eq!(state.primary, Rgb::new(0xff, 0x1a, 0x00));
        assert_eq!(state.brightness, 1.0);
        assert_eq!(state.speed, 0.0);

        // Ein Effekt, auf den urblightning nicht abbildet, etwa Nummer 5
        bytes[11] = 0x05;
        assert_eq!(ConfigPacket::from_bytes(bytes).zone_state(MsiZone::JPipe1), None);
    }

    #[test]
    fn long_strips_get_their_own_packets() {
        let strip = PerLedPacket::for_strip(1);
        assert_eq!(&strip.as_bytes()[..5], &[REPORT_PER_LED, 0x25, 0x04, 0x01, 0x00]);

        // 49 LEDs an JRAINBOW2 wie am Geraet gelesen: eigene Pakete, schwache Kopplung
        let armed = ConfigPacket::direct_mode_arming(b650_edge(), [16, 49]);
        let onboard = MsiZone::Onboard.layout().offset;
        assert_eq!(armed.as_bytes()[onboard + 8], color_flags::PER_LED_BASIC_SYNC);

        let short = ConfigPacket::direct_mode_arming(b650_edge(), [16, 40]);
        assert_eq!(short.as_bytes()[onboard + 8], color_flags::PER_LED_FULL_SYNC);
    }

    #[test]
    fn b550_keeps_its_direct_mode_layout() {
        // Unveraendert gegenueber der Fassung vor den Boardprofilen
        assert_eq!(PerLedPacket::zone_start(b550(), MsiZone::Onboard), 0);
        assert_eq!(PerLedPacket::zone_start(b550(), MsiZone::JRgb1), 6);
        assert_eq!(PerLedPacket::zone_start(b550(), MsiZone::JRainbow1), 7);
        assert_eq!(PerLedPacket::zone_start(b550(), MsiZone::JRainbow2), 47);
    }

    #[test]
    fn b650_edge_layout_follows_openrgb() {
        // Kein Onboard, sechs Punkte an JPIPE1, zwei 12-Volt-Header
        let board = b650_edge();
        assert_eq!(PerLedPacket::zone_start(board, MsiZone::JPipe1), 0);
        assert_eq!(PerLedPacket::zone_capacity(board, MsiZone::JPipe1), 6);
        assert_eq!(PerLedPacket::zone_start(board, MsiZone::JRgb1), 6);
        assert_eq!(PerLedPacket::zone_start(board, MsiZone::JRgb2), 7);
        assert_eq!(PerLedPacket::zone_start(board, MsiZone::JRainbow1), 8);
        assert_eq!(PerLedPacket::zone_start(board, MsiZone::JRainbow2), 48);
    }

    #[test]
    fn b650_edge_zones_land_at_their_blocks() {
        let mut packet = ConfigPacket::blank(b650_edge());
        packet.set_zone_effect(MsiZone::JPipe1, MsiMode::Static, Rgb::new(1, 2, 3), Rgb::BLACK, 0.0, 1.0);
        packet.set_zone_effect(MsiZone::JRgb2, MsiMode::Static, Rgb::new(4, 5, 6), Rgb::BLACK, 0.0, 1.0);
        let bytes = packet.as_bytes();
        assert_eq!(&bytes[11..15], &[MsiMode::Static as u8, 1, 2, 3]);
        assert_eq!(&bytes[174..178], &[MsiMode::Static as u8, 4, 5, 6]);
        assert_eq!(bytes[184], 0, "das Flash-Byte bleibt null");
    }

    #[test]
    fn arming_switches_the_onboard_master_block_even_without_onboard_leds() {
        let packet = ConfigPacket::direct_mode_arming(b650_edge(), [16, 40]);
        assert!(packet.is_direct_mode());
        assert_eq!(packet.as_bytes()[184], 0);
    }

    #[test]
    fn packet_lengths_match_the_specification() {
        assert_eq!(ConfigPacket::blank(b550()).as_bytes().len(), 185);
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
        let mut packet = ConfigPacket::blank(b550());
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
        let mut packet = ConfigPacket::blank(b550());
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
        let mut packet = ConfigPacket::blank(b550());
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
        let mut packet = ConfigPacket::blank(b550());
        packet.set_zone_effect(MsiZone::JRainbow1, MsiMode::RainbowWave, Rgb::WHITE, Rgb::BLACK, 0.5, 1.0);
        assert_eq!(packet.as_bytes()[39] & color_flags::USE_CUSTOM_COLOR, 0);
    }

    #[test]
    fn strip_length_is_capped_at_the_firmware_limit() {
        let mut packet = ConfigPacket::blank(b550());
        packet.set_zone_led_count(MsiZone::JRainbow1, 5000);
        assert_eq!(packet.as_bytes()[41], 200);

        packet.set_zone_led_count(MsiZone::JRainbow2, 12);
        assert_eq!(packet.as_bytes()[52], 12);
    }

    #[test]
    fn save_flag_defaults_to_off() {
        let mut packet = ConfigPacket::blank(b550());
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
        packet.set_save(true);
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 1);
        packet.set_save(false);
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
    }

    #[test]
    fn arming_packet_marks_direct_mode_and_never_saves() {
        let packet = ConfigPacket::direct_mode_arming(b550(), [20, 20]);
        assert!(packet.is_direct_mode());
        assert_eq!(packet.as_bytes()[OFFSET_SAVE], 0);
        assert_eq!(packet.as_bytes()[MsiZone::Onboard.layout().offset + 8], color_flags::PER_LED_FULL_SYNC);
    }

    #[test]
    fn long_strips_switch_the_rainbow_zones_to_their_own_channel() {
        let short = ConfigPacket::direct_mode_arming(b550(), [40, 40]);
        assert_eq!(short.as_bytes()[31], MsiMode::Static as u8);
        assert_eq!(short.as_bytes()[41], SYNC_MODE_STRIP_LIMIT as u8);

        let long = ConfigPacket::direct_mode_arming(b550(), [60, 40]);
        assert_eq!(long.as_bytes()[31], MsiMode::Direct as u8);
        assert_eq!(long.as_bytes()[41], 200);
    }

    #[test]
    fn zones_do_not_overlap_in_the_per_led_packet() {
        let mut previous_end = 0;
        for zone in [MsiZone::Onboard, MsiZone::JRgb1, MsiZone::JRainbow1, MsiZone::JRainbow2] {
            let start = PerLedPacket::zone_start(b550(), zone);
            assert_eq!(start, previous_end, "Lücke oder Überlappung bei {}", zone.label());
            previous_end = start + PerLedPacket::zone_capacity(b550(), zone);
        }
        assert!(previous_end <= PER_LED_CAPACITY);
    }

    #[test]
    fn per_led_colors_land_at_their_zone_offset() {
        let mut packet = PerLedPacket::new();
        packet.set_zone_colors(b550(), MsiZone::JRainbow1, &[Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)]);

        let start = PER_LED_DATA_OFFSET + PerLedPacket::zone_start(b550(), MsiZone::JRainbow1) * 3;
        assert_eq!(&packet.as_bytes()[start..start + 6], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn per_led_ignores_colors_beyond_the_zone_capacity() {
        let mut packet = PerLedPacket::new();
        let overflow = vec![Rgb::WHITE; 100];
        packet.set_zone_colors(b550(), MsiZone::JRainbow1, &overflow);

        // Der erste Platz der Folgezone muss unberuehrt bleiben
        let next = PER_LED_DATA_OFFSET + PerLedPacket::zone_start(b550(), MsiZone::JRainbow2) * 3;
        assert_eq!(&packet.as_bytes()[next..next + 3], &[0, 0, 0]);
    }

    #[test]
    fn twinkle_has_no_firmware_equivalent() {
        assert_eq!(native_mode(EffectKind::Twinkle), None);
        assert_eq!(native_mode(EffectKind::Static), Some(MsiMode::Static));
        assert_eq!(native_mode(EffectKind::Off), Some(MsiMode::Disable));
    }
}
