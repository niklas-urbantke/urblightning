//! Aufrufe rund um die Geraete selbst.

use serde::Serialize;
use tauri::State;
use urb_core::{DeviceId, DeviceInfo, DeviceModel};

use crate::commands::error::CommandResult;
use crate::state::AppState;

/// Geraete samt den Fehlern des letzten Auftrags.
///
/// Beides kommt gemeinsam, weil die Oberflaeche sonst zwei Aufrufe machen
/// muesste, deren Ergebnisse auseinanderlaufen koennen.
#[derive(Debug, Serialize)]
pub struct DeviceOverview {
    pub devices: Vec<DeviceInfo>,
    pub failures: Vec<DeviceFailureView>,
}

#[derive(Debug, Serialize)]
pub struct DeviceFailureView {
    pub device: DeviceId,
    pub message: String,
}

#[tauri::command]
pub fn list_devices(state: State<'_, AppState>) -> DeviceOverview {
    let snapshot = state.snapshot();

    DeviceOverview {
        devices: snapshot.devices,
        failures: snapshot
            .failures
            .into_iter()
            .map(|failure| DeviceFailureView {
                device: failure.device,
                message: failure.message,
            })
            .collect(),
    }
}

/// Der Katalog, wie die Oberflaeche ihn zur Auswahl anbietet.
#[derive(Debug, Serialize)]
pub struct CatalogView {
    pub models: Vec<CatalogEntry>,
    /// Ob der Nutzer schon einmal ausgewaehlt hat. Solange nicht, bittet die
    /// Oberflaeche einmal darum.
    pub chosen: bool,
}

#[derive(Debug, Serialize)]
pub struct CatalogEntry {
    #[serde(flatten)]
    pub model: DeviceModel,
    /// Ob dieses Modell gerade angesteuert wird.
    pub selected: bool,
    /// Ob gerade ein Geraet dieses Modells geoeffnet ist.
    ///
    /// Nur eine Aussage ueber die angekreuzten Modelle: was nicht ausgewaehlt
    /// ist, wird gar nicht erst gesucht. Fehlt bei Modellen ohne USB-Kennung,
    /// etwa den Speicherriegeln: sie erscheinen als Zonen eines anderen
    /// Geraets und lassen sich so nicht wiederfinden.
    pub present: Option<bool>,
}

/// Alle Modelle, die urblightning kennt, mit dem Stand der Auswahl.
#[tauri::command]
pub fn list_models(state: State<'_, AppState>) -> CatalogView {
    let settings = state.settings();
    let selection = settings.model_selection();
    let open: Vec<String> = state
        .snapshot()
        .devices
        .iter()
        .map(|device| device.id.as_str().to_string())
        .collect();

    let models = urb_drivers::registry::catalog()
        .into_iter()
        .map(|model| {
            // Die Geraetekennung ist der Modellschluessel plus Index, ein
            // offenes Geraet beginnt also mit dem Schluessel
            let prefix = format!("{}:", model.key);
            let present = (!model.usb_ids.is_empty())
                .then(|| open.iter().any(|id| id.starts_with(&prefix)));
            CatalogEntry {
                selected: selection.allows(&model.key),
                present,
                model,
            }
        })
        .collect();

    CatalogView { models, chosen: selection.is_chosen() }
}

/// Legt fest, welche Geraete der Nutzer besitzt, und sucht sie neu.
#[tauri::command]
pub fn set_selected_models(state: State<'_, AppState>, keys: Vec<String>) -> CommandResult<()> {
    state.set_selected_models(keys)?;
    Ok(())
}

/// Stellt ein, wie viele LEDs an einem adressierbaren Anschluss haengen.
///
/// Die Hardware kann das nicht messen. Steht der Wert zu niedrig, bleibt ein
/// Teil des Streifens dunkel, steht er zu hoch, laeuft der Effekt ins Leere.
#[tauri::command]
pub fn set_zone_led_count(
    state: State<'_, AppState>,
    device: DeviceId,
    zone_index: usize,
    led_count: usize,
) -> CommandResult<()> {
    state.set_zone_led_count(device, zone_index, led_count)?;
    Ok(())
}

/// Aendert eine Geraeteeinstellung jenseits der Beleuchtung, etwa eine DPI-Stufe.
///
/// Der Schluessel stammt aus der Geraetebeschreibung. Der Treiber begrenzt den
/// Wert selbst auf das, was die Firmware darstellen kann.
#[tauri::command]
pub fn set_device_setting(
    state: State<'_, AppState>,
    device: DeviceId,
    key: String,
    value: i64,
) -> CommandResult<()> {
    state.set_device_setting(device, key, value)?;
    Ok(())
}

/// Schreibt die aktuellen Einstellungen dauerhaft in den Speicher des Geraets.
///
/// Nur auf ausdrueckliche Anweisung. Der Flash-Speicher vertraegt eine
/// begrenzte Zahl von Schreibvorgaengen, und beim Mainboard gibt es Berichte
/// ueber Geraete, die danach gar nicht mehr geleuchtet haben.
#[tauri::command]
pub fn persist_device(state: State<'_, AppState>, device: DeviceId) -> CommandResult<()> {
    state.persist_device(device)?;
    Ok(())
}
