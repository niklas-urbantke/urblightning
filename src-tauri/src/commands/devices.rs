//! Aufrufe rund um die Geraete selbst.

use serde::Serialize;
use tauri::State;
use urb_core::{DeviceId, DeviceInfo};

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
