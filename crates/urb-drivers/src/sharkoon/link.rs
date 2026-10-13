//! Frage und Antwort ueber das Steuerinterface der SGM50W.
//!
//! Die Anfrage geht als Feature-Report hinaus, die Antwort kommt als
//! Eingabebericht zurueck. Dazwischen koennen andere Berichte eintreffen,
//! etwa von den Medientasten, die dasselbe Interface benutzen. Gewartet wird
//! deshalb auf die erste Antwort, die zur Anfrage passt.
//!
//! Im Funkbetrieb antwortet zuerst der Empfaenger. Schlaeft die Maus, kommt
//! auf Speicherzugriffe eine Fehlermeldung oder gar nichts. Ein paar weitere
//! Versuche reichen dann, sobald die Maus bewegt wird.
//!
//! Ungefragt meldet die Maus nur den Druck auf ihre Beleuchtungstaste. Solche
//! Meldungen werden nicht verworfen, sondern aufgehoben, bis der Treiber sie
//! mit [`take_button_presses`] abholt.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use urb_core::{Error, Result};

use crate::sharkoon::protocol::{Command, Request, Response, PACKET_LEN};
use crate::transport::hid::HidTransport;

/// So lange wird je Versuch auf eine Antwort gewartet.
const RESPONSE_TIMEOUT: Duration = Duration::from_millis(250);

/// So oft wird eine Anfrage wiederholt, bevor aufgegeben wird.
const ATTEMPTS: usize = 3;

/// Kommando der ungefragten Meldung, die ein Druck auf die Beleuchtungstaste
/// an der Unterseite ausloest.
///
/// Am Geraet beobachtet: `09 0a 00 00 00 0a 80 01 01`, in jedem Modus, auch in
/// denen, die die Taste selbst nicht weiterschaltet.
pub const BUTTON_EVENT: u8 = 0x0A;

/// Aufgehobene Tastendruecke je Geraeteknoten.
fn pending_presses() -> &'static Mutex<HashMap<String, usize>> {
    static PRESSES: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
    PRESSES.get_or_init(Default::default)
}

/// Hebt einen Bericht auf, falls er einen Tastendruck meldet.
fn keep_if_button(transport: &HidTransport, report: &[u8]) {
    if let Some(response) = Response::parse(report) {
        if response.command == BUTTON_EVENT {
            *pending_presses().lock().entry(transport.path().to_string()).or_default() += 1;
        }
    }
}

/// Leert den Puffer, damit eine alte Antwort nicht als neue durchgeht.
/// Tastendruecke darin werden dabei aufgehoben.
fn drain(transport: &HidTransport) {
    let mut buffer = [0_u8; 64];
    while let Ok(read @ 1..) = transport.read_timeout(&mut buffer, 0) {
        keep_if_button(transport, &buffer[..read]);
    }
}

/// Wie oft die Beleuchtungstaste seit dem letzten Aufruf gedrueckt wurde.
pub fn take_button_presses(transport: &HidTransport) -> usize {
    drain(transport);
    pending_presses().lock().remove(transport.path()).unwrap_or(0)
}

/// Schickt eine Anfrage und wartet auf die passende Antwort.
///
/// Eine Antwort mit Fehlerstatus wird wiederholt angefragt und erst nach dem
/// letzten Versuch als Fehler gemeldet.
pub fn exchange(transport: &HidTransport, request: &Request) -> Result<Response> {
    let mut last_error = None;

    for _ in 0..ATTEMPTS {
        drain(transport);
        transport.send_feature_report(request.as_bytes())?;

        match await_response(transport, request)? {
            Some(response) if response.is_ok() => return Ok(response),
            Some(response) => {
                last_error = Some(Error::transport(format!(
                    "{}: Kommando 0x{:02x} mit Status 0x{:02x} abgelehnt, schläft die Maus?",
                    transport.path(),
                    response.command,
                    response.status
                )));
            }
            None => {
                last_error = Some(Error::transport(format!(
                    "{}: keine Antwort auf Kommando 0x{:02x}",
                    transport.path(),
                    request.command()
                )));
            }
        }
    }

    Err(last_error.expect("mindestens ein Versuch"))
}

fn await_response(transport: &HidTransport, request: &Request) -> Result<Option<Response>> {
    let deadline = Instant::now() + RESPONSE_TIMEOUT;
    let mut buffer = [0_u8; 64];

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }

        let read = transport.read_timeout(&mut buffer, remaining.as_millis() as i32)?;
        if read < PACKET_LEN {
            continue;
        }
        if let Some(response) = Response::parse(&buffer[..read]) {
            if response.answers(request) {
                return Ok(Some(response));
            }
        }
        keep_if_button(transport, &buffer[..read]);
    }
}

/// Liest einen zusammenhaengenden Bereich des Einstellungsspeichers.
///
/// Zerlegt in Pakete zu zehn Byte, so wie es die Firmware verlangt.
pub fn read_flash(transport: &HidTransport, address: u16, length: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(length);

    while bytes.len() < length {
        let chunk = (length - bytes.len()).min(crate::sharkoon::protocol::MAX_DATA);
        let at = address + bytes.len() as u16;
        let response = exchange(transport, &Request::read_flash(at, chunk as u8))?;

        let payload = response.payload();
        if payload.len() < chunk {
            return Err(Error::transport(format!(
                "{}: bei 0x{at:04x} kamen {} statt {chunk} Byte",
                transport.path(),
                payload.len()
            )));
        }
        bytes.extend_from_slice(&payload[..chunk]);
    }

    Ok(bytes)
}

/// Schreibt bis zu zehn Byte in den Einstellungsspeicher.
///
/// Die Maus quittiert mit einer Antwort auf dasselbe Kommando. Erst die
/// Quittung gilt als Erfolg, ein angenommener Feature-Report allein nicht: im
/// Funkbetrieb nimmt ihn auch der Empfaenger an, wenn die Maus schlaeft.
pub fn write_flash(transport: &HidTransport, address: u16, data: &[u8]) -> Result<()> {
    exchange(transport, &Request::write_flash(address, data)).map(|_| ())
}

/// Ob die Maus gerade mit dem Empfaenger verbunden ist.
///
/// Ueber Kabel antwortet die Maus selbst und meldet sich immer als verbunden.
/// Im Funkbetrieb antwortet der Empfaenger, auch wenn die Maus schlaeft. Ihr
/// Speicher ist dann nicht erreichbar, bis sie bewegt wird.
pub fn is_linked(transport: &HidTransport) -> Result<bool> {
    let response = exchange(transport, &Request::simple(Command::LinkStatus))?;
    Ok(response.payload().first() == Some(&1))
}

/// Wartet, bis die Maus verbunden ist, hoechstens `timeout` lang.
pub fn wait_for_link(transport: &HidTransport, timeout: Duration) -> Result<bool> {
    let deadline = Instant::now() + timeout;
    loop {
        if is_linked(transport)? {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
