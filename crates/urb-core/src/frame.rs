//! Der Puffer, den die Effektmaschine fuellt und der Treiber wegschreibt.

use crate::color::Rgb;

/// Farbwerte fuer alle LEDs einer Zone, in der Reihenfolge der Kette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneFrame {
    pub zone_index: usize,
    pub leds: Vec<Rgb>,
}

impl ZoneFrame {
    pub fn new(zone_index: usize, led_count: usize) -> Self {
        Self {
            zone_index,
            leds: vec![Rgb::BLACK; led_count],
        }
    }

    /// Faerbt alle LEDs der Zone gleich ein.
    pub fn fill(&mut self, color: Rgb) {
        self.leds.fill(color);
    }

    pub fn len(&self) -> usize {
        self.leds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.leds.is_empty()
    }

    /// Mittelwert aller LEDs.
    ///
    /// Wird gebraucht, wenn ein raeumlicher Effekt auf einer Zone landet, die
    /// nur eine einzige Farbe darstellen kann: statt einfach die erste LED zu
    /// nehmen, ergibt der Durchschnitt ein Bild, das dem Effekt naeher kommt.
    pub fn average(&self) -> Rgb {
        if self.leds.is_empty() {
            return Rgb::BLACK;
        }
        let sum = self.leds.iter().fold((0u32, 0u32, 0u32), |acc, led| {
            (acc.0 + led.r as u32, acc.1 + led.g as u32, acc.2 + led.b as u32)
        });
        let count = self.leds.len() as u32;
        Rgb::new(
            (sum.0 / count) as u8,
            (sum.1 / count) as u8,
            (sum.2 / count) as u8,
        )
    }
}

/// Ein kompletter Zustand fuer ein Geraet, also alle seine Zonen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFrame {
    pub zones: Vec<ZoneFrame>,
}

impl DeviceFrame {
    pub fn new(zones: Vec<ZoneFrame>) -> Self {
        Self { zones }
    }

    pub fn zone(&self, zone_index: usize) -> Option<&ZoneFrame> {
        self.zones.iter().find(|zone| zone.zone_index == zone_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_of_red_and_blue_is_dark_purple() {
        let frame = ZoneFrame {
            zone_index: 0,
            leds: vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)],
        };
        assert_eq!(frame.average(), Rgb::new(127, 0, 127));
    }

    #[test]
    fn average_of_empty_frame_is_black() {
        assert_eq!(ZoneFrame::new(0, 0).average(), Rgb::BLACK);
    }
}
