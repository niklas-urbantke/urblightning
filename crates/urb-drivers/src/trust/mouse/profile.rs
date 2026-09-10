//! Der Profilblock der Maus, 512 Byte.
//!
//! Vollstaendig entschluesselt. Die Belegung stammt aus dem Serialisierer der
//! Herstellersoftware, die Herkunft steht in `docs/protokolle/trust-ybar.html`.
//!
//! # Warum der ganze Block hier liegt und nicht nur die Beleuchtung
//!
//! Die Maus gibt ihren Zustand nicht heraus. Die Herstellersoftware fragt sie
//! nie ab, sie fuehrt ihr Profil in einer eigenen Datei und schreibt immer den
//! vollstaendigen Block. Genauso muss es urblightning machen: es gibt keinen
//! Weg, nur die Beleuchtung zu aendern und den Rest stehen zu lassen.
//!
//! Daraus folgt, dass urblightning mit dem ersten Schreibvorgang die
//! Zustaendigkeit fuer DPI-Stufen und Tastenbelegung uebernimmt. Deshalb steht
//! hier der komplette Bauplan und nicht nur der Teil, der leuchtet.

use urb_core::Rgb;

use crate::trust::mouse::protocol::{ColorSource, LightingRecord, MouseEffect, PROFILE_LEN};

/// Anzahl DPI-Stufen, die das Geraet fuehrt.
pub const DPI_STAGES: usize = 8;
/// Anzahl Eintraege der Tastenbelegung.
pub const BUTTON_SLOTS: usize = 16;
/// Laenge eines Eintrags der Tastenbelegung.
pub const BUTTON_ENTRY_LEN: usize = 4;
/// Anzahl Farben der DPI-Anzeige.
pub const DPI_COLOR_SLOTS: usize = 16;

/// Profile, die das Geraet vorhaelt. Gueltige Kennungen sind 0 und 1.
pub const PROFILE_COUNT: u8 = 2;

/// Abfrageraten in der Reihenfolge ihrer Kennung.
pub const POLLING_RATES_HZ: [u16; 5] = [125, 250, 500, 1000, 2000];

/// Lage aller Felder im Block.
pub mod offsets {
    pub const POLLING_RATE: usize = 0x00;
    pub const ACTIVE_DPI_STAGE: usize = 0x05;
    pub const DPI_STAGE_COUNT: usize = 0x06;
    /// Bedeutung unbekannt. Die Herstellersoftware schreibt hier immer eine
    /// Zwei, deshalb wird der Wert unveraendert uebernommen.
    pub const UNKNOWN_0E: usize = 0x0E;
    pub const ACTIVE_EFFECT: usize = 0x0F;
    /// Beleuchtung je DPI-Stufe, acht Eintraege zu sechs Byte.
    pub const DPI_LIGHTS: usize = 0x10;
    /// Beleuchtung je Effekt, fuenf Eintraege zu sechs Byte.
    pub const EFFECT_LIGHTS: usize = 0x40;
    pub const DPI_X: usize = 0xA0;
    pub const DPI_X_RANGE: usize = 0xA8;
    pub const DPI_Y: usize = 0xB0;
    pub const DPI_Y_RANGE: usize = 0xB8;
    pub const BUTTONS: usize = 0xC0;
    /// Farbe der DPI-Anzeige, sechzehn Eintraege zu drei Byte.
    pub const DPI_COLORS: usize = 0x100;
}

/// Kennzeichen fuer die hohe DPI-Stufe.
///
/// Oberhalb von 4000 Punkten wechselt die Firmware den Massstab, und dieses
/// Kennzeichen sagt ihr, welcher gilt.
const DPI_HIGH_RANGE: u8 = 0x80;

