//! Liest den Konfigurationsblock eines MSI-Mainboards aus, ohne zu schreiben.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example msi-inspect -- [produktkennung in hex]
//! ```
//!
//! Ohne Angabe wird `7E10` gelesen. Ausgegeben wird der 185-Byte-Block,
//! aufgeteilt nach den Zonen des Paketformats, wie OpenRGB sie beschreibt.

use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

const VENDOR_MSI: u16 = 0x1462;
const REPORT_CONFIG: u8 = 0x52;
const CONFIG_LEN: usize = 185;

/// Zonen des 185-Byte-Pakets: Name, erstes Byte, Laenge.
const ZONES: &[(&str, usize, usize)] = &[
    ("JRGB1", 1, 10),
    ("JPIPE1", 11, 10),
    ("JPIPE2", 21, 10),
    ("JRAINBOW1", 31, 11),
    ("JRAINBOW2", 42, 11),
    ("JCORSAIR", 53, 11),
    ("JCORSAIR-Outer", 64, 10),
    ("Onboard 0", 74, 10),
    ("Onboard 1", 84, 10),
    ("Onboard 2", 94, 10),
    ("Onboard 3", 104, 10),
    ("Onboard 4", 114, 10),
    ("Onboard 5", 124, 10),
    ("Onboard 6", 134, 10),
    ("Onboard 7", 144, 10),
    ("Onboard 8", 154, 10),
    ("Onboard 9", 164, 10),
    ("JRGB2", 174, 10),
    ("Sichern", 184, 1),
];

fn main() {
    let product = std::env::args()
        .nth(1)
        .and_then(|arg| u16::from_str_radix(arg.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0x7E10);

    let context = ProbeContext::new().expect("hidapi");
    let filter = InterfaceFilter::new(VENDOR_MSI, product);
    let transport = match HidTransport::open_all(&context.hid, &filter).into_iter().next() {
        Some(Ok(transport)) => transport,
        Some(Err(err)) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
        None => {
            eprintln!("Kein MSI-Geraet 1462:{product:04X} gefunden.");
            std::process::exit(1);
        }
    };

    println!("Nur-Lese-Abzug 1462:{product:04X}, Knoten {}", transport.path());
    println!("Es wird nichts geschrieben.");
    println!();

    let mut buffer = [0_u8; CONFIG_LEN];
    buffer[0] = REPORT_CONFIG;
    let read = match transport.get_feature_report(&mut buffer) {
        Ok(read) => read,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    println!("{read} Byte gelesen");

    for (name, start, len) in ZONES {
        let bytes = &buffer[*start..start + len];
        let hex: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        println!("{name:<16} @{start:<3}  {}", hex.join(" "));
    }
}
