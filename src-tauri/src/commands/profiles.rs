//! Aufrufe rund um gespeicherte Profile.

use tauri::State;
use urb_core::Profile;

use crate::commands::error::CommandResult;
use crate::state::AppState;

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    Ok(state.store().list_profiles()?)
}

/// Laedt ein Profil und schreibt es sofort auf die Hardware.
#[tauri::command]
pub fn load_profile(state: State<'_, AppState>, name: String) -> CommandResult<Profile> {
    let profile = state.store().load_profile(&name)?;
    state.replace_working(profile.clone())?;

    // Beim naechsten Start soll dasselbe Profil wieder anliegen
    let mut settings = state.settings();
    settings.active_profile = Some(name);
    state.save_settings(settings)?;

    Ok(profile)
}

/// Speichert den aktuellen Zustand unter einem Namen.
#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    let mut profile = state.working_profile();
    profile.name = name.clone();
    state.store().save_profile(&profile)?;

    let mut settings = state.settings();
    settings.active_profile = Some(name);
    state.save_settings(settings)?;

    Ok(())
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    state.store().delete_profile(&name)?;

    // Zeigten die Einstellungen auf das geloeschte Profil, muss der Verweis weg
    let mut settings = state.settings();
    let mut changed = false;
    if settings.active_profile.as_deref() == Some(name.as_str()) {
        settings.active_profile = None;
        changed = true;
    }
    if settings.startup_profile.as_deref() == Some(name.as_str()) {
        settings.startup_profile = None;
        changed = true;
    }
    if changed {
        state.save_settings(settings)?;
    }

    Ok(())
}

#[tauri::command]
pub fn rename_profile(state: State<'_, AppState>, from: String, to: String) -> CommandResult<()> {
    state.store().rename_profile(&from, &to)?;

    let mut settings = state.settings();
    let mut changed = false;
    if settings.active_profile.as_deref() == Some(from.as_str()) {
        settings.active_profile = Some(to.clone());
        changed = true;
    }
    if settings.startup_profile.as_deref() == Some(from.as_str()) {
        settings.startup_profile = Some(to);
        changed = true;
    }
    if changed {
        state.save_settings(settings)?;
    }

    Ok(())
}
