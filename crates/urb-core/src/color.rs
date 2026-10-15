//! Farbtypen und Farbraum-Umrechnung.
//!
//! Die Oberflaeche arbeitet mit HSV, weil sich Farbraeder und Helligkeitsregler
//! damit natuerlicher bedienen lassen. Die Hardware will am Ende immer RGB.

use serde::{Deserialize, Serialize};

/// Eine Farbe mit 8 Bit pro Kanal, so wie sie auf dem Draht landet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0, 0, 0);
    pub const WHITE: Rgb = Rgb::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Liest `#rrggbb` oder `rrggbb`. Grossschreibung ist egal.
    pub fn from_hex(input: &str) -> Option<Self> {
        let hex = input.strip_prefix('#').unwrap_or(input);
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        Some(Self::new(
            (value >> 16) as u8,
            (value >> 8) as u8,
            value as u8,
        ))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Skaliert alle Kanaele linear. `factor` wird auf 0.0..=1.0 begrenzt.
    ///
    /// Wird fuer Geraete gebraucht, die keinen eigenen Helligkeitsregler haben:
    /// dort wird die Helligkeit in die Farbe hineingerechnet.
    pub fn scaled(self, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self::new(
            (self.r as f32 * f).round() as u8,
            (self.g as f32 * f).round() as u8,
            (self.b as f32 * f).round() as u8,
        )
    }

    /// Lineare Interpolation zwischen zwei Farben, `t` von 0.0 bis 1.0.
    ///
    /// Bewusst im RGB-Raum, nicht in HSV: fuer Uebergaenge zwischen zwei
    /// benachbarten Regenbogenstuetzstellen ist der Unterschied nicht sichtbar,
    /// und RGB vermeidet den Umweg ueber den Farbwinkel samt Wrap-around.
    pub fn lerp(self, other: Rgb, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self::new(mix(self.r, other.r), mix(self.g, other.g), mix(self.b, other.b))
    }
}

impl From<Hsv> for Rgb {
    fn from(hsv: Hsv) -> Self {
        hsv.to_rgb()
    }
}

/// Farbton, Saettigung, Hellwert. `hue` in Grad (0..360), Rest 0.0..=1.0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    pub const fn new(hue: f32, saturation: f32, value: f32) -> Self {
        Self { hue, saturation, value }
    }

    /// Vollgesaettigte, volle Farbe zu einem Winkel. Basis fuer Regenbogeneffekte.
    pub const fn from_hue(hue: f32) -> Self {
        Self::new(hue, 1.0, 1.0)
    }

    /// Zerlegt eine Farbe in Farbton, Saettigung und Hellwert.
    ///
    /// Gebraucht von Firmware, die Farben als Farbton und Saettigung annimmt
    /// und die Helligkeit getrennt fuehrt, etwa QMK. Bei Grau ist der Farbton
    /// bedeutungslos und wird als null gemeldet.
    pub fn from_rgb(color: Rgb) -> Self {
        let r = f32::from(color.r) / 255.0;
        let g = f32::from(color.g) / 255.0;
        let b = f32::from(color.b) / 255.0;
        let max = r.max(g).max(b);
        let delta = max - r.min(g).min(b);

        let hue = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        let saturation = if max == 0.0 { 0.0 } else { delta / max };

        Self::new(hue, saturation, max)
    }

    pub fn to_rgb(self) -> Rgb {
        let h = self.hue.rem_euclid(360.0);
        let s = self.saturation.clamp(0.0, 1.0);
        let v = self.value.clamp(0.0, 1.0);

        let chroma = v * s;
        let sector = h / 60.0;
        // Abstand zur naechsten Sechstel-Grenze, ergibt die Rampe der mittleren Komponente
        let intermediate = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
        let base = v - chroma;

        let (r, g, b) = match sector as u32 {
            0 => (chroma, intermediate, 0.0),
            1 => (intermediate, chroma, 0.0),
            2 => (0.0, chroma, intermediate),
            3 => (0.0, intermediate, chroma),
            4 => (intermediate, 0.0, chroma),
            _ => (chroma, 0.0, intermediate),
        };

        Rgb::new(
            ((r + base) * 255.0).round() as u8,
            ((g + base) * 255.0).round() as u8,
            ((b + base) * 255.0).round() as u8,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip_through_rgb() {
        for color in [Rgb::new(224, 27, 36), Rgb::new(255, 128, 0), Rgb::new(26, 95, 180), Rgb::new(0, 0, 0), Rgb::new(255, 255, 255)] {
            assert_eq!(Hsv::from_rgb(color).to_rgb(), color);
        }
        let orange = Hsv::from_rgb(Rgb::new(255, 128, 0));
        assert!((orange.hue - 30.1).abs() < 0.5);
        assert_eq!(orange.saturation, 1.0);
    }

    #[test]
    fn hex_roundtrip() {
        let color = Rgb::new(0x12, 0xab, 0xff);
        assert_eq!(Rgb::from_hex(&color.to_hex()), Some(color));
        assert_eq!(Rgb::from_hex("#FF0000"), Some(Rgb::new(255, 0, 0)));
        assert_eq!(Rgb::from_hex("xyzxyz"), None);
        assert_eq!(Rgb::from_hex("#fff"), None);
    }

    #[test]
    fn hsv_hits_the_primary_colors() {
        assert_eq!(Hsv::from_hue(0.0).to_rgb(), Rgb::new(255, 0, 0));
        assert_eq!(Hsv::from_hue(120.0).to_rgb(), Rgb::new(0, 255, 0));
        assert_eq!(Hsv::from_hue(240.0).to_rgb(), Rgb::new(0, 0, 255));
        // Negative und ueberlaufende Winkel muessen sauber umlaufen
        assert_eq!(Hsv::from_hue(-120.0).to_rgb(), Rgb::new(0, 0, 255));
        assert_eq!(Hsv::from_hue(480.0).to_rgb(), Rgb::new(0, 255, 0));
    }

    #[test]
    fn saturation_and_value_extremes() {
        assert_eq!(Hsv::new(200.0, 0.0, 1.0).to_rgb(), Rgb::WHITE);
        assert_eq!(Hsv::new(200.0, 1.0, 0.0).to_rgb(), Rgb::BLACK);
    }

    #[test]
    fn scaling_and_lerp_stay_in_range() {
        assert_eq!(Rgb::WHITE.scaled(0.5), Rgb::new(128, 128, 128));
        assert_eq!(Rgb::WHITE.scaled(2.0), Rgb::WHITE);
        assert_eq!(Rgb::WHITE.scaled(-1.0), Rgb::BLACK);
        assert_eq!(Rgb::BLACK.lerp(Rgb::WHITE, 1.0), Rgb::WHITE);
    }
}
