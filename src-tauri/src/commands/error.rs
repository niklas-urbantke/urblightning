//! Fehler auf dem Weg zur Oberflaeche.
//!
//! `urb_core::Error` ist bewusst nicht serialisierbar: die Fehlerkette gehoert
//! ins Protokoll, nicht ins Fenster. Nach vorn geht nur ein Text, den ein
//! Mensch lesen kann, und ein Kennzeichen fuer den einen Fall, den die
//! Oberflaeche gesondert behandeln muss.

use serde::Serialize;
use urb_core::Error;

/// Was die Oberflaeche ueber einen fehlgeschlagenen Aufruf erfaehrt.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
    /// Wahr, wenn die Geraeteberechtigungen fehlen.
    ///
    /// Die Oberflaeche zeigt dann keinen gewoehnlichen Fehler, sondern die
    /// Anleitung zu den udev-Regeln. Das ist der mit Abstand haeufigste
    /// Stolperstein bei der ersten Einrichtung.
    pub permission_problem: bool,
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let permission_problem = matches!(error, Error::PermissionDenied { .. });
        // Die vollstaendige Ursache bleibt im Protokoll erhalten
        tracing::warn!("Aufruf fehlgeschlagen: {error}");

        Self {
            message: error.to_string(),
            permission_problem,
        }
    }
}

impl CommandError {
    /// Ein Fehler, der nur als Text vorliegt, etwa aus einem Werkzeug wie git.
    pub fn text(message: impl Into<String>) -> Self {
        let message = message.into();
        tracing::warn!("Aufruf fehlgeschlagen: {message}");
        Self { message, permission_problem: false }
    }
}

pub type CommandResult<T> = std::result::Result<T, CommandError>;
