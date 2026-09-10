//! Geraeteeinstellungen jenseits der Beleuchtung.
//!
//! Manche Geraete fuehren Werte, die mit Licht nichts zu tun haben, aber
//! trotzdem hier verwaltet werden muessen. Der Anlass ist die Maus: sie gibt
//! ihren Zustand nicht heraus und nimmt Aenderungen nur als vollstaendigen
//! Block entgegen. Wer ihre Beleuchtung aendern will, schreibt zwangslaeufig
//! auch ihre DPI-Stufen mit. Werden die nicht ebenfalls hier eingestellt,
//! gingen sie beim ersten Schreibvorgang verloren.
//!
//! Die Beschreibung ist bewusst allgemein gehalten und kennt keine
//! Geraetebesonderheiten. Ein Treiber sagt, welche Werte er hat und in welchen
//! Grenzen, die Oberflaeche baut daraus Bedienelemente. Ein neues Geraet mit
//! eigenen Einstellungen braucht damit weder in der Oberflaeche noch in der
//! Ablage eine Aenderung.

use serde::{Deserialize, Serialize};

/// Ein Wert zur Auswahl.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingOption {
    pub value: i64,
    pub label: String,
}

impl SettingOption {
    pub fn new(value: i64, label: impl Into<String>) -> Self {
        Self { value, label: label.into() }
    }
}

/// Welches Bedienelement zu einer Einstellung passt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingKind {
    /// Eine Zahl in Grenzen, etwa eine Aufloesung.
    Number {
        min: i64,
        max: i64,
        /// Schrittweite. Werte dazwischen kann das Geraet nicht darstellen.
        step: i64,
        /// Masseinheit fuer die Anzeige, etwa "dpi".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    /// Auswahl aus festen Werten.
    Choice { options: Vec<SettingOption> },
    /// An oder aus.
    Toggle,
}

/// Eine einzelne Einstellung eines Geraets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSetting {
    /// Kennung, mit der der Treiber die Einstellung wiedererkennt.
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Ueberschrift, unter der die Oberflaeche zusammengehoerige Einstellungen
    /// buendelt. Ohne Angabe stehen sie einzeln.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub kind: SettingKind,
    pub value: i64,
}

impl DeviceSetting {
    pub fn number(
        key: impl Into<String>,
        label: impl Into<String>,
        value: i64,
        min: i64,
        max: i64,
        step: i64,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            description: None,
            group: None,
            kind: SettingKind::Number { min, max, step, unit: None },
            value,
        }
    }

    pub fn choice(
        key: impl Into<String>,
        label: impl Into<String>,
        value: i64,
        options: Vec<SettingOption>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            description: None,
            group: None,
            kind: SettingKind::Choice { options },
            value,
        }
    }

    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        if let SettingKind::Number { unit: slot, .. } = &mut self.kind {
            *slot = Some(unit.into());
        }
        self
    }

    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Begrenzt einen Wert auf das, was die Einstellung zulaesst.
    ///
    /// Bei Zahlen wird auf die Schrittweite gerundet und in die Grenzen
    /// gebracht, bei einer Auswahl auf den naechstliegenden angebotenen Wert.
    /// Damit kann kein Wert an das Geraet gehen, den es nicht darstellen kann,
    /// auch nicht aus einer von Hand bearbeiteten Profildatei.
    pub fn clamp(&self, value: i64) -> i64 {
        match &self.kind {
            SettingKind::Number { min, max, step, .. } => {
                let bounded = value.clamp(*min, *max);
                if *step <= 1 {
                    return bounded;
                }
                // Auf das naechste Vielfache der Schrittweite runden, gerechnet
                // ab der Untergrenze und nicht ab null
                let offset = bounded - min;
                let rounded = ((offset + step / 2) / step) * step;
                (min + rounded).min(*max)
            }
            SettingKind::Choice { options } => options
                .iter()
                .min_by_key(|option| (option.value - value).abs())
                .map(|option| option.value)
                .unwrap_or(value),
            SettingKind::Toggle => i64::from(value != 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_within_their_bounds() {
        let setting = DeviceSetting::number("dpi", "Aufloesung", 800, 200, 7200, 40);

        assert_eq!(setting.clamp(100), 200);
        assert_eq!(setting.clamp(99999), 7200);
    }

    #[test]
    fn numbers_snap_to_the_step_the_device_can_show() {
        let setting = DeviceSetting::number("dpi", "Aufloesung", 800, 200, 7200, 40);

        assert_eq!(setting.clamp(810), 800);
        assert_eq!(setting.clamp(825), 840);
        assert_eq!(setting.clamp(840), 840);
    }

    #[test]
    fn snapping_is_measured_from_the_lower_bound() {
        // Untergrenze 5, Schrittweite 10: gueltig sind 5, 15, 25
        let setting = DeviceSetting::number("x", "X", 5, 5, 25, 10);

        assert_eq!(setting.clamp(5), 5);
        assert_eq!(setting.clamp(13), 15);
        assert_eq!(setting.clamp(21), 25);
    }

    #[test]
    fn a_step_of_one_leaves_the_value_alone() {
        let setting = DeviceSetting::number("x", "X", 1, 0, 10, 1);
        assert_eq!(setting.clamp(7), 7);
    }

    #[test]
    fn choices_fall_back_to_the_nearest_offered_value() {
        let setting = DeviceSetting::choice(
            "rate",
            "Abfragerate",
            1000,
            vec![
                SettingOption::new(125, "125 Hz"),
                SettingOption::new(500, "500 Hz"),
                SettingOption::new(1000, "1000 Hz"),
            ],
        );

        assert_eq!(setting.clamp(400), 500);
        assert_eq!(setting.clamp(0), 125);
        assert_eq!(setting.clamp(99999), 1000);
    }

    #[test]
    fn toggles_only_know_zero_and_one() {
        let setting = DeviceSetting {
            key: "x".into(),
            label: "X".into(),
            description: None,
            group: None,
            kind: SettingKind::Toggle,
            value: 0,
        };

        assert_eq!(setting.clamp(0), 0);
        assert_eq!(setting.clamp(1), 1);
        assert_eq!(setting.clamp(42), 1);
    }
}
