//! Aufrufe fuer die Aktualisierung aus dem Repository.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::error::{CommandError, CommandResult};
use crate::state::AppState;
use crate::update::{self, UpdateStatus};

/// Ereignis mit dem Ergebnis einer Suche, auch der selbsttaetigen.
pub const UPDATE_STATUS: &str = "update-status";
/// Ereignis je Schritt einer laufenden Aktualisierung.
pub const UPDATE_PROGRESS: &str = "update-progress";
/// Ereignis, wenn eine Aktualisierung gescheitert ist. Bei Erfolg startet die
/// Anwendung neu, dann gibt es kein Ereignis mehr.
pub const UPDATE_FAILED: &str = "update-failed";

/// Was die Oberflaeche ueber die Aktualisierung weiss.
#[derive(Debug, Serialize)]
pub struct UpdateView {
    pub status: Option<UpdateStatus>,
    pub running: bool,
    pub log: String,
}

#[tauri::command]
pub fn get_update_status(state: State<'_, AppState>) -> UpdateView {
    UpdateView {
        status: state.update_status(),
        running: state.is_updating(),
        log: state.update_log_path().display().to_string(),
    }
}

/// Sucht nach neuen Commits auf dem gewaehlten Branch.
///
/// `git fetch` braucht das Netz und kann dauern, deshalb ausserhalb des
/// Hauptfadens.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CommandResult<UpdateStatus> {
    tauri::async_runtime::spawn_blocking(move || check_and_store(&app))
        .await
        .map_err(|err| CommandError::text(err.to_string()))?
        .map_err(CommandError::text)
}

/// Startet die Aktualisierung im Hintergrund.
///
/// Kehrt sofort zurueck. Den Fortschritt melden Ereignisse, am Ende startet
/// die Anwendung neu.
#[tauri::command]
pub fn install_update(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    if !state.begin_update() {
        return Err(CommandError::text("Die Aktualisierung läuft bereits"));
    }
    let target = state.settings().update_branch;

    let spawned = std::thread::Builder::new()
        .name("urblightning-update".to_string())
        .spawn(move || {
            let state = app.state::<AppState>();
            let log = state.update_log_path();
            let result = update::install(target.as_deref(), &log, |progress| {
                tracing::info!("Aktualisierung {}/{}: {}", progress.step, progress.steps, progress.text);
                let _ = app.emit(UPDATE_PROGRESS, progress);
            })
            .and_then(|()| update::relaunch_after_exit());

            match result {
                Ok(()) => {
                    tracing::info!("Aktualisierung installiert, starte neu");
                    // Geordnet beenden, damit die Geraete freigegeben werden
                    app.exit(0);
                }
                Err(message) => {
                    tracing::warn!("Aktualisierung gescheitert: {message}");
                    state.end_update();
                    let _ = app.emit(UPDATE_FAILED, message);
                }
            }
        });

    if let Err(err) = spawned {
        state.end_update();
        return Err(CommandError::text(format!("Aktualisierung nicht startbar: {err}")));
    }
    Ok(())
}

/// Sucht, merkt sich das Ergebnis und meldet es der Oberflaeche.
pub fn check_and_store(app: &AppHandle) -> Result<UpdateStatus, String> {
    let state = app.state::<AppState>();
    let target = state.settings().update_branch;
    let status = update::check(target.as_deref())?;
    state.set_update_status(status.clone());
    let _ = app.emit(UPDATE_STATUS, status.clone());
    Ok(status)
}
