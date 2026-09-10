//! Lesen und Schreiben von JSON-Dateien.
//!
//! Geschrieben wird immer ueber eine Nebendatei, die anschliessend an ihren
//! Platz umbenannt wird. Damit bleibt eine bestehende Profildatei heil, wenn
//! die Anwendung mitten im Schreiben abstuerzt oder die Platte voll laeuft.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;
use urb_core::{Error, Result};

/// Liest eine JSON-Datei. Fehlt sie, kommt `Ok(None)` zurueck.
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };

    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|err| Error::Config(format!("{} ist beschaedigt: {err}", path.display())))
}

/// Schreibt eine JSON-Datei unteilbar und gut lesbar formatiert.
pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::Config(format!("{} hat kein Elternverzeichnis", path.display())))?;
    std::fs::create_dir_all(parent)?;

    let raw = serde_json::to_string_pretty(value)
        .map_err(|err| Error::Config(format!("Serialisierung fehlgeschlagen: {err}")))?;

    // Die Nebendatei liegt bewusst im Zielverzeichnis, damit das Umbenennen
    // nicht ueber eine Dateisystemgrenze hinweg passiert und deshalb unteilbar bleibt.
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, raw)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

/// Loescht eine Datei. Ein bereits fehlender Eintrag gilt als Erfolg.
pub fn remove(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("value.json");

        write(&path, &vec![1_u32, 2, 3]).unwrap();
        let loaded: Option<Vec<u32>> = read(&path).unwrap();
        assert_eq!(loaded, Some(vec![1, 2, 3]));
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let loaded: Option<Vec<u32>> = read(&dir.path().join("weg.json")).unwrap();
        assert_eq!(loaded, None);
    }

    #[test]
    fn broken_json_reports_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kaputt.json");
        std::fs::write(&path, "{ das ist kein json").unwrap();

        let result: Result<Option<Vec<u32>>> = read(&path);
        let message = result.unwrap_err().to_string();
        assert!(message.contains("kaputt.json"), "unerwartete Meldung: {message}");
    }

    #[test]
    fn no_leftover_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("value.json");
        write(&path, &42_u32).unwrap();

        assert!(!path.with_extension("json.tmp").exists());
    }
}
