//! Frage und Antwort ueber den Steuerkanal eines Razer-Geraets.
//!
//! Beide Richtungen laufen ueber denselben Feature-Report. Geschrieben wird
//! mit `SET_REPORT`, die Antwort holt ein `GET_REPORT` auf derselben Kennung
//! ab. Dazwischen braucht die Firmware einen Moment: fragt man sofort nach,
//! steht in der Antwort noch „beschaeftigt“.
//!
//! Wie lange das dauert, haengt am Kommando. Ein Effekt ist nach wenigen
//! Millisekunden gesetzt, deshalb wird kurz gewartet und notfalls mehrfach
//! nachgefragt, statt pauschal lange zu schlafen.

use std::thread::sleep;
use std::time::Duration;

use urb_core::{Error, Result};

use crate::razer::protocol::{Report, Response, Status};
use crate::transport::hid::HidTransport;

/// Abstand zwischen zwei Nachfragen.
const POLL_INTERVAL: Duration = Duration::from_millis(2);

/// So oft wird nachgefragt, bevor die Antwort als ausgeblieben gilt.
///
/// Zusammen rund hundert Millisekunden. Das ist reichlich fuer ein Geraet am
/// Kabel und faellt nicht ins Gewicht, weil nur der erste Versuch ueblich ist.
const POLL_ATTEMPTS: usize = 50;

/// Schickt einen Bericht und wartet die Quittung ab.
///
/// Gibt die Antwort zurueck, damit Leseanfragen denselben Weg nehmen koennen.
pub fn exchange(transport: &HidTransport, request: &Report) -> Result<Response> {
    transport.send_feature_report(request.as_bytes())?;

    let mut last_status = Status::Timeout;

    for _ in 0..POLL_ATTEMPTS {
        sleep(POLL_INTERVAL);

        let mut buffer = Report::empty_response();
        if transport.get_feature_report(&mut buffer).is_err() {
            continue;
        }

        let Some(response) = Response::parse(&buffer) else {
            continue;
        };
        if !response.answers(request) {
            continue;
        }

        last_status = response.status();
        if last_status.is_pending() {
            continue;
        }
        if last_status.is_ok() {
            return Ok(response);
        }
        break;
    }

    Err(Error::transport(format!(
        "{}: Kommando 0x{:02x}/0x{:02x} {}",
        transport.path(),
        request.command_class(),
        request.command_id(),
        last_status.label()
    )))
}

/// Schickt einen Bericht, ohne auf die Quittung zu warten.
///
/// Nur fuer die Bilder des Direktmodus. Dort zaehlt der Durchsatz, und ein
/// verlorenes Bild wird vom naechsten ohnehin ueberschrieben. Jedes Bild zu
/// quittieren kostete mindestens zwei Millisekunden und begrenzte die
/// Bildrate ohne Not.
pub fn send(transport: &HidTransport, request: &Report) -> Result<()> {
    transport.send_feature_report(request.as_bytes())
}
