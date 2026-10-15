//! Liest die Beleuchtung einer VIA-Tastatur aus, ohne etwas zu veraendern.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example via-inspect
//! ```
//!
//! Gesendet werden nur Lesekommandos: Protokollversion und die vier Werte der
//! RGB-Matrix.

use urb_drivers::qmk::link::exchange;
use urb_drivers::qmk::protocol::{Request, Value};
use urb_drivers::qmk::{PRODUCT_SGK50_S3, RAW_USAGE, RAW_USAGE_PAGE, SHARKOON_VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

fn main() {
    let context = ProbeContext::new().expect("hidapi");
    let filter = InterfaceFilter::new(SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3)
        .with_usage(RAW_USAGE_PAGE, RAW_USAGE);

    let Some(opened) = HidTransport::open_all(&context.hid, &filter).into_iter().next() else {
        eprintln!("Keine SGK50 S3 mit VIA-Kanal gefunden.");
        std::process::exit(1);
    };
    let transport = match opened {
        Ok(transport) => transport,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };

    println!("Nur-Lese-Abzug der SGK50 S3, Knoten {}", transport.path());
    println!("Es wird nichts geschrieben.");
    println!();

    match exchange(&transport, &Request::protocol_version()) {
        Ok(answer) => println!("VIA-Protokoll   {}", u16::from_be_bytes([answer[1], answer[2]])),
        Err(err) => println!("VIA-Protokoll   {err}"),
    }

    for (label, value, bytes) in [
        ("Helligkeit", Value::Brightness, 1),
        ("Effekt", Value::Effect, 1),
        ("Tempo", Value::Speed, 1),
        ("Farbe H/S", Value::Color, 2),
    ] {
        match exchange(&transport, &Request::get(value)) {
            Ok(answer) => println!("{label:<15} {:?}", &answer[3..3 + bytes]),
            Err(err) => println!("{label:<15} {err}"),
        }
    }
}
