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
use urb_core::{DeviceId, DeviceInfo, Profile};
use urb_drivers::DeviceRegistry;

use crate::engine::{DeviceFailure, LightingEngine};

/// Wartezeit, wenn kein bewegter Effekt laeuft.
///
/// Nicht unendlich, damit die Schleife auch ohne Nachricht regelmaessig
/// aufwacht und ein Beenden zuverlaessig bemerkt.
const IDLE_TIMEOUT: Duration = Duration::from_millis(500);

/// Wie viele Nachrichten in der Warteschlange stehen duerfen.
///
/// Klein gehalten: wenn die Oberflaeche schneller Farben schickt, als die
/// Hardware sie annimmt, soll sie ausgebremst werden, statt einen Rueckstau
/// aufzubauen, der sich als Nachlaufen des Reglers bemerkbar macht.
const COMMAND_QUEUE_DEPTH: usize = 8;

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
    Shutdown,
}

/// Was die Oberflaeche ueber den Zustand der Maschine wissen muss.
#[derive(Debug, Clone, Default)]
pub struct EngineSnapshot {
    pub devices: Vec<DeviceInfo>,
    /// Geraete, bei denen der letzte Auftrag fehlgeschlagen ist.
    pub failures: Vec<DeviceFailure>,
}

/// Griff auf die laufende Effektmaschine.
pub struct EngineHandle {
    commands: SyncSender<EngineCommand>,
    snapshot: Arc<Mutex<EngineSnapshot>>,
    worker: Option<JoinHandle<()>>,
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
            .expect("Faden fuer die Effektmaschine liess sich nicht starten");

        Self {
            commands: sender,
            snapshot,
            worker: Some(worker),
        }
    }

    /// Momentaufnahme fuer die Oberflaeche.
    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot.lock().clone()
    }

    /// Schickt einen Auftrag. Schlaegt fehl, wenn die Maschine beendet wurde.
    pub fn send(&self, command: EngineCommand) -> Result<(), &'static str> {
        self.commands
            .send(command)
            .map_err(|_| "Die Effektmaschine laeuft nicht mehr")
    }

    pub fn apply_profile(&self, profile: Profile) -> Result<(), &'static str> {
        self.send(EngineCommand::ApplyProfile(Box::new(profile)))
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        // Der Faden gibt die Geraete frei, bevor er endet. Ohne das Warten
        // wuerde der Prozess unter Umstaenden verschwinden, waehrend die
        // Hardware noch im Direktmodus steht und damit dunkel bliebe.
        let _ = self.commands.send(EngineCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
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
    let frame_interval = requested_interval.max(Duration::from_millis(
        engine.slowest_frame_interval_ms() as u64,
    ));

    publish(&snapshot, &engine, Vec::new());
    tracing::info!(
        "Effektmaschine gestartet, {} Geraete, Bildabstand {} ms",
        engine.device_count(),
        frame_interval.as_millis()
    );

    loop {
        let wait = if engine.needs_ticking() { frame_interval } else { IDLE_TIMEOUT };

        match commands.recv_timeout(wait) {
            Ok(EngineCommand::Shutdown) => break,
            Ok(command) => {
                let failures = handle(&mut engine, command);
                publish(&snapshot, &engine, failures);
            }
            Err(RecvTimeoutError::Timeout) => {
                let mut failures = engine.tick();
                // Geraete, die Aenderungen sammeln, bekommen hier die
                // Gelegenheit, sie abzugeben
                failures.extend(engine.flush());
                if !failures.is_empty() {
                    publish(&snapshot, &engine, failures);
                }
            }
            // Der letzte Griff ist weg, also will niemand mehr etwas
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    engine.shutdown();
    tracing::info!("Effektmaschine beendet, Geraete freigegeben");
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

        // Wird in der Schleife abgefangen, bevor es hierher kommt
        EngineCommand::Shutdown => Vec::new(),
    }
}

fn publish(snapshot: &Mutex<EngineSnapshot>, engine: &LightingEngine, failures: Vec<DeviceFailure>) {
    *snapshot.lock() = EngineSnapshot {
        devices: engine.devices(),
        failures,
    };
}
