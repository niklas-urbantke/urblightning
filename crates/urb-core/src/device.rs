//! Beschreibung angeschlossener Geraete, ihrer Zonen und Faehigkeiten.
//!
//! Alles hier ist reine Beschreibung ohne Hardwarezugriff. Die Treiber in
//! `urb-drivers` fuellen diese Strukturen, die Oberflaeche liest sie.

use serde::{Deserialize, Serialize};

use crate::effect::EffectKind;

/// Stabile Kennung eines Geraets, z. B. `msi-mystic-light:1462:7c56:0`.
///
/// Die Kennung muss ueber Neustarts hinweg gleich bleiben, damit gespeicherte
/// Profile ihre Geraete wiederfinden. Sie setzt sich deshalb aus Treibername,
/// USB-Kennung und einem Index zusammen, nicht aus dem Geraetepfad.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeviceId(String);

impl DeviceId {
    pub fn new(driver: &str, vendor_id: u16, product_id: u16, index: usize) -> Self {
        Self(format!("{driver}:{vendor_id:04x}:{product_id:04x}:{index}"))
    }

    /// Fuer Geraete, die ueber die OpenRGB-Bruecke kommen und keine eigene
    /// USB-Kennung mitbringen.
    pub fn from_raw(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Geraeteklasse. Steuert vor allem Symbol und Sortierung in der Oberflaeche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Motherboard,
    Keyboard,
    Mouse,
    Memory,
    GraphicsCard,
    Cooler,
    LedStrip,
    Other,
}

/// Geometrie einer Zone. Bestimmt, welche Effekte raeumlich sinnvoll sind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneKind {
    /// Eine einzelne Farbe fuer die gesamte Zone, keine Adressierung einzelner LEDs.
    Single,
    /// Kette adressierbarer LEDs, z. B. ein ARGB-Streifen am JRAINBOW-Header.
    Linear,
    /// Raster, etwa das Tastenfeld einer Tastatur.
    Matrix { rows: usize, columns: usize },
}

/// Ein einzeln ansteuerbarer Beleuchtungsbereich eines Geraets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// Index innerhalb des Geraets, entspricht der Reihenfolge im Treiber.
    pub index: usize,
    pub name: String,
    pub kind: ZoneKind,
    /// Anzahl LEDs. Bei `Single` immer 1.
    pub led_count: usize,
    /// True bei ARGB-Headern: die Streifenlaenge kennt nur der Nutzer,
    /// die Hardware kann sie nicht melden.
    pub resizable: bool,
}

impl Zone {
    pub fn single(index: usize, name: impl Into<String>) -> Self {
        Self {
            index,
            name: name.into(),
            kind: ZoneKind::Single,
            led_count: 1,
            resizable: false,
        }
    }

    pub fn linear(index: usize, name: impl Into<String>, led_count: usize, resizable: bool) -> Self {
        Self {
            index,
            name: name.into(),
            kind: ZoneKind::Linear,
            led_count,
            resizable,
        }
    }

    pub fn matrix(index: usize, name: impl Into<String>, rows: usize, columns: usize) -> Self {
        Self {
            index,
            name: name.into(),
            kind: ZoneKind::Matrix { rows, columns },
            led_count: rows * columns,
            resizable: false,
        }
    }
}

/// Ein Effekt aus der eigenen Liste eines Geraets.
///
/// Manche Firmware kennt weit mehr Effekte als die allgemeine Auswahl von
/// urblightning, die Tastatur SGK50 S3 etwa sechsundvierzig. Statt sie alle
/// auf wenige allgemeine abzubilden, meldet der Treiber seine Liste, und die
/// Oberflaeche bietet sie zusaetzlich an.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceEffect {
    /// Nummer, unter der der Treiber den Effekt kennt.
    pub id: u16,
    pub label: String,
    /// Naechstliegender allgemeiner Effekt. Muss einer der Firmware-Effekte
    /// des Geraets sein, damit die Planung ihn der Firmware ueberlaesst.
    pub kind: EffectKind,
    /// Ob der Effekt die gewaehlte Farbe verwendet.
    pub uses_color: bool,
    /// Ob der Effekt das Tempo verwendet.
    pub uses_speed: bool,
    /// Ob dies der Eintrag ist, den der Treiber fuer `kind` verwendet.
    ///
    /// Ist ein Effekt nur allgemein gesetzt, etwa ueber den Schalter fuer
    /// alle Geraete, markiert die Oberflaeche diesen Eintrag.
    #[serde(default)]
    pub primary: bool,
}

impl DeviceEffect {
    pub fn new(id: u16, label: impl Into<String>, kind: EffectKind, uses_color: bool, uses_speed: bool) -> Self {
        Self { id, label: label.into(), kind, uses_color, uses_speed, primary: false }
    }

    /// Markiert den Eintrag als den, den der Treiber fuer seinen allgemeinen
    /// Effekt verwendet.
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
}

