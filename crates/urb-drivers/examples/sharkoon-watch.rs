//! Beobachtet den Einstellungsspeicher der Sharkoon SGM50W und meldet jede
//! Aenderung, ohne zu schreiben.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example sharkoon-watch -- [sekunden]
//! ```
//!
//! Gedacht, um herauszufinden, was die Tasten an der Maus im Speicher
//! veraendern: das Werkzeug laufen lassen, eine Taste druecken, ablesen. Jede
//! Sekunde wird der gesamte Profilbereich gelesen. Schlaeft die Maus, wird
//! gewartet, bis sie wieder antwortet.

use std::time::{Duration, Instant};

use urb_drivers::sharkoon::link::{is_linked, read_flash};
use urb_drivers::sharkoon::{CONTROL_INTERFACE, PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED, VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

/// Beobachteter Bereich, der gesamte Profilblock samt Reserve.
const WATCH_LEN: usize = 0xC0;

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|arg| arg.parse().ok()).unwrap_or(60);

    let Some(transport) = open() else {
        eprintln!("Keine SGM50W gefunden.");
        std::process::exit(1);
    };

    println!("Beobachte {seconds} Sekunden lang. Es wird nichts geschrieben.");
    let start = Instant::now();
    let mut previous: Option<Vec<u8>> = None;
    let mut asleep = false;

    while start.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_secs(1));
        let stamp = start.elapsed().as_secs();

        if !matches!(is_linked(&transport), Ok(true)) {
            if !asleep {
                println!("{stamp:>4} s  Maus schläft");
                asleep = true;
            }
            continue;
        }
        if asleep {
            println!("{stamp:>4} s  Maus wach");
            asleep = false;
        }

        let Ok(current) = read_flash(&transport, 0, WATCH_LEN) else {
            continue;
        };

        match &previous {
            None => println!("{stamp:>4} s  Ausgangszustand gelesen, Beleuchtung {}", hex(&current[0xA0..0xA9])),
            Some(before) => {
                for (offset, (old, new)) in before.iter().zip(&current).enumerate() {
                    if old != new {
                        println!("{stamp:>4} s  0x{offset:02x}: {old:02x} -> {new:02x}");
                    }
                }
            }
        }
        previous = Some(current);
    }
    println!("Ende.");
}

fn open() -> Option<HidTransport> {
    let context = ProbeContext::new().ok()?;
    [PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED].into_iter().find_map(|product_id| {
        let filter = InterfaceFilter::new(VENDOR_ID, product_id).with_interface(CONTROL_INTERFACE);
        HidTransport::open_all(&context.hid, &filter).into_iter().next()?.ok()
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ")
}
