//! Ermittelt die hoechste Effektnummer einer VIA-Tastatur.
//!
//! QMK begrenzt eine zu grosse Effektnummer auf die hoechste vorhandene. Das
//! Werkzeug setzt deshalb kurz eine sehr grosse Nummer, liest zurueck, was
//! ankam, und stellt den vorherigen Effekt wieder her. Alles nur im
//! Arbeitsspeicher der Tastatur.

use urb_drivers::qmk::link::exchange;
use urb_drivers::qmk::protocol::{Request, Value};
use urb_drivers::qmk::{PRODUCT_SGK50_S3, RAW_USAGE, RAW_USAGE_PAGE, SHARKOON_VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

fn main() {
    let context = ProbeContext::new().expect("hidapi");
    let filter = InterfaceFilter::new(SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3)
        .with_usage(RAW_USAGE_PAGE, RAW_USAGE);
    let transport = HidTransport::open_all(&context.hid, &filter)
        .into_iter()
        .next()
        .and_then(Result::ok)
        .expect("Keine SGK50 S3 mit VIA-Kanal erreichbar");

    let before = exchange(&transport, &Request::get(Value::Effect)).expect("lesen")[3];
    exchange(&transport, &Request::set(Value::Effect, &[99])).expect("setzen");
    let highest = exchange(&transport, &Request::get(Value::Effect)).expect("lesen")[3];
    exchange(&transport, &Request::set(Value::Effect, &[before])).expect("zuruecksetzen");
    let after = exchange(&transport, &Request::get(Value::Effect)).expect("lesen")[3];

    println!("Hoechste Effektnummer: {highest}, also {} Nummern", highest as u16 + 1);
    println!("Wiederhergestellt: Effekt {after} (vorher {before})");
}
