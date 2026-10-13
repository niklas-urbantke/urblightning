//! Der geteilte Zustand der Anwendung.
//!
//! Zentral ist das Arbeitsprofil: der Zustand, den der Nutzer gerade
//! einstellt. Es ist bewusst getrennt von den gespeicherten Profilen. Wer an
//! einem Regler dreht, will das Ergebnis sofort auf der Hardware sehen, aber
//! nicht bei jeder Bewegung eine Datei ueberschreiben.

use parking_lot::Mutex;
use urb_config::{AppSettings, ConfigStore};
use urb_core::{DeviceId, EffectSettings, Error, Profile, Result};
use urb_engine::{EngineCommand, EngineHandle, EngineSnapshot};

/// Name, unter dem der zuletzt eingestellte Zustand liegt, wenn der Nutzer ihn
/// nicht selbst benannt hat.
pub const SCRATCH_PROFILE_NAME: &str = "Zuletzt verwendet";

pub struct AppState {
    engine: EngineHandle,
    store: ConfigStore,
    working: Mutex<Profile>,
    settings: Mutex<AppSettings>,
}

impl AppState {
    pub fn new(engine: EngineHandle, store: ConfigStore, settings: AppSettings, working: Profile) -> Self {
        Self {
            engine,
            store,
            working: Mutex::new(working),
            settings: Mutex::new(settings),
        }
    }

    /// Gibt alle Geraete frei. Wird beim Beenden gerufen, auf jedem Weg.
    pub fn shutdown(&self) {
        self.engine.shutdown();
    }

    pub fn store(&self) -> &ConfigStore {
        &self.store
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        self.engine.snapshot()
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().clone()
    }

    pub fn working_profile(&self) -> Profile {
        self.working.lock().clone()
    }

    pub fn save_settings(&self, settings: AppSettings) -> Result<()> {
        let normalized = settings.normalized();
        self.store.save_settings(&normalized)?;
        *self.settings.lock() = normalized;
        Ok(())
    }

    /// Uebernimmt am Geraet selbst umgestellte Effekte in das Arbeitsprofil.
    ///
    /// Geschrieben wird dabei nichts, das Geraet zeigt den Zustand ja bereits.
    /// Steht der Schalter fuer alle Geraete, bleibt das Profil unberuehrt: dort
    /// gilt ein gemeinsamer Effekt, den eine einzelne Maus nicht umstellen soll.
    ///
    /// Gibt zurueck, ob sich das Arbeitsprofil geaendert hat.
    pub fn absorb_external_changes(&self) -> bool {
        let changes = self.engine.take_external_changes();
        if changes.is_empty() {
            return false;
        }
        let mut working = self.working.lock();
        if working.global_effect.is_some() {
            return false;
        }
        for (device, zone, effect) in changes {
            working.set_effect(device, zone, effect);
        }
        true
    }

    /// Ersetzt das Arbeitsprofil und schreibt es auf die Hardware.
    pub fn replace_working(&self, profile: Profile) -> Result<()> {
        let normalized = profile.normalized();
        *self.working.lock() = normalized.clone();
        self.apply(normalized)
    }

    /// Aendert das Arbeitsprofil ueber eine Funktion und wendet es an.
    ///
    /// Die Sperre wird vor dem Anwenden wieder freigegeben, weil das Schreiben
    /// auf die Hardware ueber eine Warteschlange laeuft und blockieren kann.
    /// Waere die Sperre dabei gehalten, wuerde die Oberflaeche stehen bleiben.
    pub fn update_working<F>(&self, change: F) -> Result<()>
    where
        F: FnOnce(&mut Profile),
    {
        let updated = {
            let mut working = self.working.lock();
            change(&mut working);
            working.clone()
        };
        self.apply(updated)
    }

    /// Setzt einen Effekt auf einer Zone.
    pub fn set_zone_effect(&self, device: DeviceId, zone_index: usize, effect: EffectSettings) -> Result<()> {
        self.update_working(|profile| {
            // Ein Einzeleffekt hebt die Sammelansicht auf, sonst wuerde die
            // Aenderung vom globalen Effekt sofort wieder ueberdeckt
            profile.global_effect = None;
            profile.set_effect(device, zone_index, effect.normalized());
        })
    }

    /// Setzt einen Effekt fuer alle Zonen aller Geraete.
    pub fn set_global_effect(&self, effect: Option<EffectSettings>) -> Result<()> {
        self.update_working(|profile| {
            profile.global_effect = effect.map(EffectSettings::normalized);
        })
    }

    pub fn set_zone_led_count(&self, device: DeviceId, zone_index: usize, led_count: usize) -> Result<()> {
        self.send(EngineCommand::SetZoneLedCount { device, zone_index, led_count })?;
        // Der Puffer hat sich geaendert, das Profil muss neu geschrieben werden
        self.apply(self.working_profile())
    }

    /// Aendert eine Geraeteeinstellung jenseits der Beleuchtung.
    pub fn set_device_setting(&self, device: DeviceId, key: String, value: i64) -> Result<()> {
        self.send(EngineCommand::SetSetting { device, key, value })
    }

    pub fn persist_device(&self, device: DeviceId) -> Result<()> {
        self.send(EngineCommand::Persist(device))
    }

    fn apply(&self, profile: Profile) -> Result<()> {
        self.engine
            .apply_profile(profile)
            .map_err(|message| Error::transport(message))
    }

    fn send(&self, command: EngineCommand) -> Result<()> {
        self.engine.send(command).map_err(|message| Error::transport(message))
    }
}
