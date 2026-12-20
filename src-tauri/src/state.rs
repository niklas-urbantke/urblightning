//! Der geteilte Zustand der Anwendung.
//!
//! Zentral ist das Arbeitsprofil: der Zustand, den der Nutzer gerade
//! einstellt. Es ist bewusst getrennt von den gespeicherten Profilen. Wer an
//! einem Regler dreht, will das Ergebnis sofort auf der Hardware sehen, aber
//! kein gespeichertes Profil damit ueberschreiben.
//!
//! Abgelegt wird es trotzdem, als zuletzt verwendeter Zustand in einer eigenen
//! Datei. Ohne das ging jede Einstellung, die nicht als Profil gesichert war,
//! mit dem Beenden verloren, und ein Autostart haette nichts wiederherstellen
//! koennen. Regler und Farbwahl melden erst beim Loslassen, geschrieben wird
//! also je abgeschlossener Aenderung und nicht je Reglerbewegung.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use urb_config::{AppSettings, Autostart, ConfigStore};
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
    /// Fehlt, wenn kein Heimatverzeichnis zu finden war.
    autostart: Option<Autostart>,
    /// Der Sammeleffekt vor dem Abschalten, damit derselbe Knopf ihn
    /// zurueckbringt. Meist leer: dann galten die Effekte der Zonen.
    before_blackout: Mutex<Option<EffectSettings>>,
    /// Ergebnis der letzten Suche nach einer Aktualisierung.
    update_status: Mutex<Option<crate::update::UpdateStatus>>,
    /// Ob gerade aktualisiert wird. Zwei Laeufe zugleich wuerden sich im
    /// Ordner des Repositorys in die Quere kommen.
    updating: AtomicBool,
}

impl AppState {
    pub fn new(engine: EngineHandle, store: ConfigStore, settings: AppSettings, working: Profile) -> Self {
        let autostart = Autostart::discover()
            .map_err(|err| tracing::warn!("Autostart nicht verfügbar: {err}"))
            .ok();
        Self {
            engine,
            store,
            working: Mutex::new(working),
            settings: Mutex::new(settings),
            autostart,
            before_blackout: Mutex::new(None),
            update_status: Mutex::new(None),
            updating: AtomicBool::new(false),
        }
    }

    /// Legt das Arbeitsprofil als zuletzt verwendeten Zustand ab.
    ///
    /// Ein Fehler beim Schreiben wird nur protokolliert. Die Beleuchtung hat
    /// sich ja geaendert, das darf nicht an einer vollen Platte scheitern.
    fn remember(&self, profile: &Profile) {
        if let Err(err) = self.store.save_last_state(profile) {
            tracing::warn!("Zuletzt verwendeter Zustand nicht abgelegt: {err}");
        }
    }

    pub fn update_status(&self) -> Option<crate::update::UpdateStatus> {
        self.update_status.lock().clone()
    }

    pub fn set_update_status(&self, status: crate::update::UpdateStatus) {
        *self.update_status.lock() = Some(status);
    }

    /// Belegt die Aktualisierung. Falsch, wenn schon eine laeuft.
    pub fn begin_update(&self) -> bool {
        !self.updating.swap(true, Ordering::SeqCst)
    }

    pub fn end_update(&self) {
        self.updating.store(false, Ordering::SeqCst);
    }

    pub fn is_updating(&self) -> bool {
        self.updating.load(Ordering::SeqCst)
    }

    /// Wo das Protokoll der letzten Aktualisierung liegt.
    pub fn update_log_path(&self) -> PathBuf {
        self.store.paths().root().join("update.log")
    }

    pub fn autostart_enabled(&self) -> bool {
        self.autostart.as_ref().is_some_and(Autostart::is_enabled)
    }

