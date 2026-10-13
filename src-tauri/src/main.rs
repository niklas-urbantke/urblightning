// Ohne dieses Kennzeichen oeffnet sich unter Windows neben dem Fenster ein
// Konsolenfenster. Unter Linux ist es wirkungslos, schadet aber nicht.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    work_around_nvidia();
    urblightning_lib::run();
}

/// Schaltet unter dem NVIDIA-Treiber die DMA-BUF-Darstellung von WebKitGTK ab.
///
/// Mit ihr meldet WebKitGTK `Failed to create GBM buffer`, und das Fenster kann
/// leer bleiben. Von Hand war die Abhilfe eine Umgebungsvariable beim Start,
/// ueber den Menueeintrag fehlte sie. Gesetzt wird sie nur, wenn der Treiber
/// geladen ist und niemand sie selbst vorgegeben hat.
///
/// Steht ganz am Anfang, solange es nur diesen einen Faden gibt: Umgebung zu
/// veraendern, waehrend andere Faeden sie lesen, ist nicht sicher.
fn work_around_nvidia() {
    const VARIABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

    let nvidia_loaded = std::path::Path::new("/proc/driver/nvidia").exists();
    if nvidia_loaded && std::env::var_os(VARIABLE).is_none() {
        std::env::set_var(VARIABLE, "1");
    }
}
