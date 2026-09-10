//! Der Start der Anwendung: Geraete suchen, Maschine starten, Profil anlegen.

use urb_config::{AppSettings, ConfigStore};
use urb_core::{EffectSettings, Profile, Result, Rgb};
use urb_drivers::DeviceRegistry;
use urb_engine::EngineHandle;

use crate::state::{AppState, SCRATCH_PROFILE_NAME};

/// Farbe, mit der urblightning beim allerersten Start leuchtet.
///
/// Ein sichtbares Ergebnis ohne Zutun ist die schnellste Rueckmeldung, dass
/// die Einrichtung geklappt hat. Waere die Voreinstellung dunkel, liesse sich
/// ein funktionierender Aufbau nicht von einem kaputten unterscheiden.
const FIRST_RUN_COLOR: Rgb = Rgb::new(0, 120, 255);

/// Baut den kompletten Anwendungszustand auf.
pub fn boot() -> Result<AppState> {
    let store = ConfigStore::discover()?;
    let settings = store.load_settings()?;

    let registry = DeviceRegistry::probe()?;
    if registry.is_empty() {
        // Kein Grund abzubrechen: die Oberflaeche erklaert den Fall besser als
        // ein Programm, das wortlos nicht startet
        tracing::warn!("Kein Geraet gefunden. Fehlen die udev-Regeln?");
    }

    let engine = EngineHandle::start(registry, settings.frame_interval());
    let working = initial_profile(&store, &settings);

    if settings.apply_on_start {
        if let Err(message) = engine.apply_profile(working.clone()) {
            tracing::warn!("Startprofil nicht angewendet: {message}");
        }
    }

    Ok(AppState::new(engine, store, settings, working))
}

/// Waehlt das Profil, mit dem die Anwendung startet.
///
/// Reihenfolge: das zuletzt gewaehlte Profil, sonst der zuletzt verwendete
/// Zustand, sonst eine schlichte Voreinstellung.
fn initial_profile(store: &ConfigStore, settings: &AppSettings) -> Profile {
    if let Some(name) = &settings.active_profile {
        match store.load_profile(name) {
            Ok(profile) => return profile,
            Err(err) => tracing::warn!("Profil {name} nicht ladbar: {err}"),
        }
    }

    store
        .load_profile(SCRATCH_PROFILE_NAME)
        .unwrap_or_else(|_| Profile::synced(SCRATCH_PROFILE_NAME, EffectSettings::solid(FIRST_RUN_COLOR)))
}
