//! Die Anwendungsschale.
//!
//! Verbindet die Effektmaschine mit dem Fenster. Fachlogik steht hier bewusst
//! keine: sie liegt in den Kisten unter `crates/`, damit sie ohne Oberflaeche
//! testbar bleibt.

pub mod commands;
pub mod startup;
pub mod state;
pub mod tray;

use tauri::{Manager, WindowEvent};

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
            Ok(())
        })
        .on_window_event(handle_window_event)
        .invoke_handler(crate::command_handlers!())
        .run(tauri::generate_context!())
        .expect("Anwendung konnte nicht gestartet werden");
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
