//! Der Start der Anwendung: Geraete suchen, Maschine starten, Profil anlegen.

use urb_config::{AppSettings, ConfigStore};
use urb_core::{DeviceId, EffectSettings, Profile, Result};
use urb_drivers::DeviceRegistry;
use urb_engine::EngineHandle;

use crate::state::{AppState, SCRATCH_PROFILE_NAME};

/// Baut den kompletten Anwendungszustand auf.
pub fn boot() -> Result<AppState> {
    let store = ConfigStore::discover()?;
    let settings = store.load_settings()?;

    // Gesucht wird nur, was der Nutzer angekreuzt hat. Beim allerersten Start
    // steht noch nichts in den Einstellungen, dann gilt wie frueher alles.
    let registry = DeviceRegistry::probe_selected(settings.model_selection())?;
    if registry.is_empty() {
        // Kein Grund abzubrechen: die Oberflaeche erklaert den Fall besser als
        // ein Programm, das wortlos nicht startet
        tracing::warn!("Kein Gerät gefunden. Fehlen die udev-Regeln oder die Auswahl?");
    }

    let reported = registry.current_effects();
    let engine = EngineHandle::start(registry, settings.frame_interval());
    let mut working = initial_profile(&store, &settings);
    adopt_reported(&mut working, reported);

    if settings.apply_on_start {
        if let Err(message) = engine.apply_profile(working.clone()) {
            tracing::warn!("Startprofil nicht angewendet: {message}");
        }
    }

    Ok(AppState::new(engine, store, settings, working))
}

/// Waehlt das Profil, mit dem die Anwendung startet.
///
/// Reihenfolge: das Startprofil aus den Einstellungen, sonst der zuletzt
/// verwendete Zustand, sonst ein leeres Profil.
///
/// Das leere Profil setzt nichts. Frueher stand hier ein Sammelprofil, das alle
/// Geraete blau schaltete, als sichtbare Rueckmeldung beim ersten Start. Da
/// Profile nur auf Anforderung gespeichert werden, galt es aber bei jedem
/// Start: der Schalter fuer alle Geraete stand immer an, und Geraete mit
/// Dauerspeicher wie die Maeuse bekamen jedes Mal einen Schreibvorgang und
/// verloren ihre eigene Einstellung.
fn initial_profile(store: &ConfigStore, settings: &AppSettings) -> Profile {
    if let Some(name) = &settings.startup_profile {
        match store.load_profile(name) {
            Ok(profile) => return profile,
            Err(err) => tracing::warn!("Startprofil {name} nicht ladbar: {err}"),
        }
    }

    match store.load_last_state() {
        Ok(Some(profile)) => profile,
        Ok(None) => Profile::new(SCRATCH_PROFILE_NAME),
        Err(err) => {
            tracing::warn!("Zuletzt verwendeter Zustand nicht lesbar: {err}");
            Profile::new(SCRATCH_PROFILE_NAME)
        }
    }
}

/// Uebernimmt, was die Geraete selbst ueber ihren Zustand verraten, fuer
/// Zonen, zu denen das Profil nichts sagt.
///
/// Ohne das zeigte die Oberflaeche dort eine Voreinstellung, waehrend das
/// Geraet etwas ganz anderes leuchtet. Angewendet wird dabei nichts Neues: das
/// Geraet hat diesen Zustand bereits. Ein Sammelprofil hat Vorrang und bleibt
/// unberuehrt, ebenso Geraete, die im Profil abgeschaltet sind.
fn adopt_reported(profile: &mut Profile, reported: Vec<(DeviceId, usize, EffectSettings)>) {
    if profile.global_effect.is_some() {
        return;
    }
    for (device, zone, effect) in reported {
        let disabled = profile.devices.get(&device).is_some_and(|entry| entry.disabled);
        if !disabled && profile.effect_for(&device, zone).is_none() {
            profile.set_effect(device, zone, effect);
        }
    }
}
