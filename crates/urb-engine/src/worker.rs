//! Der Hintergrundfaden, in dem die Effektmaschine laeuft.
//!
//! HID-Zugriffe blockieren. Liefen sie im Faden der Oberflaeche, wuerde jedes
//! Bild das Fenster kurz einfrieren. Die Maschine bekommt deshalb einen eigenen
//! Faden und wird ueber Nachrichten gesteuert.
//!
//! Die Schleife wartet auf Nachrichten mit einer Zeitgrenze. Laeuft die Grenze
//! ab, wird ein Bild gezeichnet. Dadurch braucht es keinen zweiten Zeitgeber
//! und keine Abfrage im Leerlauf: ohne bewegte Effekte wartet der Faden
//! einfach, bis etwas zu tun ist.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use parking_lot::Mutex;
use urb_core::{DeviceId, DeviceInfo, EffectSettings, ModelSelection, Profile};
use urb_drivers::DeviceRegistry;

use crate::engine::{DeviceFailure, LightingEngine};

/// Wartezeit, wenn kein bewegter Effekt laeuft.
///
/// Nicht unendlich, damit die Schleife auch ohne Nachricht regelmaessig
/// aufwacht und ein Beenden zuverlaessig bemerkt. Kurz genug, dass ein Druck
/// auf eine Taste am Geraet ohne merkliche Verzoegerung beantwortet wird: die
/// Sharkoon-Maus meldet ihn, und in der erweiterten Tastenrunde schreibt
/// urblightning den naechsten Modus. Jedes Aufwachen kostet nur einen
/// nicht blockierenden Lesezugriff je Geraet.
const IDLE_TIMEOUT: Duration = Duration::from_millis(100);

/// Wie viele Nachrichten in der Warteschlange stehen duerfen.
///
/// Klein gehalten: wenn die Oberflaeche schneller Farben schickt, als die
/// Hardware sie annimmt, soll sie ausgebremst werden, statt einen Rueckstau
/// aufzubauen, der sich als Nachlaufen des Reglers bemerkbar macht.
const COMMAND_QUEUE_DEPTH: usize = 8;

/// So lange wird auf eine abgeschlossene Geraetesuche gewartet.
///
/// Gross genug fuer das Aufzaehlen aller USB-Geraete und das Oeffnen jedes
/// einzelnen, auch wenn eines davon bockt.
const REPROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Auftraege an die Effektmaschine.
pub enum EngineCommand {
    ApplyProfile(Box<Profile>),
    SetZoneLedCount {
        device: DeviceId,
        zone_index: usize,
        led_count: usize,
    },
    SetSetting {
        device: DeviceId,
        key: String,
        value: i64,
    },
    /// Einstellungen eines Geraets dauerhaft in dessen Flash-Speicher schreiben.
    Persist(DeviceId),
    /// Geraete neu suchen, weil der Nutzer seine Auswahl geaendert hat.
    ///
    /// Das Profil kommt mit, weil die neuen Geraete sonst dunkel blieben, bis
    /// der Nutzer etwas umstellt.
    Reprobe {
        selection: ModelSelection,
        profile: Box<Profile>,
        /// Wird geschlossen, sobald die Suche durch ist. Der Aufrufer wartet
        /// darauf, sonst liest die Oberflaeche noch die alte Geraeteliste.
        done: SyncSender<()>,
    },
    Shutdown,
}

/// Was die Oberflaeche ueber den Zustand der Maschine wissen muss.
#[derive(Debug, Clone, Default)]
pub struct EngineSnapshot {
    pub devices: Vec<DeviceInfo>,
    /// Geraete, bei denen der letzte Auftrag fehlgeschlagen ist.
    pub failures: Vec<DeviceFailure>,
    /// Am Geraet selbst umgestellte Effekte, die noch niemand abgeholt hat.
    ///
    /// Bleibt beim Veroeffentlichen erhalten und wird erst durch
    /// [`EngineHandle::take_external_changes`] geleert, damit keine Meldung
    /// zwischen zwei Abholungen verlorengeht.
    pub external_changes: Vec<(DeviceId, usize, EffectSettings)>,
}

