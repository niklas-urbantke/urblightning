//! Effektbeschreibung: was leuchten soll, unabhaengig davon, wer es rechnet.
//!
//! Dieselbe `EffectSettings` kann entweder an die Firmware durchgereicht werden
//! (wenn das Geraet den Effekt selbst kann) oder von der Effektmaschine in
//! einzelne Frames uebersetzt werden. Die Entscheidung faellt der Treiber.

use serde::{Deserialize, Serialize};

use crate::color::Rgb;

/// Die Effektarten, die urblightning kennt.
///
/// Bewusst eine kleine, geraeteunabhaengige Auswahl. Herstellerspezifische
/// Spielereien werden auf den naechstliegenden Eintrag abgebildet, statt die
/// Liste ins Unuebersichtliche wachsen zu lassen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    /// Beleuchtung aus.
    Off,
    /// Eine feste Farbe.
    Static,
    /// Eine Farbe, die gleichmaessig auf- und abblendet.
    Breathing,
    /// Ganze Zone wechselt gemeinsam durch den Farbkreis.
    ColorCycle,
    /// Atmen, mit jedem Atemzug in einer anderen Farbe.
    ///
    /// Einer der vier Modi, die die Taste an der Sharkoon-Maus durchschaltet.
    /// Ohne ihn blieb die Oberflaeche dort beim vorigen Effekt stehen.
    ColorBreathing,
    /// Farbkreis raeumlich ueber die LEDs verteilt, wandert.
    Rainbow,
    /// Farbkreis raeumlich ueber die LEDs verteilt, steht still.
    ///
    /// Derselbe Anblick wie `Rainbow` in einem einzigen Augenblick, nur ohne
    /// Bewegung. Keine Firmware dieses Projekts kennt ihn, er wird immer
    /// gerechnet &ndash; aber nur ein einziges Mal, weil sich nichts aendert.
    RainbowStill,
    /// Farbverlauf zwischen den gewaehlten Farben, wandert.
    Wave,
    /// Harte Blitze in der gewaehlten Farbe.
    Flash,
    /// Einzelne LEDs glimmen zufaellig auf.
    Twinkle,
}

impl EffectKind {
    /// Alle Effekte in der Reihenfolge, in der die Oberflaeche sie anbietet.
    pub const ALL: [EffectKind; 10] = [
        EffectKind::Off,
        EffectKind::Static,
        EffectKind::Breathing,
        EffectKind::ColorCycle,
        EffectKind::ColorBreathing,
        // Welle vor Regenbogen, in derselben Reihenfolge, in der die Taste der
        // Sharkoon-Maus ihre Modi durchschaltet
        EffectKind::Wave,
        EffectKind::Rainbow,
        EffectKind::RainbowStill,
        EffectKind::Flash,
        EffectKind::Twinkle,
    ];

    /// Anzahl Farben, die der Effekt sinnvoll verwertet.
    ///
    /// `Rainbow`, `ColorCycle` und `ColorBreathing` durchlaufen den kompletten
    /// Farbkreis und ignorieren die Farbauswahl deshalb vollstaendig.
    pub fn color_slots(self) -> usize {
        match self {
            EffectKind::Off
            | EffectKind::ColorCycle
            | EffectKind::ColorBreathing
            | EffectKind::Rainbow
            | EffectKind::RainbowStill => 0,
            EffectKind::Static | EffectKind::Breathing | EffectKind::Flash | EffectKind::Twinkle => 1,
            EffectKind::Wave => 2,
        }
    }

    /// Ob der Effekt sich ueber die Zeit veraendert. Statische Effekte muessen
    /// im Softwaremodus nur einmal geschrieben werden.
    pub fn is_animated(self) -> bool {
        !matches!(self, EffectKind::Off | EffectKind::Static | EffectKind::RainbowStill)
    }

