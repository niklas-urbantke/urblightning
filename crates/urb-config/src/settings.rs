//! Anwendungseinstellungen, die kein Profil sind.

use serde::{Deserialize, Serialize};
use urb_core::{ModelKey, ModelSelection};

/// Zugang zu einem laufenden OpenRGB-Server.
///
/// Die Bruecke ist optional. Sie holt Geraete ins Boot, fuer die urblightning
/// keinen eigenen Treiber mitbringt, etwa RGB-Speicherriegel ueber SMBus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenRgbBridgeSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

impl Default for OpenRgbBridgeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            host: "127.0.0.1".to_string(),
            port: 6742,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Profil, das zuletzt in der Kopfzeile gewaehlt oder gespeichert wurde.
    pub active_profile: Option<String>,
    /// Profil, das beim Start angewendet wird. Ohne Angabe gilt der zuletzt
    /// verwendete Zustand.
    ///
    /// Getrennt von `active_profile`: wer tagsueber ein Profil auswaehlt, will
    /// damit nicht zwangslaeufig festlegen, womit der Rechner morgens startet.
    pub startup_profile: Option<String>,
    /// Beim Start ueber den Autostart nur das Symbol in der Leiste zeigen,
    /// kein Fenster.
    pub start_hidden: bool,
    /// Beim Start das aktive Profil sofort auf die Hardware schreiben.
    pub apply_on_start: bool,
    /// Fenster schliessen legt die Anwendung nur ins Systemabschnitt der Leiste.
    pub minimize_to_tray: bool,
    /// Beim Beenden alle Geraete ausschalten, statt den letzten Zustand stehen zu lassen.
    pub blackout_on_exit: bool,
    /// Bildrate der Effektmaschine im Softwaremodus.
    pub frame_rate: u32,
    pub openrgb_bridge: OpenRgbBridgeSettings,
    /// Regelmaessig im Repository nach neuen Commits sehen.
    pub check_for_updates: bool,
    /// Branch, von dem aktualisiert wird. Ohne Angabe der ausgecheckte.
    pub update_branch: Option<String>,
    /// Die Geraete, die der Nutzer besitzt, als Schluessel aus dem Katalog.
    ///
    /// Ohne Angabe hat noch niemand ausgewaehlt. Dann wird wie frueher alles
    /// angesteuert, was gefunden wird, und die Oberflaeche bittet einmal um
    /// die Auswahl. Eine leere Liste heisst dagegen ausdruecklich: keines.
    pub selected_models: Option<Vec<String>>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            active_profile: None,
            startup_profile: None,
            start_hidden: true,
            apply_on_start: true,
            minimize_to_tray: true,
            blackout_on_exit: false,
            frame_rate: 30,
            openrgb_bridge: OpenRgbBridgeSettings::default(),
            check_for_updates: true,
            update_branch: None,
            selected_models: None,
        }
    }
}

impl AppSettings {
    /// Begrenzt die Bildrate auf einen Bereich, der die USB-Anbindung nicht ueberfaehrt.
    ///
    /// Ueber 60 Bilder je Sekunde bringt bei HID-Geraeten nichts mehr, weil die
    /// Firmware die Pakete ohnehin nicht schneller verarbeitet, erzeugt aber
    /// spuerbare Systemlast.
    pub fn normalized(mut self) -> Self {
        self.frame_rate = self.frame_rate.clamp(1, 60);
        self
    }

    pub fn frame_interval(&self) -> std::time::Duration {
        std::time::Duration::from_micros(1_000_000 / self.frame_rate.clamp(1, 60) as u64)
    }

    /// Die Auswahl, wie die Treiber sie brauchen.
    pub fn model_selection(&self) -> ModelSelection {
        match &self.selected_models {
            Some(keys) => ModelSelection::only(keys.iter().map(|key| ModelKey::from_raw(key.clone()))),
            None => ModelSelection::Everything,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rate_is_capped() {
        let settings = AppSettings { frame_rate: 500, ..Default::default() }.normalized();
        assert_eq!(settings.frame_rate, 60);

        let settings = AppSettings { frame_rate: 0, ..Default::default() }.normalized();
        assert_eq!(settings.frame_rate, 1);
    }

    #[test]
    fn without_a_choice_every_device_is_allowed() {
        let settings = AppSettings::default();
        assert!(!settings.model_selection().is_chosen());
        assert!(settings.model_selection().allows(&ModelKey::from_raw("egal")));
    }

    #[test]
    fn a_saved_choice_becomes_a_selection() {
        let settings = AppSettings {
            selected_models: Some(vec!["razer:1532:006c".to_string()]),
            ..Default::default()
        };
        let selection = settings.model_selection();

        assert!(selection.is_chosen());
        assert!(selection.allows(&ModelKey::from_raw("razer:1532:006c")));
        assert!(!selection.allows(&ModelKey::from_raw("trust:145f:030f")));
    }

    #[test]
    fn thirty_frames_are_about_thirtythree_milliseconds() {
        let settings = AppSettings { frame_rate: 30, ..Default::default() };
        assert_eq!(settings.frame_interval().as_millis(), 33);
    }
}