/// Rechnet den gespeicherten Wert einer DPI-Stufe in die Bytes um, die auf den
/// Draht gehen.
///
/// Der gespeicherte Wert ist die Aufloesung geteilt durch vierzig, der Regler
/// laeuft von 5 bis 180. Auf dem Draht steht die Aufloesung dagegen geteilt
/// durch achtunddreissig, oberhalb von 4000 Punkten halbiert und mit gesetztem
/// Kennzeichen. Die krummen Teiler sind nicht erklaerbar, sie stammen so aus
/// der Herstellersoftware.
///
/// Gibt `(Wert, Kennzeichen)` zurueck. Eine unbenutzte Stufe liefert `(0, 0)`.
pub fn encode_dpi(stored: u8) -> (u8, u8) {
    const SCALE: f32 = 40.0;
    const DIVISOR: f32 = 38.0;
    const HIGH_THRESHOLD: u8 = 100;
    const HIGHEST_VALID: u8 = 200;

    if stored == 0 || stored > HIGHEST_VALID {
        return (0, 0);
    }

    let dots = stored as f32 * SCALE;
    if stored > HIGH_THRESHOLD {
        ((dots * 0.5 / DIVISOR + 0.5) as u8, DPI_HIGH_RANGE)
    } else {
        ((dots / DIVISOR + 0.5) as u8, 0)
    }
}

/// Die tatsaechliche Aufloesung einer Stufe, fuer die Anzeige.
pub fn dpi_of(stored: u8) -> u16 {
    stored as u16 * 40
}

/// Die Werte, die die Herstellersoftware beim Zuruecksetzen schreibt.
///
/// Sechs benutzte DPI-Stufen von 800 bis 7200 Punkten, tausend Abfragen je
/// Sekunde, die uebliche Tastenbelegung. Sie dienen als Ausgangszustand, weil
/// sich der tatsaechliche Zustand des Geraets nicht ermitteln laesst.
pub mod defaults {
    /// Gespeicherte Werte der acht DPI-Stufen, null bedeutet unbenutzt.
    pub const DPI_STAGES: [u8; 8] = [20, 40, 80, 100, 130, 180, 0, 0];
    /// Anzahl benutzter Stufen.
    pub const DPI_STAGE_COUNT: u8 = 6;
    /// Stufe, die nach dem Einschalten aktiv ist.
    pub const ACTIVE_DPI_STAGE: u8 = 1;
    /// Kennung der Abfragerate, entspricht tausend Abfragen je Sekunde.
    pub const POLLING_RATE: u8 = 3;
    /// Der Wert, den die Herstellersoftware an der unbekannten Stelle schreibt.
    pub const UNKNOWN_0E: u8 = 2;

    /// Farben der DPI-Anzeige, eine je Stufe.
    pub const DPI_COLORS: [(u8, u8, u8); 8] = [
        (0xFF, 0x00, 0x00),
        (0xFF, 0x40, 0x00),
        (0xFF, 0xFF, 0x00),
        (0x00, 0xFF, 0x00),
        (0x00, 0x00, 0xFF),
        (0xFF, 0x00, 0xFF),
        (0xFF, 0x00, 0xFF),
        (0x10, 0x55, 0xAA),
    ];

    /// Tastenbelegung, sechzehn Eintraege zu vier Byte.
    ///
    /// Aufbau eines Eintrags: Art, Zusatz, Kennzahl, Kennzeichen. Die ersten
    /// fuenf sind die gewoehnlichen Maustasten, danach folgen zwei
    /// DPI-Funktionen. Der Rest ist unbelegt.
    ///
    /// Die Werte sind aus der Vorgabetabelle der Herstellersoftware abgeleitet
    /// und nicht Byte fuer Byte an der Hardware bestaetigt.
    pub const BUTTONS: [[u8; 4]; 16] = [
        [0x01, 0x00, 0xF0, 0x00],
        [0x01, 0x00, 0xF1, 0x00],
        [0x01, 0x00, 0xF2, 0x00],
        [0x01, 0x00, 0xF3, 0x00],
        [0x01, 0x00, 0xF4, 0x00],
        [0x07, 0x00, 0x03, 0x00],
        [0x10, 0x00, 0x03, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x00, 0x00, 0x00, 0x00],
        [0x04, 0x00, 0x01, 0x00],
        [0x04, 0x00, 0x02, 0x00],
    ];
}

