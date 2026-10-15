//! Setzt probehalber Effekte einer VIA-Tastatur und stellt danach den
//! vorherigen Zustand wieder her.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example via-led -- <effekt> [<effekt> ...]
//! ```
//!
//! Jeder Effekt steht sechs Sekunden. Geschrieben wird nur in den
//! Arbeitsspeicher der Tastatur, nie dauerhaft: aus- und wieder einstecken
//! stellt den gespeicherten Zustand in jedem Fall wieder her.

use std::time::Duration;

use urb_drivers::qmk::link::exchange;
use urb_drivers::qmk::protocol::{Request, Value};
use urb_drivers::qmk::{PRODUCT_SGK50_S3, RAW_USAGE, RAW_USAGE_PAGE, SHARKOON_VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

const HOLD: Duration = Duration::from_secs(6);

fn main() {
    let effects: Vec<u8> = std::env::args().skip(1).filter_map(|arg| arg.parse().ok()).collect();
    if effects.is_empty() {
        eprintln!("Mindestens eine Effektnummer angeben.");
        std::process::exit(2);
    }

    let context = ProbeContext::new().expect("hidapi");
    let filter = InterfaceFilter::new(SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3)
        .with_usage(RAW_USAGE_PAGE, RAW_USAGE);
    let transport = HidTransport::open_all(&context.hid, &filter)
        .into_iter()
        .next()
        .and_then(Result::ok)
        .unwrap_or_else(|| {
            eprintln!("Keine SGK50 S3 mit VIA-Kanal erreichbar.");
            std::process::exit(1);
        });

    let before = exchange(&transport, &Request::get(Value::Effect)).expect("Effekt lesen")[3];
    println!("Vorher Effekt {before}");

    for effect in effects {
        println!("Effekt {effect}");
        exchange(&transport, &Request::set(Value::Effect, &[effect])).expect("Effekt setzen");
        std::thread::sleep(HOLD);
    }

    exchange(&transport, &Request::set(Value::Effect, &[before])).expect("zuruecksetzen");
    println!("Zurueck auf Effekt {before}");
}
