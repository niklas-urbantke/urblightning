//! Liest die Konfigurationsbloecke der Trust-Geraete aus, ohne zu schreiben.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example trust-inspect
//! cargo run -p urb-drivers --example trust-inspect -- vorher.bin
//! ```
//!
//! Mit Dateinamen wird der Block zusaetzlich gespeichert. Der eigentliche
//! Zweck ist der Vergleich zweier Abzuege: einmal auslesen, in der
//! Herstellersoftware genau eine Einstellung veraendern, erneut auslesen. Die
//! Bytes, die sich unterscheiden, sind das gesuchte Feld.
//!
//! Es wird ausschliesslich gelesen. Feature-Reports zu lesen veraendert am
//! Geraet nichts.

use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::trust::inspect::{read_report, reports, ReportDump};
use urb_drivers::ProbeContext;

const VENDOR_TRUST: u16 = 0x145F;

/// Geraet, Produktkennung, Interface und die dort erwarteten Bloecke.
const TARGETS: &[(&str, u16, i32, &[(u8, usize)])] = &[
    (
        "Trust GXT 871 ZORA (Tastatur)",
        0x0348,
        1,
        &[reports::KEYBOARD_COMMAND, reports::KEYBOARD_CONFIG],
    ),
    (
        "Trust GXT 923 YBAR (Maus)",
        0x030F,
        2,
        &[reports::MOUSE_STATUS],
    ),
];

fn main() {
    let output_prefix = std::env::args().nth(1);

    let context = match ProbeContext::new() {
        Ok(context) => context,
        Err(err) => {
            eprintln!("hidapi liess sich nicht starten: {err}");
            std::process::exit(1);
        }
    };

    println!("Nur-Lese-Abzug der Trust-Geraete");
    println!("Es wird nichts geschrieben.");
    println!();

    for (label, product_id, interface_number, wanted) in TARGETS {
        println!("{label}");
        println!("{}", "=".repeat(70));

        let filter = InterfaceFilter::new(VENDOR_TRUST, *product_id).with_interface(*interface_number);
        let opened: Vec<HidTransport> = HidTransport::open_all(&context.hid, &filter)
            .into_iter()
            .filter_map(|result| match result {
                Ok(transport) => Some(transport),
                Err(err) => {
                    println!("  {err}");
                    None
                }
            })
            .collect();

        if opened.is_empty() {
            println!("  Nicht gefunden oder nicht zugaenglich.");
            println!();
            continue;
        }

        for transport in &opened {
            println!("  Knoten {}", transport.path());
            for (report_id, length) in *wanted {
                dump_report(transport, *report_id, *length, output_prefix.as_deref());
            }
        }
        println!();
    }

    println!("Naechster Schritt: docs/protokolle/trust-peripherie.html");
}

fn dump_report(transport: &HidTransport, report_id: u8, length: usize, prefix: Option<&str>) {
    println!();
    println!("  Report 0x{report_id:02x}, erwartete Laenge {length}");

    match read_report(transport, report_id, length) {
        Ok(dump) => {
            for line in dump.to_hex_dump().lines() {
                println!("    {line}");
            }
            if let Some(prefix) = prefix {
                save(&dump, prefix);
            }
        }
        Err(err) => println!("    Nicht lesbar: {err}"),
    }
}

fn save(dump: &ReportDump, prefix: &str) {
    let path = format!("{prefix}.report{:02x}.bin", dump.report_id);
    match std::fs::write(&path, &dump.bytes) {
        Ok(()) => println!("    Gespeichert als {path}"),
        Err(err) => println!("    Speichern nach {path} fehlgeschlagen: {err}"),
    }
}