/// Der vollstaendige Profilblock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileBlock {
    bytes: [u8; PROFILE_LEN],
}

impl ProfileBlock {
    /// Ein Block mit den Vorgabewerten der Herstellersoftware.
    ///
    /// Ausgangspunkt fuer alles Weitere. Ein leerer Block waere kein gueltiges
    /// Profil: ohne DPI-Stufen und Tastenbelegung waere die Maus unbrauchbar.
    pub fn vendor_defaults() -> Self {
        let mut block = Self { bytes: [0_u8; PROFILE_LEN] };

        block.bytes[offsets::POLLING_RATE] = defaults::POLLING_RATE;
        block.bytes[0x01] = 0x80;
        block.bytes[0x02] = 0x80;
        block.bytes[offsets::ACTIVE_DPI_STAGE] = defaults::ACTIVE_DPI_STAGE;
        block.bytes[offsets::DPI_STAGE_COUNT] = defaults::DPI_STAGE_COUNT;
        block.bytes[0x07] = 0x03;
        block.bytes[0x0B] = 0x01;
        block.bytes[0x0C] = 0x64;
        block.bytes[0x0D] = 0x01;
        block.bytes[offsets::UNKNOWN_0E] = defaults::UNKNOWN_0E;

        block.apply_default_dpi();
        block.apply_default_lighting();
        block.apply_default_buttons();
        block
    }


    fn apply_default_dpi(&mut self) {
        for (stage, stored) in defaults::DPI_STAGES.iter().enumerate() {
            let (value, range) = encode_dpi(*stored);
            // X und Y sind auf dem Draht immer gleich. Die Herstellersoftware
            // fuehrt zwar getrennte Werte, sendet aber nur die von X.
            self.bytes[offsets::DPI_X + stage] = value;
            self.bytes[offsets::DPI_Y + stage] = value;
            self.bytes[offsets::DPI_X_RANGE + stage] = range;
            self.bytes[offsets::DPI_Y_RANGE + stage] = range;
        }

        for (stage, (r, g, b)) in defaults::DPI_COLORS.iter().enumerate() {
            let color = crate::trust::mouse::protocol::limit_blue(Rgb::new(*r, *g, *b));
            let start = offsets::DPI_COLORS + stage * 3;
            self.bytes[start] = color.r;
            self.bytes[start + 1] = color.g;
            self.bytes[start + 2] = color.b;
        }
    }

    fn apply_default_lighting(&mut self) {
        // Beleuchtung je DPI-Stufe: volle Helligkeit, mittleres Tempo, Blau
        for stage in 0..DPI_STAGES {
            let source = if stage == 2 { ColorSource::DpiStage } else { ColorSource::Custom };
            let start = offsets::DPI_LIGHTS + stage * 6;
            self.bytes[start..start + 6].copy_from_slice(
                &LightingRecord { source, brightness: 4, speed: 2, color: Rgb::new(0, 0, 255) }
                    .to_bytes(),
            );
        }

        for effect in MouseEffect::ALL {
            self.set_record(
                effect,
                LightingRecord {
                    source: ColorSource::DpiStage,
                    brightness: 4,
                    speed: 4,
                    color: Rgb::new(0, 0, 255),
                },
            );
        }

        self.set_active_effect(MouseEffect::Pulse);
    }

    fn apply_default_buttons(&mut self) {
        for (slot, entry) in defaults::BUTTONS.iter().enumerate() {
            let start = offsets::BUTTONS + slot * BUTTON_ENTRY_LEN;
            self.bytes[start..start + BUTTON_ENTRY_LEN].copy_from_slice(entry);
        }
    }

