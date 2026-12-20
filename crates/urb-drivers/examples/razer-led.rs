//! Setzt probehalber Effekte einer Razer-Maus.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example razer-led -- <effekt> [<effekt> ...]
//! ```
//!
//! Effekte: `aus`, `statisch`, `atmen`, `farbwechsel`, `regenbogen`, `bild`.
//! Jeder steht sechs Sekunden, am Ende bleibt der Regenbogen stehen.
//!
//! Geschrieben wird ausschliesslich fluechtig. Aus- und wieder einstecken
//! stellt in jedem Fall den gespeicherten Zustand wieder her.

use std::thread::sleep;
use std::time::{Duration, Instant};

use urb_core::{Hsv, Rgb};
use urb_drivers::razer::link::{exchange, send};
use urb_drivers::razer::model::MAMBA_ELITE;
use urb_drivers::razer::protocol::{self, FirmwareEffect, Storage};
use urb_drivers::razer::{CONTROL_INTERFACE, CONTROL_USAGE, CONTROL_USAGE_PAGE, VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

const HOLD: Duration = Duration::from_secs(6);

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.is_empty() {
        eprintln!("Mindestens einen Effekt angeben: aus statisch atmen farbwechsel regenbogen bild");
        std::process::exit(2);
    }

    let context = ProbeContext::new().expect("hidapi");
    let model = &MAMBA_ELITE;
    let filter = InterfaceFilter::new(VENDOR_ID, model.product_id)
        .with_usage(CONTROL_USAGE_PAGE, CONTROL_USAGE)
        .with_interface(CONTROL_INTERFACE);

    let transport = HidTransport::open_all(&context.hid, &filter)
        .into_iter()
        .next()
        .and_then(Result::ok)
        .unwrap_or_else(|| {
            eprintln!("Keine Mamba Elite erreichbar. Fehlt die udev-Regel?");
            std::process::exit(1);
        });

    for name in &wanted {
        match name.as_str() {
            "bild" => {
                println!("Gerechneter Regenbogen über alle 20 Punkte");
                draw(&transport, model);
            }
            other => {
                let Some((effect, flags, rate, colors)) = describe(other) else {
                    eprintln!("Unbekannter Effekt: {other}");
                    continue;
                };
                println!("Firmware-Effekt {other}");
                let request = protocol::effect(
                    model.transaction_id,
                    Storage::Volatile,
                    // Null trifft das ganze Geraet
                    0x00,
                    effect,
                    flags,
                    rate,
                    &colors,
                );
                exchange(&transport, &request).expect("Effekt setzen");
                sleep(HOLD);
            }
        }
    }

    println!("Zum Schluss Razers eigene Welle");
    for zone in model.zones {
        let request = protocol::effect(
            model.transaction_id,
            Storage::Volatile,
            zone.led_id,
            FirmwareEffect::Wave,
            0x01,
            0x28,
            &[],
        );
        exchange(&transport, &request).expect("Welle setzen");
    }
}

/// Effektnummer, Richtung, Tempo und Farben zu einem Namen.
fn describe(name: &str) -> Option<(FirmwareEffect, u8, u8, Vec<Rgb>)> {
    Some(match name {
        "aus" => (FirmwareEffect::Off, 0, 0, Vec::new()),
        "statisch" => (FirmwareEffect::Static, 0, 0, vec![Rgb::new(0, 120, 255)]),
        "atmen" => (FirmwareEffect::Breathing, 0, 0, vec![Rgb::new(255, 0, 0)]),
        "farbwechsel" => (FirmwareEffect::SpectrumCycle, 0, 0, Vec::new()),
        "regenbogen" => (FirmwareEffect::Wave, 0x01, 0x28, Vec::new()),
        _ => return None,
    })
}

/// Rechnet einen Regenbogen und schiebt ihn als Bilder hinaus.
///
/// Anders als der Firmware-Effekt laeuft er ueber alle zwanzig Punkte in der
/// Reihenfolge des Bildes, also Mausrad, Logo, linke und rechte Flanke.
fn draw(transport: &HidTransport, model: &urb_drivers::razer::model::RazerModel) {
    exchange(transport, &protocol::custom_frame_mode(model.transaction_id))
        .expect("Direktmodus scharf schalten");

    let started = Instant::now();
    let last = (model.columns - 1) as u8;

    while started.elapsed() < HOLD {
        let phase = started.elapsed().as_secs_f32() * 0.3;
        let colors: Vec<Rgb> = (0..model.columns)
            .map(|column| {
                let position = column as f32 / model.columns as f32;
                Hsv::from_hue(((position + phase) % 1.0) * 360.0).to_rgb()
            })
            .collect();

        send(transport, &protocol::frame_row(model.transaction_id, 0, 0, last, &colors))
            .expect("Bild schreiben");
        sleep(Duration::from_millis(20));
    }
}
