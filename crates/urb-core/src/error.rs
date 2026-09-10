//! Gemeinsamer Fehlertyp fuer alle Schichten.

use crate::device::DeviceId;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Geraet {0} ist nicht angeschlossen")]
    DeviceNotFound(DeviceId),

    #[error("Geraet {device} hat keine Zone mit Index {zone}")]
    ZoneNotFound { device: DeviceId, zone: usize },

    #[error("Geraet {device} unterstuetzt das nicht: {detail}")]
    Unsupported { device: DeviceId, detail: String },

    #[error("Zugriff auf {path} verweigert. Sind die udev-Regeln installiert?")]
    PermissionDenied { path: String },

    #[error("Kommunikation mit der Hardware fehlgeschlagen: {0}")]
    Transport(String),

    #[error("Profil {0} existiert nicht")]
    ProfileNotFound(String),

    #[error("Konfiguration konnte nicht gelesen oder geschrieben werden: {0}")]
    Config(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    pub fn transport(message: impl std::fmt::Display) -> Self {
        Error::Transport(message.to_string())
    }

    pub fn unsupported(device: &DeviceId, detail: impl Into<String>) -> Self {
        Error::Unsupported {
            device: device.clone(),
            detail: detail.into(),
        }
    }
}
