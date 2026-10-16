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
///
/// Ausserdem laeuft das Fenster dann ueber X11 statt Wayland. Unter Wayland
/// zeichnet GTK die Fensterleiste selbst, und mit NVIDIA kamen dort im
/// Fenstermodus keine Klicks an: Schliessen, Maximieren und Minimieren
/// reagierten erst, nachdem das Fenster maximiert war. Ueber X11 zeichnet die
/// Arbeitsumgebung die Leiste. Das setzt XWayland voraus, also `DISPLAY`.
fn work_around_nvidia() {
    const DMABUF: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    const BACKEND: &str = "GDK_BACKEND";

    let nvidia_loaded = std::path::Path::new("/proc/driver/nvidia").exists();
    if !nvidia_loaded {
        return;
    }
    if std::env::var_os(DMABUF).is_none() {
        std::env::set_var(DMABUF, "1");
    }

    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let xwayland = std::env::var_os("DISPLAY").is_some();
    if wayland && xwayland && std::env::var_os(BACKEND).is_none() {
        std::env::set_var(BACKEND, "x11");
    }
}