/// Griff auf die laufende Effektmaschine.
pub struct EngineHandle {
    commands: SyncSender<EngineCommand>,
    snapshot: Arc<Mutex<EngineSnapshot>>,
    /// Im Mutex, damit [`EngineHandle::shutdown`] ohne Besitz auskommt: die
    /// Anwendungsschale haelt den Griff in ihrem geteilten Zustand.
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl EngineHandle {
    /// Startet die Maschine mit den bereits geoeffneten Geraeten.
    ///
    /// `frame_interval` ist der Wunsch aus den Einstellungen. Die Maschine
    /// verlangsamt ihn, wenn ein Geraet schnellere Bilder nicht vertraegt.
    pub fn start(registry: DeviceRegistry, frame_interval: Duration) -> Self {
        let (sender, receiver) = std::sync::mpsc::sync_channel(COMMAND_QUEUE_DEPTH);
        let snapshot = Arc::new(Mutex::new(EngineSnapshot::default()));
        let worker_snapshot = Arc::clone(&snapshot);

        let worker = std::thread::Builder::new()
            .name("urblightning-engine".to_string())
            .spawn(move || run(registry, receiver, worker_snapshot, frame_interval))
            .expect("Faden für die Effektmaschine ließ sich nicht starten");

        Self {
            commands: sender,
            snapshot,
            worker: Mutex::new(Some(worker)),
        }
    }

    /// Momentaufnahme fuer die Oberflaeche.
    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot.lock().clone()
    }

    /// Sucht die Geraete neu und wendet danach das Profil wieder an.
    ///
    /// Wartet, bis die Maschine fertig ist, hoechstens aber [`REPROBE_TIMEOUT`].
    /// Ohne das Warten haette die Oberflaeche gleich danach noch die alte
    /// Geraeteliste gelesen. Die Grenze schuetzt davor, dass ein haengendes
    /// Geraet die Oberflaeche festhaelt.
    pub fn reprobe(&self, selection: ModelSelection, profile: Profile) -> Result<(), &'static str> {
        let (done, finished) = std::sync::mpsc::sync_channel(0);
        self.send(EngineCommand::Reprobe { selection, profile: Box::new(profile), done })?;

        match finished.recv_timeout(REPROBE_TIMEOUT) {
            // Die Maschine hat den Griff fallen lassen, also ist sie fertig
            Err(RecvTimeoutError::Disconnected) => Ok(()),
            Err(RecvTimeoutError::Timeout) => Err("Die Gerätesuche dauert ungewöhnlich lange"),
            // Geschickt wird nichts, geschlossen schon
            Ok(()) => Ok(()),
        }
    }

    /// Schickt einen Auftrag. Schlaegt fehl, wenn die Maschine beendet wurde.
    pub fn send(&self, command: EngineCommand) -> Result<(), &'static str> {
        self.commands
            .send(command)
            .map_err(|_| "Die Effektmaschine läuft nicht mehr")
    }

    /// Holt die am Geraet selbst umgestellten Effekte ab.
    pub fn take_external_changes(&self) -> Vec<(DeviceId, usize, EffectSettings)> {
        std::mem::take(&mut self.snapshot.lock().external_changes)
    }

    pub fn apply_profile(&self, profile: Profile) -> Result<(), &'static str> {
        self.send(EngineCommand::ApplyProfile(Box::new(profile)))
    }
}

