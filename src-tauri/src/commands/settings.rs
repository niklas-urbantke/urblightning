//! Aufrufe fuer die Anwendungseinstellungen.

use tauri::State;
use urb_config::AppSettings;

use crate::commands::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings()
}

/// Speichert die Einstellungen.
///
/// Die Bildrate wirkt erst nach einem Neustart der Anwendung: sie wird beim
/// Start der Effektmaschine festgelegt und laesst sich im laufenden Betrieb
/// nicht sinnvoll aendern, ohne alle Effekte neu anzusetzen.
#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> CommandResult<()> {
    state.save_settings(settings)?;
    Ok(())
}

/// Wo die Anwendung ihre Dateien ablegt. Fuer die Fehlersuche.
#[tauri::command]
pub fn config_directory(state: State<'_, AppState>) -> String {
    state.store().paths().root().display().to_string()
}

/// Ob die Anwendung mit der Anmeldung startet.
#[tauri::command]
pub fn get_autostart(state: State<'_, AppState>) -> bool {
    state.autostart_enabled()
}

/// Schaltet den Start mit der Anmeldung ein oder aus.
#[tauri::command]
pub fn set_autostart(state: State<'_, AppState>, enabled: bool) -> CommandResult<()> {
    state.set_autostart(enabled)?;
    Ok(())
}
