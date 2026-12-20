//! Die Schnittstelle zur Oberflaeche.
//!
//! Aufgeteilt nach Themen, damit ein Aufruf dort zu finden ist, wo man ihn
//! sucht. Jedes Modul haelt nur duenne Funktionen: die Fachlogik liegt in
//! `AppState` und den darunterliegenden Kisten, hier steht ausschliesslich die
//! Uebersetzung zwischen Oberflaeche und Anwendung.

pub mod devices;
pub mod error;
pub mod lighting;
pub mod profiles;
pub mod settings;
pub mod update;

/// Alle Aufrufe, die die Oberflaeche erreichen kann.
///
/// Ein neuer Aufruf muss hier eingetragen werden, sonst findet ihn die
/// Oberflaeche nicht. Das Makro erzeugt daraus die Verteilung.
#[macro_export]
macro_rules! command_handlers {
    () => {
        tauri::generate_handler![
            $crate::commands::devices::list_devices,
            $crate::commands::devices::list_models,
            $crate::commands::devices::set_selected_models,
            $crate::commands::devices::set_zone_led_count,
            $crate::commands::devices::set_device_setting,
            $crate::commands::devices::persist_device,
            $crate::commands::lighting::get_working_profile,
            $crate::commands::lighting::set_zone_effect,
            $crate::commands::lighting::set_global_effect,
            $crate::commands::lighting::clear_global_effect,
            $crate::commands::lighting::blackout,
            $crate::commands::profiles::list_profiles,
            $crate::commands::profiles::load_profile,
            $crate::commands::profiles::save_profile,
            $crate::commands::profiles::delete_profile,
            $crate::commands::profiles::rename_profile,
            $crate::commands::settings::get_settings,
            $crate::commands::settings::save_settings,
            $crate::commands::settings::config_directory,
            $crate::commands::settings::get_autostart,
            $crate::commands::settings::set_autostart,
            $crate::commands::update::get_update_status,
            $crate::commands::update::check_for_update,
            $crate::commands::update::install_update,
        ]
    };
}
