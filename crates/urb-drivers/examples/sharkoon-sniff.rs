//! Schneidet mit, was die Sharkoon SGM50W von sich aus meldet, ohne zu
//! schreiben.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example sharkoon-sniff -- [sekunden]
//! ```
//!
//! Gibt jeden Eingabebericht des Steuerinterfaces aus, ausser den Antworten auf
//! die eigenen Abfragen. Dazu fragt es jede Sekunde Verbindungsstatus und
//! Ladestand ab und liest den Beleuchtungsblock, und meldet, wenn sich daran
//! etwas aendert. Gedacht, um herauszufinden, ob und wie die Maus Tasten und
//! Schalter an ihrer Unterseite verraet.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use urb_drivers::sharkoon::protocol::{Command, Request, Response};
use urb_drivers::sharkoon::{CONTROL_INTERFACE, PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED, VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

/// Bereich, der gelesen wird: Beleuchtungsblock und die Felder dahinter.
const BLOCK_ADDRESS: u16 = 0xA0;
const BLOCK_LEN: u8 = 10;

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|arg| arg.parse().ok()).unwrap_or(120);

    let Some(transport) = open() else {
        eprintln!("Keine SGM50W gefunden.");
        std::process::exit(1);
    };

    println!("Schneide {seconds} Sekunden lang mit. Es wird nichts geschrieben.");
    let start = Instant::now();
    let mut next_query = Instant::now();
    let mut last_answers: HashMap<(u8, u16), Vec<u8>> = HashMap::new();
    let mut buffer = [0_u8; 64];

    while start.elapsed() < Duration::from_secs(seconds) {
        if Instant::now() >= next_query {
            next_query += Duration::from_secs(1);
            for request in [
                Request::simple(Command::LinkStatus),
                Request::simple(Command::Battery),
                Request::read_flash(BLOCK_ADDRESS, BLOCK_LEN),
            ] {
                if let Err(err) = transport.send_feature_report(request.as_bytes()) {
                    println!("{:>7.1} s  Abfrage abgelehnt: {err}", start.elapsed().as_secs_f32());
                }
                // Etwas Abstand, damit die Antworten nicht ineinanderlaufen
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        let Ok(read) = transport.read_timeout(&mut buffer, 50) else {
            continue;
        };
        if read == 0 {
            continue;
        }
        let report = &buffer[..read];
        let stamp = start.elapsed().as_secs_f32();

        match Response::parse(report) {
            Some(response) if is_own_query(response.command) => {
                let key = (response.command, response.address);
                let content = [&[response.status][..], response.payload()].concat();
                if last_answers.get(&key) != Some(&content) {
                    println!(
                        "{stamp:>7.1} s  Antwort {:02x} @{:02x}: Status {:02x}, Daten {}",
                        response.command,
                        response.address,
                        response.status,
                        hex(response.payload())
                    );
                    last_answers.insert(key, content);
                }
            }
            _ => println!("{stamp:>7.1} s  Bericht von der Maus: {}", hex(report)),
        }
    }
    println!("Ende.");
}

fn is_own_query(command: u8) -> bool {
    [Command::LinkStatus as u8, Command::Battery as u8, Command::ReadFlash as u8].contains(&command)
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
