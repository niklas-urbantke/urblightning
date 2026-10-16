//! Die Anwendungsschale.
//!
//! Verbindet die Effektmaschine mit dem Fenster. Fachlogik steht hier bewusst
//! keine: sie liegt in den Kisten unter `crates/`, damit sie ohne Oberflaeche
//! testbar bleibt.

pub mod commands;
pub mod startup;
pub mod state;
pub mod tray;
pub mod update;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

/// Ereignis an die Oberflaeche, wenn ein Geraet selbst umgestellt wurde oder
/// sich seine Fehlermeldung geaendert hat.
pub const DEVICE_STATE_CHANGED: &str = "device-state-changed";

/// Wie oft nach solchen Aenderungen gesehen wird.
const EXTERNAL_CHANGE_CHECK: Duration = Duration::from_secs(1);

/// Startet die Anwendung. Wird von `main.rs` und vom Bibliotheksziel gerufen.
pub fn run() {
    init_tracing();

    // Mit dem Autostart startet die Anwendung ohne Fenster, nur in der Leiste
    let hidden = std::env::args().any(|argument| argument == urb_config::HIDDEN_ARGUMENT);

    tauri::Builder::default()
        // Muss als Erstes stehen: es beendet einen zweiten Start und holt
        // stattdessen das Fenster der ersten Instanz nach vorn. Ein zweiter
        // Autostart bleibt dabei unsichtbar.
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _directory| {
            if !arguments.iter().any(|argument| argument == urb_config::HIDDEN_ARGUMENT) {
                tray::show_window(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            // Geraete und Effektmaschine erst hier, nach der Pruefung auf eine
            // laufende Instanz. Vorher hatte ein zweiter Start schon alle
            // Geraete geoeffnet und das Startprofil geschrieben, bevor er sich
            // wieder beendete, am Geraet nachvollzogen.
            let state = match startup::boot() {
                Ok(state) => state,
                Err(err) => {
                    // Ohne Zustand gibt es nichts anzuzeigen. Die Meldung geht
                    // auf die Standardfehlerausgabe, weil noch kein Fenster
                    // sichtbar ist, das sie darstellen koennte.
                    eprintln!("urblightning konnte nicht starten: {err}");
                    std::process::exit(1);
                }
            };
            app.manage(state);

            tray::install(app.handle())?;
            // Das Fenster ist in der Konfiguration unsichtbar angelegt, damit
            // es beim Start im Hintergrund nicht kurz aufblitzt
            if !hidden {
                tray::show_window(app.handle());
            }
            watch_external_changes(app.handle().clone());
            watch_for_updates(app.handle().clone());
            exit_on_signal(app.handle().clone());
            Ok(())
        })
        .on_window_event(handle_window_event)
        .invoke_handler(crate::command_handlers!())
        .build(tauri::generate_context!())
        .expect("Anwendung konnte nicht gestartet werden")
        .run(|app, event| {
            // Tauri beendet den Prozess, ohne den verwalteten Zustand
            // abzuraeumen. Die Geraete werden deshalb hier ausdruecklich
            // freigegeben, sonst bliebe etwa ein Board im Direktmodus dunkel
            // stehen, und die Maus behielte einen Modus, den ihre Taste
            // nicht weiterschaltet.
            if let RunEvent::Exit = event {
                // Fehlt der Zustand, hat sich eine zweite Instanz vor dem
                // Hochfahren beendet und nichts geoeffnet
                if let Some(state) = app.try_state::<state::AppState>() {
                    state.shutdown();
                }
            }
        });
}

/// Fuehrt Abmelden, Herunterfahren und Strg+C in das geordnete Beenden.
fn exit_on_signal(app: AppHandle) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

    let mut signals = match signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP]) {
        Ok(signals) => signals,
        Err(err) => {
            tracing::warn!("Signale werden nicht behandelt: {err}");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("urblightning-signals".to_string())
        .spawn(move || {
            if let Some(signal) = signals.forever().next() {
                tracing::info!("Signal {signal} erhalten, beende geordnet");
                app.exit(0);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("Signale werden nicht behandelt: {err}");
    }
}

/// Reicht Aenderungen, die an einem Geraet selbst vorgenommen wurden, an die
/// Oberflaeche weiter.
///
/// Die Oberflaeche fragt den Zustand sonst nur ab, wenn sie selbst etwas
/// veraendert. Eine Maus, die ueber ihre Taste umgestellt wird, bliebe dort
/// sonst beim alten Effekt stehen.
fn watch_external_changes(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("urblightning-external".to_string())
        .spawn(move || {
            // Was die Oberflaeche zuletzt an Fehlern gesehen haben kann
            let mut shown_failures = Vec::new();
            loop {
                std::thread::sleep(EXTERNAL_CHANGE_CHECK);
                let state = app.state::<state::AppState>();
                let changed = state.absorb_external_changes();

                // Fehler entstehen und erledigen sich auch ohne Zutun der
                // Oberflaeche, etwa wenn eine Maus beim Schreiben einschlaeft
                // und spaeter nachholt. Die Anzeige soll beidem folgen.
                let failures: Vec<String> = state
                    .snapshot()
                    .failures
                    .iter()
                    .map(|failure| format!("{}: {}", failure.device, failure.message))
                    .collect();
                let failures_changed = failures != shown_failures;
                shown_failures = failures;

                if changed || failures_changed {
                    let _ = app.emit(DEVICE_STATE_CHANGED, ());
                }
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("Aenderungen an Geraeten werden nicht beobachtet: {err}");
    }
}

/// Sieht regelmaessig im Repository nach neuen Commits.
///
/// Installiert wird nie von selbst: das dauert Minuten, startet die Anwendung
/// neu und unterbricht dabei gerechnete Effekte. Die Oberflaeche zeigt nur an,
/// dass es etwas Neues gibt.
fn watch_for_updates(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("urblightning-updates".to_string())
        .spawn(move || {
            std::thread::sleep(update::FIRST_CHECK_DELAY);
            loop {
                let enabled = app.state::<state::AppState>().settings().check_for_updates;
                if enabled {
                    match commands::update::check_and_store(&app) {
                        Ok(status) if status.available() => {
                            tracing::info!("Aktualisierung verfügbar: {} neue Commits auf {}", status.behind, status.target)
                        }
                        Ok(_) => tracing::debug!("Keine Aktualisierung"),
                        Err(err) => tracing::info!("Suche nach Aktualisierungen gescheitert: {err}"),
                    }
                }
                std::thread::sleep(update::CHECK_INTERVAL);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("Aktualisierungen werden nicht gesucht: {err}");
    }
}

/// Schliessen des Fensters beendet die Anwendung nicht.
///
/// Softwaregerechnete Effekte enden, sobald der Prozess weg ist. Wer das
/// Fenster schliesst, will aber in aller Regel nur die Einstellungen aus dem
/// Weg haben, nicht die Beleuchtung ausschalten.
fn handle_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };

    let minimize_to_tray = window
        .try_state::<state::AppState>()
        .map(|state| state.settings().minimize_to_tray)
        .unwrap_or(true);

    if minimize_to_tray {
        api.prevent_close();
        let _ = window.hide();
    }
}

fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "urblightning=info,urb_drivers=info,urb_engine=info".into()),
        )
        .init();
}
