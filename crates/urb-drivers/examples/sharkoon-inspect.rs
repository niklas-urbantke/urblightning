//! Liest den Einstellungsspeicher der Sharkoon SGM50W aus, ohne zu schreiben.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example sharkoon-inspect
//! cargo run -p urb-drivers --example sharkoon-inspect -- vorher.bin
//! ```
//!
//! Mit Dateinamen wird der Abzug zusaetzlich gespeichert. Der eigentliche
//! Zweck ist der Vergleich zweier Abzuege: einmal auslesen, an der Maus genau
//! eine Einstellung umschalten (Beleuchtungsmodus oder DPI-Stufe), erneut
//! auslesen. Die Bytes, die sich unterscheiden, sind das gesuchte Feld.
//!
//! Gesendet werden ausschliesslich Lesekommandos: Verbindungsstatus,
//! Ladestand und Speicher lesen.

use urb_drivers::sharkoon::link::{exchange, read_flash};
use urb_drivers::sharkoon::protocol::{checksum, Command, Request};
use urb_drivers::sharkoon::{
    CONTROL_INTERFACE, PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED, VENDOR_ID,
};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

/// So viel Speicher wird gelesen. Bei den bekannten Compx-Maeusen endet der
/// Profilblock vor 0xB5, der Rest zeigt, ob dahinter noch etwas liegt.
const DUMP_LEN: usize = 0x100;

fn main() {
    let output = std::env::args().nth(1);

    let context = match ProbeContext::new() {
        Ok(context) => context,
        Err(err) => {
            eprintln!("hidapi ließ sich nicht starten: {err}");
            std::process::exit(1);
        }
    };

    println!("Nur-Lese-Abzug der Sharkoon SGM50W");
    println!("Es wird nichts geschrieben.");

    let mut found = false;
    for (label, product_id) in [
        ("Kabel", PRODUCT_SGM50W_WIRED),
        ("Empfänger", PRODUCT_SGM50W_RECEIVER),
    ] {
        let filter = InterfaceFilter::new(VENDOR_ID, product_id).with_interface(CONTROL_INTERFACE);
        for opened in HidTransport::open_all(&context.hid, &filter) {
            found = true;
            println!();
            println!("{label} {VENDOR_ID:04x}:{product_id:04x}");
            println!("{}", "=".repeat(70));
            match opened {
                Ok(transport) => inspect(&transport, output.as_deref()),
                Err(err) => println!("  {err}"),
            }
        }
    }

    if !found {
        println!();
        println!("Keine SGM50W gefunden.");
    }
}

fn inspect(transport: &HidTransport, output: Option<&str>) {
    println!("  Knoten {}", transport.path());

    for (label, command) in [
        ("Verbindung", Command::LinkStatus),
        ("Ladestand", Command::Battery),
    ] {
        match exchange(transport, &Request::simple(command)) {
            Ok(response) => println!(
                "  {label:<11} Status {:02x}, Daten {}",
                response.status,
                hex(response.payload())
            ),
            Err(err) => println!("  {label:<11} {err}"),
        }
    }

    println!();
    let dump = match read_flash(transport, 0, DUMP_LEN) {
        Ok(dump) => dump,
        Err(err) => {
            println!("  Speicher nicht lesbar: {err}");
            println!("  Im Funkbetrieb die Maus bewegen und erneut versuchen.");
            return;
        }
    };

    for (line, chunk) in dump.chunks(16).enumerate() {
        println!("  {:04x}  {}", line * 16, hex(chunk));
    }

    println!();
    println!("  Abgleich mit der Belegung der Compx-Referenz");
    explain(&dump);

    if let Some(path) = output {
        match std::fs::write(path, &dump) {
            Ok(()) => println!("\n  Gespeichert als {path}"),
            Err(err) => println!("\n  Speichern nach {path} fehlgeschlagen: {err}"),
        }
    }
}

/// Deutet die Felder so, wie sie bei anderen Maeusen auf diesem Baustein
/// liegen. Jeder Wert ist mit seiner eigenen Pruefsumme abgesichert: stimmt
/// sie, ist das ein starkes Indiz dafuer, dass die Belegung uebereinstimmt.
fn explain(dump: &[u8]) {
    let pair = |at: usize| {
        let ok = dump[at + 1] == checksum(&dump[at..at + 1]);
        format!("{:3} {}", dump[at], if ok { "(Prüfsumme stimmt)" } else { "(Prüfsumme falsch)" })
    };

    println!("    0x00 Abfragerate     {}", pair(0x00));
    println!("    0x02 Anzahl Stufen   {}", pair(0x02));
    println!("    0x04 aktive Stufe    {}", pair(0x04));
    println!("    0x0a Abhebehöhe     {}", pair(0x0A));

    for stage in 0..8 {
        let at = 0x0C + stage * 4;
        let raw = &dump[at..at + 4];
        let ok = raw[3] == checksum(&raw[..3]);
        println!(
            "    0x{at:02x} DPI-Stufe {}     {} {}",
            stage + 1,
            hex(raw),
            if ok { "(Prüfsumme stimmt)" } else { "(Prüfsumme falsch)" }
        );
    }

    let led = &dump[0xA0..0xA7];
    let ok = led[6] == checksum(&led[..6]);
    println!(
        "    0xa0 Beleuchtung     {} {}",
        hex(led),
        if ok { "(Prüfsumme stimmt)" } else { "(Prüfsumme falsch)" }
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ")
}
