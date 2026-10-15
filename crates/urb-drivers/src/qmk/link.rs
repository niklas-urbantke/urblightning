//! Frage und Antwort ueber den Rohkanal von QMK.
//!
//! Die Anfrage geht ueber den Ausgangsendpunkt, die Antwort kommt als
//! Eingabebericht zurueck. Auf diesem Interface meldet die Tastatur sonst
//! nichts, gewartet wird trotzdem auf die passende Antwort.

use std::time::{Duration, Instant};

use urb_core::{Error, Result};

use crate::qmk::protocol::{Request, PACKET_LEN, UNHANDLED};
use crate::transport::hid::HidTransport;

/// So lange wird je Versuch auf eine Antwort gewartet.
const RESPONSE_TIMEOUT: Duration = Duration::from_millis(300);

/// So oft wird eine Anfrage gesendet, bevor aufgegeben wird.
const ATTEMPTS: usize = 2;

/// Schickt eine Anfrage und liefert die 32 Byte der Antwort.
pub fn exchange(transport: &HidTransport, request: &Request) -> Result<[u8; PACKET_LEN]> {
    for _ in 0..ATTEMPTS {
        drain(transport);

        // Die Berichte tragen keine Kennung, deshalb ein fuehrendes Nullbyte
        let mut packet = [0_u8; PACKET_LEN + 1];
        packet[1..].copy_from_slice(request.as_bytes());
        transport.write(&packet)?;

        let deadline = Instant::now() + RESPONSE_TIMEOUT;
        let mut buffer = [0_u8; 64];
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            let read = transport.read_timeout(&mut buffer, remaining.as_millis() as i32)?;
            if read == 0 {
                continue;
            }
            let report = &buffer[..read];
            if report[0] == UNHANDLED {
                return Err(Error::transport(format!(
                    "{}: die Firmware kennt VIA-Kommando 0x{:02x} nicht",
                    transport.path(),
                    request.command()
                )));
            }
            if request.is_answered_by(report) && read >= PACKET_LEN {
                let mut answer = [0_u8; PACKET_LEN];
                answer.copy_from_slice(&report[..PACKET_LEN]);
                return Ok(answer);
            }
        }
    }

    Err(Error::transport(format!(
        "{}: keine Antwort auf VIA-Kommando 0x{:02x}",
        transport.path(),
        request.command()
    )))
}

/// Verwirft Berichte, die noch im Puffer liegen.
fn drain(transport: &HidTransport) {
    let mut buffer = [0_u8; 64];
    while matches!(transport.read_timeout(&mut buffer, 0), Ok(read) if read > 0) {}
}