    /// Setzt den Effekt, der laufen soll.
    pub fn set_active_effect(&mut self, effect: MouseEffect) {
        self.bytes[offsets::ACTIVE_EFFECT] = effect as u8;
    }

    pub fn active_effect(&self) -> u8 {
        self.bytes[offsets::ACTIVE_EFFECT]
    }

    /// Traegt den Eintrag eines Effekts in die Tabelle ein.
    ///
    /// Zwei Eigenheiten der Herstellersoftware werden nachgebildet: der Eintrag
    /// fuer Aus bleibt vollstaendig null, und beim Verlaufseffekt wird die
    /// Farbherkunft fest gesetzt, unabhaengig von der Einstellung.
    pub fn set_record(&mut self, effect: MouseEffect, record: LightingRecord) {
        let start = offsets::EFFECT_LIGHTS + effect as usize * 6;

        let bytes = match effect {
            MouseEffect::Off => [0_u8; 6],
            MouseEffect::StreamBreathing => {
                LightingRecord { source: ColorSource::Stream, ..record }.to_bytes()
            }
            _ => record.to_bytes(),
        };

        self.bytes[start..start + 6].copy_from_slice(&bytes);
    }

    /// Setzt die Abfragerate ueber ihre Kennung, nicht ueber den Wert in Hertz.
    pub fn set_polling_rate(&mut self, index: u8) {
        let highest = (POLLING_RATES_HZ.len() - 1) as u8;
        self.bytes[offsets::POLLING_RATE] = index.min(highest);
    }

    pub fn polling_rate(&self) -> u8 {
        self.bytes[offsets::POLLING_RATE]
    }

    /// Legt die Aufloesung einer DPI-Stufe fest.
    ///
    /// `dots` wird auf den naechsten darstellbaren Wert gerundet, weil die
    /// Firmware nur Vielfache von vierzig kennt.
    pub fn set_dpi_stage(&mut self, stage: usize, dots: u16) {
        if stage >= DPI_STAGES {
            return;
        }

        let stored = ((dots as f32 / 40.0).round() as u16).min(180) as u8;
        let (value, range) = encode_dpi(stored);

        self.bytes[offsets::DPI_X + stage] = value;
        self.bytes[offsets::DPI_Y + stage] = value;
        self.bytes[offsets::DPI_X_RANGE + stage] = range;
        self.bytes[offsets::DPI_Y_RANGE + stage] = range;
    }

    pub fn as_bytes(&self) -> &[u8; PROFILE_LEN] {
        &self.bytes
    }

