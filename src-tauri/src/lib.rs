//! Die Anwendungsschale.
//!
//! Verbindet die Effektmaschine mit dem Fenster. Fachlogik steht hier bewusst
//! keine: sie liegt in den Kisten unter `crates/`, damit sie ohne Oberflaeche
//! testbar bleibt.

pub mod commands;
pub mod startup;
pub mod state;
pub mod tray;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

/// Ereignis an die Oberflaeche, wenn ein Geraet selbst umgestellt wurde.
pub const DEVICE_STATE_CHANGED: &str = "device-state-changed";

/// Wie oft nach solchen Aenderungen gesehen wird.
const EXTERNAL_CHANGE_CHECK: Duration = Duration::from_secs(1);

/// Startet die Anwendung. Wird von `main.rs` und vom Bibliotheksziel gerufen.
pub fn run() {
    init_tracing();

    let state = match startup::boot() {
        Ok(state) => state,
        Err(err) => {
            // Ohne Zustand gibt es nichts anzuzeigen. Die Meldung geht auf die
            // Standardfehlerausgabe, weil zu diesem Zeitpunkt noch kein
            // Fenster existiert, das sie darstellen koennte.
            eprintln!("urblightning konnte nicht starten: {err}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .setup(|app| {
            tray::install(app.handle())?;
            watch_external_changes(app.handle().clone());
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
                app.state::<state::AppState>().shutdown();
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
        .spawn(move || loop {
            std::thread::sleep(EXTERNAL_CHANGE_CHECK);
            let changed = app.state::<state::AppState>().absorb_external_changes();
            if changed {
                let _ = app.emit(DEVICE_STATE_CHANGED, ());
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("Aenderungen an Geraeten werden nicht beobachtet: {err}");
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
