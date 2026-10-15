//! Aufrufe, die unmittelbar die Beleuchtung veraendern.
//!
//! Alle wirken auf das Arbeitsprofil und schreiben sofort auf die Hardware.
//! Gespeichert wird dabei nichts: das passiert erst ueber die Profilaufrufe.

use tauri::State;
use urb_core::{DeviceId, EffectSettings, Profile};

use crate::commands::error::CommandResult;
use crate::state::AppState;

/// Der Zustand, den der Nutzer gerade eingestellt hat.
#[tauri::command]
pub fn get_working_profile(state: State<'_, AppState>) -> Profile {
    state.working_profile()
}

/// Setzt einen Effekt auf einer einzelnen Zone.
#[tauri::command]
pub fn set_zone_effect(
    state: State<'_, AppState>,
    device: DeviceId,
    zone_index: usize,
    effect: EffectSettings,
) -> CommandResult<()> {
    state.set_zone_effect(device, zone_index, effect)?;
    Ok(())
}

/// Setzt denselben Effekt auf allen Zonen aller Geraete.
#[tauri::command]
pub fn set_global_effect(state: State<'_, AppState>, effect: EffectSettings) -> CommandResult<()> {
    state.set_global_effect(Some(effect))?;
    Ok(())
}

/// Hebt die Sammelansicht auf und gibt die Zonen wieder einzeln frei.
///
/// Die zuvor eingestellten Einzeleffekte leben im Profil weiter und gelten
/// sofort wieder. Der globale Effekt hat sie nur ueberdeckt, nicht geloescht.
#[tauri::command]
pub fn clear_global_effect(state: State<'_, AppState>) -> CommandResult<()> {
    state.set_global_effect(None)?;
    Ok(())
}

/// Schaltet die gesamte Beleuchtung aus, ohne die Einstellungen zu verlieren,
/// und beim naechsten Aufruf wieder an.
#[tauri::command]
pub fn blackout(state: State<'_, AppState>) -> CommandResult<()> {
    state.toggle_blackout()?;
    Ok(())
}
