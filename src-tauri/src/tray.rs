//! Das Symbol im Systemabschnitt der Fensterleiste.
//!
//! Beleuchtungsverwaltung laeuft im Hintergrund. Das Fenster wird zum
//! Einstellen geoeffnet und danach wieder geschlossen, aber die Anwendung muss
//! weiterlaufen, sonst enden alle Effekte, die urblightning selbst rechnet.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Runtime};

use crate::state::AppState;

const MENU_SHOW: &str = "anzeigen";
const MENU_BLACKOUT: &str = "aus";
const MENU_QUIT: &str = "beenden";

/// Legt das Symbol samt Menue an.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, MENU_SHOW, "Fenster anzeigen", true, None::<&str>)?;
    let blackout = MenuItem::with_id(app, MENU_BLACKOUT, "Beleuchtung aus", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Beenden", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &blackout, &quit])?;

    TrayIconBuilder::with_id("urblightning")
        .icon(app.default_window_icon().cloned().expect("Fenstersymbol fehlt"))
        .tooltip("urblightning")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .build(app)?;

    Ok(())
}

fn handle_menu_event<R: Runtime>(app: &AppHandle<R>, event: tauri::menu::MenuEvent) {
    match event.id().as_ref() {
        MENU_SHOW => show_window(app),

        MENU_BLACKOUT => {
            if let Some(state) = app.try_state::<AppState>() {
                if let Err(err) = state.set_global_effect(Some(urb_core::EffectSettings::off())) {
                    tracing::warn!("Abschalten fehlgeschlagen: {err}");
                }
            }
        }

        MENU_QUIT => {
            // Regulaeres Beenden, damit die Geraete aus dem Direktmodus
            // geholt werden und nicht dunkel stehen bleiben
            app.exit(0);
        }

        other => tracing::debug!("Unbekannter Menueeintrag: {other}"),
    }
}

/// Holt das Fenster nach vorn, auch wenn es eingeklappt war.
pub fn show_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}
