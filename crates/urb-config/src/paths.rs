//! Wo urblightning seine Dateien ablegt.
//!
//! Gehalten an die XDG-Konvention, also `~/.config/urblightning`. Die Pfade
//! sind an einer Stelle gebuendelt, damit Tests sie auf ein temporaeres
//! Verzeichnis umbiegen koennen.

use std::path::{Path, PathBuf};

use urb_core::{Error, Result};

/// Verzeichnislayout der Anwendung.
#[derive(Debug, Clone)]
pub struct ConfigPaths {
    root: PathBuf,
}

impl ConfigPaths {
    /// Das echte Konfigurationsverzeichnis des angemeldeten Nutzers.
    pub fn discover() -> Result<Self> {
        let dirs = directories::ProjectDirs::from("de", "urbantke", "urblightning")
            .ok_or_else(|| Error::Config("Kein Heimatverzeichnis gefunden".into()))?;
        Ok(Self::rooted(dirs.config_dir()))
    }

    /// Layout unterhalb eines frei gewaehlten Verzeichnisses. Fuer Tests.
    pub fn rooted(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    /// Der zuletzt verwendete Zustand. Absichtlich kein Profil im Ordner der
    /// Profile, sonst erschiene er in deren Auswahlliste.
    pub fn last_state_file(&self) -> PathBuf {
        self.root.join("last-state.json")
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.root.join("profiles")
    }

    /// Dateipfad eines Profils. Der Name wird entschaerft, damit ein Profil
    /// namens `../../etc/passwd` nicht aus dem Verzeichnis ausbrechen kann.
    pub fn profile_file(&self, name: &str) -> PathBuf {
        self.profiles_dir().join(format!("{}.json", sanitize(name)))
    }

    /// Legt alle benoetigten Verzeichnisse an.
    pub fn ensure_created(&self) -> Result<()> {
        std::fs::create_dir_all(self.profiles_dir())?;
        Ok(())
    }
}

/// Macht aus einem Profilnamen einen unbedenklichen Dateinamen.
///
/// Alles ausser Buchstaben, Ziffern, Bindestrich und Unterstrich wird zu einem
/// Bindestrich. Umlaute bleiben erhalten, weil moderne Dateisysteme damit
/// umgehen koennen und Profilnamen wie "Buero" oder "Gruen" sonst verstuemmelt
/// wuerden.
pub fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();

    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "profil".to_string()
    } else {
        trimmed.to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_keeps_umlauts_but_drops_separators() {
        assert_eq!(sanitize("Buero Gruen"), "buero-gruen");
        assert_eq!(sanitize("Grün"), "grün");
        assert_eq!(sanitize("../../etc/passwd"), "etc-passwd");
        assert_eq!(sanitize("///"), "profil");
        assert_eq!(sanitize(""), "profil");
    }

    #[test]
    fn profile_files_stay_inside_the_profile_directory() {
        let paths = ConfigPaths::rooted("/tmp/urbtest");
        let file = paths.profile_file("../../escape");
        assert!(file.starts_with(paths.profiles_dir()));
    }
}
