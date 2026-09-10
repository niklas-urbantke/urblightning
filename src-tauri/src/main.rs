// Ohne dieses Kennzeichen oeffnet sich unter Windows neben dem Fenster ein
// Konsolenfenster. Unter Linux ist es wirkungslos, schadet aber nicht.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    urblightning_lib::run();
}