    /// Ob der Effekt einzelne LEDs unterschiedlich faerbt. Auf einer
    /// `Single`-Zone sehen solche Effekte gleich aus wie ihre einfarbige Variante.
    pub fn is_spatial(self) -> bool {
        matches!(
            self,
            EffectKind::Rainbow | EffectKind::RainbowStill | EffectKind::Wave | EffectKind::Twinkle
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            EffectKind::Off => "Aus",
            EffectKind::Static => "Statisch",
            EffectKind::Breathing => "Atmen",
            EffectKind::ColorCycle => "Farbwechsel",
            EffectKind::ColorBreathing => "Farbatmen",
            EffectKind::Rainbow => "Regenbogen",
            EffectKind::RainbowStill => "Regenbogen stehend",
            EffectKind::Wave => "Welle",
            EffectKind::Flash => "Blitz",
            EffectKind::Twinkle => "Funkeln",
        }
    }
}

/// Laufrichtung raeumlicher Effekte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Forward,
    Backward,
}

impl Direction {
    pub fn sign(self) -> f32 {
        match self {
            Direction::Forward => 1.0,
            Direction::Backward => -1.0,
        }
    }
}

/// Ein vollstaendig eingestellter Effekt fuer genau eine Zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectSettings {
    pub kind: EffectKind,
    /// Farbpalette. Mehr Eintraege als `kind.color_slots()` sind erlaubt und
    /// werden ignoriert, damit ein Effektwechsel die Auswahl nicht wegwirft.
    pub colors: Vec<Rgb>,
    /// Geschwindigkeit von 0.0 (sehr langsam) bis 1.0 (sehr schnell).
    pub speed: f32,
    /// Helligkeit von 0.0 bis 1.0.
    pub brightness: f32,
    pub direction: Direction,
    /// Ein Effekt aus der eigenen Liste des Geraets, siehe
    /// `Capabilities::device_effects`.
    ///
    /// Ohne Angabe gilt `kind`. Mit Angabe beschreibt `kind` nur den
    /// naechstliegenden allgemeinen Effekt, fuer Geraete, die den eigenen
    /// nicht kennen, und fuer die Regler der Oberflaeche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_effect: Option<u16>,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            kind: EffectKind::Static,
            colors: vec![Rgb::new(0, 120, 255)],
            speed: 0.5,
            brightness: 1.0,
            direction: Direction::Forward,
            device_effect: None,
        }
    }
}

impl EffectSettings {
    pub fn off() -> Self {
        Self {
            kind: EffectKind::Off,
            ..Default::default()
        }
    }

    pub fn solid(color: Rgb) -> Self {
        Self {
            kind: EffectKind::Static,
            colors: vec![color],
            ..Default::default()
        }
    }

    /// Farbe an Position `slot`, mit Weiss als Rueckfallwert.
    ///
    /// Der Rueckfall verhindert, dass ein Effekt schwarz bleibt, weil die
    /// Palette aus einem aelteren Profil zu kurz ist.
    pub fn color(&self, slot: usize) -> Rgb {
        self.colors.get(slot).copied().unwrap_or(Rgb::WHITE)
    }

    /// Begrenzt alle Regler auf ihren gueltigen Bereich und fuellt die Palette
    /// auf die vom Effekt benoetigte Laenge auf.
    ///
    /// Wird beim Laden von Profildateien gebraucht, die von Hand oder von einer
    /// aelteren Version geschrieben wurden.
    pub fn normalized(mut self) -> Self {
        self.speed = self.speed.clamp(0.0, 1.0);
        self.brightness = self.brightness.clamp(0.0, 1.0);
        while self.colors.len() < self.kind.color_slots() {
            self.colors.push(Rgb::WHITE);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_clamps_and_pads() {
        let settings = EffectSettings {
            kind: EffectKind::Wave,
            colors: vec![Rgb::new(1, 2, 3)],
            speed: 4.0,
            brightness: -1.0,
            direction: Direction::Forward,
            device_effect: None,
        }
        .normalized();

        assert_eq!(settings.speed, 1.0);
        assert_eq!(settings.brightness, 0.0);
        assert_eq!(settings.colors.len(), 2);
        assert_eq!(settings.color(0), Rgb::new(1, 2, 3));
        assert_eq!(settings.color(1), Rgb::WHITE);
    }

    #[test]
    fn missing_colors_fall_back_to_white() {
        assert_eq!(EffectSettings { colors: vec![], ..Default::default() }.color(0), Rgb::WHITE);
    }
}