/// Was ein Geraet kann. Die Oberflaeche blendet danach Regler aus oder ein.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Ob urblightning das Geraet ueberhaupt ansteuern kann.
    ///
    /// Falsch bei Geraeten, die zwar erkannt werden, deren Beleuchtungsprotokoll
    /// aber nicht bekannt ist. Sie erscheinen trotzdem in der Uebersicht, damit
    /// klar ist, dass sie gesehen wurden, bekommen aber keine Befehle. Der
    /// Grund steht in [`DeviceInfo::note`].
    pub controllable: bool,
    /// Effekte, die die Firmware selbst rechnet. Laufen ohne laufende Anwendung weiter.
    pub hardware_effects: Vec<EffectKind>,
    /// Geraet nimmt einzelne Frames entgegen, die Effektmaschine kann darauf zeichnen.
    pub direct_mode: bool,
    /// Jede Zone kann eine eigene Farbe bekommen.
    pub per_zone_color: bool,
    /// Firmware hat einen eigenen Helligkeitsregler. Sonst wird die Helligkeit
    /// in die Farbwerte hineingerechnet.
    pub hardware_brightness: bool,
    /// Firmware hat einen eigenen Geschwindigkeitsregler.
    pub hardware_speed: bool,
    /// Einstellungen ueberleben einen Stromausfall, weil sie im Flash landen.
    pub persistent: bool,
    /// Jeder Schreibvorgang landet ohnehin im Dauerspeicher, einen fluechtigen
    /// Weg gibt es nicht. Ein eigenes Sichern waere dann sinnlos, die
    /// Oberflaeche bietet es nicht an. So bei beiden Maeusen.
    #[serde(default)]
    pub always_persistent: bool,
    /// Firmware-Effekte, die ihre Farben selbst erzeugen und die Auswahl
    /// uebergehen, obwohl der Effekt sonst Farben verwendet.
    ///
    /// Bei der Sharkoon-Maus laeuft das Lauflicht hinter der Welle durch alle
    /// Farben. Die Oberflaeche zeigt fuer solche Effekte keine Farbauswahl,
    /// statt Felder anzubieten, die nichts bewirken.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub self_colored_effects: Vec<EffectKind>,
    /// Eigene Effektliste des Geraets, zusaetzlich zur allgemeinen Auswahl.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub device_effects: Vec<DeviceEffect>,
    /// Kuerzester sinnvoller Abstand zwischen zwei Frames im Direktmodus.
    pub min_frame_interval_ms: u32,
    /// Feste Farbauswahl der Firmware, falls sie keine freien Farbwerte annimmt.
    ///
    /// Manche Geraete speichern zu einem Effekt nur einen Platz in einer
    /// eingebauten Farbliste. Eine frei gewaehlte Farbe wird dann auf den
    /// naechstgelegenen Eintrag gerundet. Die Oberflaeche zeigt in diesem Fall
    /// die verfuegbaren Farben an, statt eine Genauigkeit vorzutaeuschen, die
    /// das Geraet nicht hat. Im Direktmodus gilt die Einschraenkung nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware_palette: Option<Vec<crate::color::Rgb>>,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            controllable: true,
            hardware_effects: vec![EffectKind::Static],
            direct_mode: false,
            per_zone_color: true,
            hardware_brightness: false,
            hardware_speed: false,
            persistent: false,
            always_persistent: false,
            self_colored_effects: Vec::new(),
            device_effects: Vec::new(),
            min_frame_interval_ms: 33,
            firmware_palette: None,
        }
    }
}

/// Vollstaendige Beschreibung eines erkannten Geraets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    /// Anzeigename, z. B. "MSI MPG B550 Gaming Plus".
    pub name: String,
    pub vendor: String,
    pub kind: DeviceKind,
    /// Name des Treibers, der das Geraet bedient. Fuer Fehlersuche und Anzeige.
    pub driver: String,
    /// Woher das Geraet kommt, z. B. `hidraw` oder `openrgb`.
    pub transport: String,
    pub zones: Vec<Zone>,
    pub capabilities: Capabilities,
    /// Hinweis fuer die Oberflaeche, etwa warum ein Geraet nicht steuerbar ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Einstellungen jenseits der Beleuchtung, etwa DPI-Stufen einer Maus.
    ///
    /// Leer bei Geraeten, die nur leuchten. Die Oberflaeche baut daraus
    /// selbsttaetig Bedienelemente, ohne das Geraet zu kennen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<crate::setting::DeviceSetting>,
}

impl DeviceInfo {
    pub fn zone(&self, index: usize) -> Option<&Zone> {
        self.zones.iter().find(|zone| zone.index == index)
    }

    pub fn total_led_count(&self) -> usize {
        self.zones.iter().map(|zone| zone.led_count).sum()
    }

    /// Der Eintrag aus der eigenen Effektliste, falls es ihn gibt.
    pub fn device_effect(&self, id: u16) -> Option<&DeviceEffect> {
        self.capabilities.device_effects.iter().find(|effect| effect.id == id)
    }

    pub fn supports_hardware(&self, effect: EffectKind) -> bool {
        self.capabilities.hardware_effects.contains(&effect)
    }
}
