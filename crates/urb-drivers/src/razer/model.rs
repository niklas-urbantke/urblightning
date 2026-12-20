//! Welche Razer-Modelle dieser Treiber kennt und wie sie bestueckt sind.
//!
//! Razer baut viele Geraete auf dasselbe Protokoll, unterscheidet sich aber je
//! Modell in drei Punkten: der Transaktionskennung, der Zahl der
//! Leuchtstellen und deren Reihenfolge im selbst gerechneten Bild. Alles drei
//! steht deshalb hier als Tabelle und nicht verteilt im Treiber.
//!
//! Eingetragen wird ein Modell nur, wenn beide Quellen es gleichlautend
//! beschreiben. Eine USB-Kennung allein reicht nicht: Razer verwendet fuer
//! verkabelte und kabellose Ausfuehrungen desselben Geraets verschiedene
//! Kennungen mit verschiedenen Bestueckungen.

use urb_core::{DeviceKind, ZoneKind};

/// Eine Zone, wie die Firmware sie fuehrt.
pub struct ZoneLayout {
    pub name: &'static str,
    pub kind: ZoneKind,
    pub led_count: usize,
    /// Kennung, mit der ein Effekt genau diese Zone trifft.
    ///
    /// Die Werte stammen aus OpenRazer (`razercommon.h`): Mausrad `0x01`,
    /// Logo `0x04`, rechte Flanke `0x10`, linke Flanke `0x11`.
    pub led_id: u8,
    /// Erste Spalte dieser Zone im Bild der Firmware.
    pub first_column: usize,
}

/// Ein Modell mit allem, was der Treiber darueber wissen muss.
pub struct RazerModel {
    pub product_id: u16,
    pub name: &'static str,
    pub kind: DeviceKind,
    /// Kennung, mit der dieses Modell seine Berichte quittiert.
    pub transaction_id: u8,
    /// Breite des Bildes, das die Firmware annimmt.
    pub columns: usize,
    pub zones: &'static [ZoneLayout],
    pub note: &'static str,
}

impl RazerModel {
    /// Gesamtzahl der Leuchtstellen.
    pub fn led_count(&self) -> usize {
        self.zones.iter().map(|zone| zone.led_count).sum()
    }
}

/// Mamba Elite, die verkabelte Maus mit zwanzig Leuchtstellen.
///
/// Die Reihenfolge im Bild ist in OpenRGB als Zonenfolge hinterlegt: zuerst
/// das Mausrad, dann das Logo, dann die neun Punkte der linken und die neun
/// der rechten Flanke. Genau diese Anordnung ergibt Razers eigenen Regenbogen,
/// der ueber beide Flanken laeuft.
static MAMBA_ELITE_ZONES: &[ZoneLayout] = &[
    ZoneLayout { name: "Mausrad", kind: ZoneKind::Single, led_count: 1, led_id: 0x01, first_column: 0 },
    ZoneLayout { name: "Logo", kind: ZoneKind::Single, led_count: 1, led_id: 0x04, first_column: 1 },
    ZoneLayout { name: "Linke Flanke", kind: ZoneKind::Linear, led_count: 9, led_id: 0x11, first_column: 2 },
    ZoneLayout { name: "Rechte Flanke", kind: ZoneKind::Linear, led_count: 9, led_id: 0x10, first_column: 11 },
];

pub static MAMBA_ELITE: RazerModel = RazerModel {
    product_id: crate::razer::PRODUCT_MAMBA_ELITE,
    name: "Razer Mamba Elite",
    kind: DeviceKind::Mouse,
    transaction_id: 0x1F,
    columns: 20,
    zones: MAMBA_ELITE_ZONES,
    note: "Die Beleuchtung wird flüchtig gesetzt und überlebt das Aus- und Einstecken nicht. \
           „In das Gerät schreiben“ legt sie dauerhaft ab. DPI-Stufen und Tastenbelegung \
           bleiben unberührt, so wie Synapse sie hinterlassen hat.",
};

/// Alle Modelle, die dieser Treiber bedient.
pub static MODELS: &[&RazerModel] = &[&MAMBA_ELITE];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zones_fill_the_frame_without_gaps() {
        for model in MODELS {
            let mut column = 0;
            for zone in model.zones {
                assert_eq!(zone.first_column, column, "{} hat eine Lücke im Bild", model.name);
                column += zone.led_count;
            }
            assert_eq!(column, model.columns, "{} füllt sein Bild nicht aus", model.name);
        }
    }

    #[test]
    fn the_mamba_elite_has_twenty_lights() {
        assert_eq!(MAMBA_ELITE.led_count(), 20);
        assert_eq!(MAMBA_ELITE.zones.len(), 4);
    }

    #[test]
    fn every_zone_has_its_own_light_id() {
        for model in MODELS {
            let mut ids: Vec<u8> = model.zones.iter().map(|zone| zone.led_id).collect();
            ids.sort_unstable();
            let count = ids.len();
            ids.dedup();
            assert_eq!(ids.len(), count, "{} vergibt eine Kennung doppelt", model.name);
        }
    }
}
