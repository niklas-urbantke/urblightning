//! Setzt probehalber einen Beleuchtungsmodus der Sharkoon SGM50W.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example sharkoon-led -- <modus> [farbe] [tempo] [helligkeit]
//! cargo run -p urb-drivers --example sharkoon-led -- static 0080ff 6 10
//! ```
//!
//! Modi: flow, breathing, static, neon, off, scrolling, colorbreathing.
//! Farbe als sechsstellige Hexzahl, Tempo und Helligkeit als Stufe eins bis
//! zehn.
//!
//! Gedacht, um die Zuordnung der Modi an der Hardware zu pruefen. Geschrieben
//! wird ausschliesslich der siebenbytige Beleuchtungsblock. Nach einigen
//! Sekunden stellt das Werkzeug den vorherigen Block wieder her, ausser es
//! bekommt zusaetzlich `--behalten`.

use std::time::Duration;

use urb_core::Rgb;
use urb_drivers::sharkoon::lighting::{self, Calibration, Lighting, Mode};
use urb_drivers::sharkoon::link::{read_flash, wait_for_link, write_flash};
use urb_drivers::sharkoon::{CONTROL_INTERFACE, PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED, VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

/// So lange bleibt der Probemodus stehen.
const HOLD: Duration = Duration::from_secs(8);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keep = args.iter().any(|arg| arg == "--behalten");
    let args: Vec<&str> = args.iter().map(String::as_str).filter(|arg| *arg != "--behalten").collect();

    let Some(mode) = args.first().and_then(|name| parse_mode(name)) else {
        eprintln!("Modus fehlt oder unbekannt: flow, breathing, static, neon, off, scrolling, colorbreathing");
        std::process::exit(2);
    };
    let color = args.get(1).and_then(|hex| parse_color(hex)).unwrap_or(Rgb::new(0, 0x80, 0xFF));
    let speed = args.get(2).and_then(|value| value.parse().ok()).unwrap_or(6);
    let brightness = args.get(3).and_then(|value| value.parse().ok()).unwrap_or(10);

    let transport = open().unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(1);
    });

    let before = read_block(&transport);
    let Some(decoded) = Lighting::decode(&before, &Calibration::default()) else {
        eprintln!("Vorhandener Block {} passt nicht zur bekannten Belegung, es wird nichts geschrieben.", hex(&before));
        std::process::exit(1);
    };
    println!("Vorher   {}  {decoded:?}", hex(&before));

    let wanted = Lighting { mode, color, speed, brightness };
    write_block(&transport, &wanted.encode(&Calibration::default()));
    let after = read_block(&transport);
    println!("Jetzt    {}  {:?}", hex(&after), Lighting::decode(&after, &Calibration::default()));
    if after != wanted.encode(&Calibration::default()) {
        println!("Achtung: zurückgelesen wird etwas anderes als geschrieben.");
    }

    if keep {
        println!("Bleibt so stehen.");
        return;
    }

    println!("Wird in {} Sekunden zurückgesetzt.", HOLD.as_secs());
    std::thread::sleep(HOLD);
    write_block(&transport, &before);
    println!("Zurück  {}", hex(&read_block(&transport)));
}

fn open() -> Result<HidTransport, String> {
    let context = ProbeContext::new().map_err(|err| err.to_string())?;
    for product_id in [PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED] {
        let filter = InterfaceFilter::new(VENDOR_ID, product_id).with_interface(CONTROL_INTERFACE);
        if let Some(opened) = HidTransport::open_all(&context.hid, &filter).into_iter().next() {
            return opened.map_err(|err| err.to_string());
        }
    }
    Err("Keine SGM50W gefunden.".to_string())
}

/// Im Funkbetrieb schlaeft die Maus schnell ein. Vor jedem Zugriff wird
/// deshalb gewartet, bis sie wieder verbunden ist.
fn ensure_link(transport: &HidTransport) {
    match wait_for_link(transport, Duration::from_millis(300)) {
        Ok(true) => return,
        Ok(false) => println!("Maus schläft, bitte bewegen ..."),
        Err(err) => {
            eprintln!("Verbindungsstatus nicht lesbar: {err}");
            std::process::exit(1);
        }
    }
    match wait_for_link(transport, Duration::from_secs(60)) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("Maus ist nach einer Minute noch nicht wach, Abbruch.");
            std::process::exit(1);
        }
        Err(err) => {
            eprintln!("Verbindungsstatus nicht lesbar: {err}");
            std::process::exit(1);
        }
    }
}

/// So oft wird ein Zugriff wiederholt, wenn die Funkverbindung kurz abreisst.
const RETRIES: usize = 5;

fn read_block(transport: &HidTransport) -> [u8; lighting::LEN] {
    let mut last = None;
    for _ in 0..RETRIES {
        ensure_link(transport);
        match read_flash(transport, lighting::ADDRESS, lighting::LEN) {
            Ok(bytes) => return bytes.try_into().expect("Länge geprüft"),
            Err(err) => last = Some(err),
        }
    }
    eprintln!("Lesen fehlgeschlagen: {}", last.expect("mindestens ein Versuch"));
    std::process::exit(1);
}

fn write_block(transport: &HidTransport, block: &[u8; lighting::LEN]) {
    let mut last = None;
    for _ in 0..RETRIES {
        ensure_link(transport);
        match write_flash(transport, lighting::ADDRESS, block) {
            Ok(()) => return,
            Err(err) => last = Some(err),
        }
    }
    eprintln!("Schreiben fehlgeschlagen: {}", last.expect("mindestens ein Versuch"));
    std::process::exit(1);
}

fn parse_mode(name: &str) -> Option<Mode> {
    Some(match name {
        "flow" => Mode::Flow,
        "breathing" => Mode::Breathing,
        "static" => Mode::Static,
        "neon" => Mode::Neon,
        "off" => Mode::Off,
        "scrolling" => Mode::Scrolling,
        "colorbreathing" => Mode::ColorBreathing,
        _ => return None,
    })
}

fn parse_color(hex: &str) -> Option<Rgb> {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()?;
    (hex.trim_start_matches('#').len() == 6)
        .then(|| Rgb::new((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ")
}