    /// Schaltet den Start mit der Anmeldung ein oder aus.
    pub fn set_autostart(&self, enabled: bool) -> Result<()> {
        let autostart = self
            .autostart
            .as_ref()
            .ok_or_else(|| Error::Config("Kein Autostart-Verzeichnis gefunden".into()))?;
        if enabled {
            autostart.enable(&program_path()?, self.settings().start_hidden)
        } else {
            autostart.disable()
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

        // Der Autostart-Eintrag traegt den Schalter fuer den Start ohne
        // Fenster in sich und muss deshalb mitziehen
        if self.autostart_enabled() {
            self.set_autostart(true)?;
        }
        Ok(())
    }

    /// Legt fest, welche Geraete der Nutzer besitzt, und sucht sie neu.
    ///
    /// Die Suche laeuft in der Effektmaschine, weil die Geraete dort liegen.
    /// Danach steht das Arbeitsprofil wieder auf der Hardware, soweit es
    /// Geraete dazu gibt.
    pub fn set_selected_models(&self, keys: Vec<String>) -> Result<()> {
        let settings = AppSettings { selected_models: Some(keys), ..self.settings() };
        self.save_settings(settings)?;

        let selection = self.settings().model_selection();
        let profile = self.working_profile();
        self.engine
            .reprobe(selection, profile)
            .map_err(Error::transport)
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
        let updated = {
            let mut working = self.working.lock();
            if working.global_effect.is_some() {
                return false;
            }
            for (device, zone, effect) in changes {
                working.set_effect(device, zone, effect);
            }
            working.clone()
        };
        self.remember(&updated);
        true
    }

    /// Ersetzt das Arbeitsprofil und schreibt es auf die Hardware.
    pub fn replace_working(&self, profile: Profile) -> Result<()> {
        let normalized = profile.normalized();
        *self.working.lock() = normalized.clone();
        self.remember(&normalized);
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
        self.remember(&updated);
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

    /// Schaltet alles aus oder wieder an, je nach aktuellem Zustand.
    ///
    /// Aus heisst: der Sammeleffekt ist „Aus“. Die Effekte der Zonen bleiben
    /// dabei im Profil stehen, Einschalten muss also nur den vorherigen
    /// Sammeleffekt zurueckholen. Nach einem Neustart ist er unbekannt, dann
    /// gelten die Effekte der Zonen. Liefert, ob danach alles aus ist.
    pub fn toggle_blackout(&self) -> Result<bool> {
        let current = self.working.lock().global_effect.clone();
        let is_off = current.as_ref().is_some_and(|effect| effect.kind == urb_core::EffectKind::Off);
        if is_off {
            let previous = self.before_blackout.lock().take();
            self.set_global_effect(previous)?;
            Ok(false)
        } else {
            *self.before_blackout.lock() = current;
            self.set_global_effect(Some(EffectSettings::off()))?;
            Ok(true)
        }
    }

    /// Legt die Streifenlaenge einer Zone fest.
    ///
    /// Sie steht im Arbeitsprofil und uebersteht so einen Neustart. Anfangs
    /// ging sie nur an das Geraet und war mit dem Beenden verloren. Angewendet
    /// wird sie von der Effektmaschine zusammen mit dem Profil.
    pub fn set_zone_led_count(&self, device: DeviceId, zone_index: usize, led_count: usize) -> Result<()> {
        self.update_working(|profile| {
            profile.devices.entry(device).or_default().zone_led_counts.insert(zone_index, led_count);
        })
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

/// Das Programm, das der Autostart aufrufen soll.
///
/// Laeuft die Anwendung aus dem Bauverzeichnis eines Projekts und gibt es die
/// installierte Kopie unter `~/.local/bin`, gilt die Kopie. Der Bau im
/// Projekt wechselt bei jedem Neubauen, die Kopie ist das, was auch der
/// Menueeintrag startet.
fn program_path() -> Result<PathBuf> {
    let current = std::env::current_exe()?;
    let from_build = current.components().any(|part| part.as_os_str() == "target");
    if from_build {
        if let Some(home) = std::env::var_os("HOME") {
            let installed = PathBuf::from(home).join(".local/bin/urblightning");
            if installed.exists() {
                return Ok(installed);
            }
        }
    }
    Ok(current)
}