impl EngineHandle {
    /// Faehrt die Maschine herunter und wartet, bis alle Geraete freigegeben
    /// sind. Mehrfacher Aufruf schadet nicht.
    ///
    /// Der Faden gibt die Geraete frei, bevor er endet. Ohne das Warten
    /// wuerde der Prozess unter Umstaenden verschwinden, waehrend die
    /// Hardware noch im Direktmodus steht und damit dunkel bliebe.
    pub fn shutdown(&self) {
        let Some(worker) = self.worker.lock().take() else {
            return;
        };
        let _ = self.commands.send(EngineCommand::Shutdown);
        let _ = worker.join();
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Die eigentliche Schleife im Hintergrundfaden.
fn run(
    registry: DeviceRegistry,
    commands: Receiver<EngineCommand>,
    snapshot: Arc<Mutex<EngineSnapshot>>,
    requested_interval: Duration,
) {
    let mut engine = LightingEngine::new(registry);
    let mut frame_interval = requested_interval.max(Duration::from_millis(
        engine.slowest_frame_interval_ms() as u64,
    ));

    publish(&snapshot, &engine, Vec::new());
    tracing::info!(
        "Effektmaschine gestartet, {} Geräte, Bildabstand {} ms",
        engine.device_count(),
        frame_interval.as_millis()
    );

    loop {
        let wait = if engine.needs_ticking() { frame_interval } else { IDLE_TIMEOUT };

        match commands.recv_timeout(wait) {
            Ok(EngineCommand::Shutdown) => break,
            Ok(EngineCommand::Reprobe { selection, profile, done }) => {
                let failures = reprobe(&mut engine, selection, &profile);
                // Ein anderes Geraet kann ein anderes Mindestmass fuer den
                // Bildabstand verlangen
                frame_interval = requested_interval
                    .max(Duration::from_millis(engine.slowest_frame_interval_ms() as u64));
                publish(&snapshot, &engine, failures);
                // Erst jetzt ist die neue Liste veroeffentlicht
                drop(done);
            }
            Ok(command) => {
                let failures = handle(&mut engine, command);
                publish(&snapshot, &engine, failures);
            }
            Err(RecvTimeoutError::Timeout) => {
                let mut failures = engine.tick();
                for failure in &failures {
                    tracing::debug!("Bild fehlgeschlagen: {}: {}", failure.device, failure.message);
                }
                // Geraete, die Aenderungen sammeln, bekommen hier die
                // Gelegenheit, sie abzugeben
                failures.extend(engine.flush());
                let external = engine.take_external_changes();
                // Auch veroeffentlichen, wenn ein frueherer Fehler sich erledigt
                // hat. Sonst stand er in der Oberflaeche, bis zufaellig ein
                // neuer Auftrag kam.
                let stale_failures = !snapshot.lock().failures.is_empty();
                if !external.is_empty() {
                    snapshot.lock().external_changes.extend(external);
                    publish(&snapshot, &engine, failures);
                } else if !failures.is_empty() || stale_failures {
                    publish(&snapshot, &engine, failures);
                }
            }
            // Der letzte Griff ist weg, also will niemand mehr etwas
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    engine.shutdown();
    tracing::info!("Effektmaschine beendet, Geräte freigegeben");
}

/// Fuehrt einen einzelnen Auftrag aus.
fn handle(engine: &mut LightingEngine, command: EngineCommand) -> Vec<DeviceFailure> {
    match command {
        EngineCommand::ApplyProfile(profile) => engine.apply_profile(&profile),

        EngineCommand::SetZoneLedCount { device, zone_index, led_count } => {
            match engine.set_zone_led_count(&device, zone_index, led_count) {
                Ok(()) => Vec::new(),
                Err(error) => vec![DeviceFailure { device, message: error.to_string() }],
            }
        }

        EngineCommand::SetSetting { device, key, value } => {
            match engine.set_setting(&device, &key, value) {
                Ok(()) => Vec::new(),
                Err(error) => vec![DeviceFailure { device, message: error.to_string() }],
            }
        }

        EngineCommand::Persist(device) => match engine.persist(&device) {
            Ok(()) => Vec::new(),
            Err(error) => vec![DeviceFailure { device, message: error.to_string() }],
        },

        // Werden in der Schleife abgefangen, bevor sie hierher kommen
        EngineCommand::Reprobe { .. } | EngineCommand::Shutdown => Vec::new(),
    }
}

/// Sucht die Geraete neu und setzt das Profil darauf um.
///
/// Scheitert die Suche, bleibt es bei den bisherigen Geraeten. Lieber die
/// alte Auswahl weiter bedienen als mit gar keinem Geraet dastehen.
fn reprobe(
    engine: &mut LightingEngine,
    selection: ModelSelection,
    profile: &Profile,
) -> Vec<DeviceFailure> {
    match DeviceRegistry::probe_selected(selection) {
        Ok(registry) => {
            engine.replace_registry(registry);
            tracing::info!("Geräte neu gesucht, {} gefunden", engine.device_count());
            engine.apply_profile(profile)
        }
        Err(error) => {
            tracing::warn!("Geräte ließen sich nicht neu suchen: {error}");
            Vec::new()
        }
    }
}

fn publish(snapshot: &Mutex<EngineSnapshot>, engine: &LightingEngine, failures: Vec<DeviceFailure>) {
    let mut current = snapshot.lock();
    current.devices = engine.devices();
    current.failures = failures;
}