    /// Zerlegt den Block in die acht Pakete, die ueber den Ausgangsendpunkt gehen.
    pub fn chunks(&self) -> impl Iterator<Item = &[u8]> {
        self.bytes.chunks(crate::trust::mouse::protocol::CHUNK_LEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_encoding_matches_the_vendor_defaults() {
        // Die sechs Vorgabestufen mit ihren bekannten Bytes auf dem Draht
        assert_eq!(encode_dpi(20), (0x15, 0x00), "800 Punkte");
        assert_eq!(encode_dpi(40), (0x2A, 0x00), "1600 Punkte");
        assert_eq!(encode_dpi(80), (0x54, 0x00), "3200 Punkte");
        assert_eq!(encode_dpi(100), (0x69, 0x00), "4000 Punkte");
        assert_eq!(encode_dpi(130), (0x44, 0x80), "5200 Punkte");
        assert_eq!(encode_dpi(180), (0x5F, 0x80), "7200 Punkte");
    }

    #[test]
    fn unused_stages_encode_to_nothing() {
        assert_eq!(encode_dpi(0), (0, 0));
        assert_eq!(encode_dpi(201), (0, 0));
    }

    #[test]
    fn the_scale_changes_above_four_thousand_dots() {
        assert_eq!(encode_dpi(100).1, 0x00);
        assert_eq!(encode_dpi(101).1, DPI_HIGH_RANGE);
    }

    #[test]
    fn stored_values_map_to_readable_resolutions() {
        assert_eq!(dpi_of(20), 800);
        assert_eq!(dpi_of(180), 7200);
    }

    #[test]
    fn the_default_block_matches_the_vendor_bytes() {
        let block = ProfileBlock::vendor_defaults();
        let bytes = block.as_bytes();

        // Kopfbereich
        assert_eq!(&bytes[0x00..0x10], &[
            0x03, 0x80, 0x80, 0x00, 0x00, 0x01, 0x06, 0x03,
            0x00, 0x00, 0x00, 0x01, 0x64, 0x01, 0x02, 0x01,
        ]);

        // DPI-Werte und ihre Kennzeichen
        assert_eq!(&bytes[0xA0..0xA8], &[0x15, 0x2A, 0x54, 0x69, 0x44, 0x5F, 0x00, 0x00]);
        assert_eq!(&bytes[0xA8..0xB0], &[0, 0, 0, 0, 0x80, 0x80, 0, 0]);
        // X und Y sind gleich
        assert_eq!(&bytes[0xA0..0xA8], &bytes[0xB0..0xB8]);
        assert_eq!(&bytes[0xA8..0xB0], &bytes[0xB8..0xC0]);
    }

    #[test]
    fn the_off_effect_stays_empty_in_the_default_block() {
        let block = ProfileBlock::vendor_defaults();
        assert_eq!(&block.as_bytes()[0x40..0x46], &[0; 6]);
    }

    #[test]
    fn the_default_block_starts_on_pulse() {
        assert_eq!(ProfileBlock::vendor_defaults().active_effect(), MouseEffect::Pulse as u8);
    }

    #[test]
    fn violet_is_blue_limited_in_the_dpi_colours() {
        let block = ProfileBlock::vendor_defaults();
        // Die sechste Stufe ist Violett und wird gedaempft
        let start = offsets::DPI_COLORS + 5 * 3;
        assert_eq!(&block.as_bytes()[start..start + 3], &[0xFF, 0x00, 0x99]);
    }

    #[test]
    fn the_regions_the_vendor_leaves_alone_stay_empty() {
        let block = ProfileBlock::vendor_defaults();
        assert!(block.as_bytes()[0x5E..0xA0].iter().all(|byte| *byte == 0));
        assert!(block.as_bytes()[0x130..PROFILE_LEN].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn tables_do_not_overlap() {
        assert!(offsets::DPI_LIGHTS + DPI_STAGES * 6 <= offsets::EFFECT_LIGHTS);
        assert!(offsets::EFFECT_LIGHTS + 5 * 6 <= 0xA0);
        assert!(offsets::BUTTONS + BUTTON_SLOTS * BUTTON_ENTRY_LEN <= offsets::DPI_COLORS);
        assert!(offsets::DPI_COLORS + DPI_COLOR_SLOTS * 3 <= PROFILE_LEN);
    }

    #[test]
    fn setting_a_stage_writes_both_axes() {
        let mut block = ProfileBlock::vendor_defaults();
        block.set_dpi_stage(0, 1600);

        assert_eq!(block.as_bytes()[offsets::DPI_X], 0x2A);
        assert_eq!(block.as_bytes()[offsets::DPI_Y], 0x2A);
    }

    #[test]
    fn a_too_high_resolution_is_capped() {
        let mut block = ProfileBlock::vendor_defaults();
        block.set_dpi_stage(0, 60000);

        // Entspricht dem hoechsten Regelwert, also 7200 Punkten
        assert_eq!(block.as_bytes()[offsets::DPI_X], 0x5F);
    }

    #[test]
    fn the_block_splits_into_eight_packets() {
        let block = ProfileBlock::vendor_defaults();
        assert_eq!(block.chunks().count(), 8);
    }
}
