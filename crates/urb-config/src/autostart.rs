//! Start mit der Anmeldung ueber einen XDG-Autostart-Eintrag.
//!
//! Der Eintrag liegt unter `~/.config/autostart/urblightning.desktop`. Die
//! Arbeitsumgebung startet alles, was dort steht, bei jeder Anmeldung.
//!
//! Bewusst kein systemd-Dienst: bei aktiviertem Linger startet die
//! Nutzerinstanz von systemd mit dem Booten und nicht mit der Anmeldung. Ein
//! Dienst an `default.target` liefe dann ohne grafische Sitzung los und
//! faende weder Fenster noch Leiste.
//!
//! Ob der Autostart eingeschaltet ist, steht in keiner Einstellung, sondern
//! ergibt sich aus der Datei selbst. So kann die Anzeige nicht von der
//! Wirklichkeit abweichen, auch wenn jemand den Eintrag von Hand loescht.

use std::path::{Path, PathBuf};

use urb_core::{Error, Result};

/// Name der Datei im Autostart-Verzeichnis.
const ENTRY_NAME: &str = "urblightning.desktop";

/// Aufrufschalter fuer den Start ohne Fenster.
pub const HIDDEN_ARGUMENT: &str = "--hidden";

/// Der Autostart-Eintrag des angemeldeten Nutzers.
#[derive(Debug, Clone)]
pub struct Autostart {
    entry: PathBuf,
}

impl Autostart {
    /// Das Autostart-Verzeichnis nach XDG, also `$XDG_CONFIG_HOME/autostart`.
    pub fn discover() -> Result<Self> {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| Error::Config("Kein Heimatverzeichnis gefunden".into()))?;
        Ok(Self::in_directory(base.config_dir().join("autostart")))
    }

    /// Eintrag in einem frei gewaehlten Verzeichnis. Fuer Tests.
    pub fn in_directory(directory: impl Into<PathBuf>) -> Self {
        Self { entry: directory.into().join(ENTRY_NAME) }
    }

    pub fn entry(&self) -> &Path {
        &self.entry
    }

    pub fn is_enabled(&self) -> bool {
        self.entry.exists()
    }

    /// Legt den Eintrag an oder ersetzt ihn.
    ///
    /// `program` ist der absolute Pfad des Programms. Mit `hidden` startet die
    /// Anwendung ohne Fenster, nur mit dem Symbol in der Leiste.
    pub fn enable(&self, program: &Path, hidden: bool) -> Result<()> {
        let mut exec = quote_exec_argument(&program.to_string_lossy());
        if hidden {
            exec.push(' ');
            exec.push_str(HIDDEN_ARGUMENT);
        }

        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=urblightning\n\
             Comment=Beleuchtung bei der Anmeldung setzen\n\
             Exec={exec}\n\
             Icon=urblightning\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );

        let directory = self
            .entry
            .parent()
            .ok_or_else(|| Error::Config("Autostart-Eintrag ohne Verzeichnis".into()))?;
        std::fs::create_dir_all(directory)?;
        std::fs::write(&self.entry, content)?;
        Ok(())
    }

    /// Entfernt den Eintrag. Ein bereits fehlender Eintrag gilt als Erfolg.
    pub fn disable(&self) -> Result<()> {
        match std::fs::remove_file(&self.entry) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

/// Setzt ein Argument fuer die Zeile `Exec` in Anfuehrungszeichen.
///
/// Nach der Desktop-Entry-Spezifikation muessen darin Anfuehrungszeichen,
/// Backticks, Dollarzeichen und Rueckstriche mit einem Rueckstrich versehen
/// werden. Der Projektordner auf dem Entwicklungsrechner enthaelt Leerzeichen,
/// ohne Anfuehrungszeichen zerfiele der Pfad in mehrere Argumente.
fn quote_exec_argument(argument: &str) -> String {
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for character in argument.chars() {
        if matches!(character, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_and_disabling_follows_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let autostart = Autostart::in_directory(dir.path().join("autostart"));

        assert!(!autostart.is_enabled());
        autostart.enable(Path::new("/home/nutzer/.local/bin/urblightning"), true).unwrap();
        assert!(autostart.is_enabled());

        autostart.disable().unwrap();
        assert!(!autostart.is_enabled());
        // Zweites Abschalten ist kein Fehler
        autostart.disable().unwrap();
    }

    #[test]
    fn entry_starts_hidden_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let autostart = Autostart::in_directory(dir.path());

        autostart.enable(Path::new("/usr/bin/urblightning"), true).unwrap();
        let content = std::fs::read_to_string(autostart.entry()).unwrap();
        assert!(content.contains("Exec=\"/usr/bin/urblightning\" --hidden\n"));

        autostart.enable(Path::new("/usr/bin/urblightning"), false).unwrap();
        let content = std::fs::read_to_string(autostart.entry()).unwrap();
        assert!(content.contains("Exec=\"/usr/bin/urblightning\"\n"));
    }

    #[test]
    fn paths_with_spaces_and_specials_are_quoted() {
        assert_eq!(quote_exec_argument("/a b/c"), "\"/a b/c\"");
        assert_eq!(quote_exec_argument("/x$y\"z"), "\"/x\\$y\\\"z\"");
    }
}
