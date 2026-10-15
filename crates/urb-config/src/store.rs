//! Die Ablage: Profile und Einstellungen auf der Platte.

use urb_core::{Error, Profile, Result};

use crate::json_file;
use crate::paths::{sanitize, ConfigPaths};
use crate::settings::AppSettings;

/// Zugriff auf alle gespeicherten Daten der Anwendung.
///
/// Bewusst zustandslos: jeder Aufruf liest oder schreibt frisch. Das kostet
/// wenig, weil Profile klein sind, und erspart eine zweite Wahrheit im
/// Arbeitsspeicher, die mit der Platte auseinanderlaufen kann.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    paths: ConfigPaths,
}

impl ConfigStore {
    pub fn new(paths: ConfigPaths) -> Result<Self> {
        paths.ensure_created()?;
        Ok(Self { paths })
    }

    /// Ablage im Konfigurationsverzeichnis des angemeldeten Nutzers.
    pub fn discover() -> Result<Self> {
        Self::new(ConfigPaths::discover()?)
    }

    pub fn paths(&self) -> &ConfigPaths {
        &self.paths
    }

    // Einstellungen

    /// Liest die Einstellungen. Fehlt die Datei, kommen die Voreinstellungen.
    pub fn load_settings(&self) -> Result<AppSettings> {
        let settings: Option<AppSettings> = json_file::read(&self.paths.settings_file())?;
        Ok(settings.unwrap_or_default().normalized())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        json_file::write(&self.paths.settings_file(), settings)
    }

    // Zuletzt verwendeter Zustand

    /// Der Zustand, den die Anwendung zuletzt eingestellt hatte, falls einer
    /// abgelegt ist.
    pub fn load_last_state(&self) -> Result<Option<Profile>> {
        Ok(json_file::read::<Profile>(&self.paths.last_state_file())?.map(Profile::normalized))
    }

    /// Legt den aktuellen Zustand ab. Wird bei jeder Aenderung gerufen, damit
    /// er einen Neustart uebersteht, ohne dass ein Profil gespeichert wurde.
    pub fn save_last_state(&self, profile: &Profile) -> Result<()> {
        json_file::write(&self.paths.last_state_file(), profile)
    }

    // Profile

    /// Namen aller gespeicherten Profile, alphabetisch sortiert.
    ///
    /// Gelesen wird der Name aus der Datei, nicht aus dem Dateinamen, weil der
    /// Dateiname durch `sanitize` kleingeschrieben und entschaerft wurde.
    pub fn list_profiles(&self) -> Result<Vec<String>> {
        let directory = match std::fs::read_dir(self.paths.profiles_dir()) {
            Ok(directory) => directory,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };

        let mut names = Vec::new();
        for entry in directory.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            // Beschaedigte Einzeldateien duerfen die Liste nicht scheitern lassen
            match json_file::read::<Profile>(&path) {
                Ok(Some(profile)) => names.push(profile.name),
                Ok(None) => {}
                Err(err) => tracing::warn!("Profil {} übersprungen: {err}", path.display()),
            }
        }

        names.sort_by_key(|name| name.to_lowercase());
        Ok(names)
    }

    pub fn load_profile(&self, name: &str) -> Result<Profile> {
        json_file::read::<Profile>(&self.paths.profile_file(name))?
            .map(Profile::normalized)
            .ok_or_else(|| Error::ProfileNotFound(name.to_string()))
    }

    pub fn save_profile(&self, profile: &Profile) -> Result<()> {
        json_file::write(&self.paths.profile_file(&profile.name), profile)
    }

    pub fn delete_profile(&self, name: &str) -> Result<()> {
        json_file::remove(&self.paths.profile_file(name))
    }

    /// Benennt ein Profil um. Der Inhalt bleibt, nur Name und Datei wandern.
    pub fn rename_profile(&self, from: &str, to: &str) -> Result<()> {
        let mut profile = self.load_profile(from)?;
        profile.name = to.to_string();
        self.save_profile(&profile)?;

        // Nur loeschen, wenn das Entschaerfen nicht ohnehin auf dieselbe Datei zeigt
        if sanitize(from) != sanitize(to) {
            self.delete_profile(from)?;
        }
        Ok(())
    }

    pub fn profile_exists(&self, name: &str) -> bool {
        self.paths.profile_file(name).exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::{EffectSettings, Rgb};

    fn store() -> (tempfile::TempDir, ConfigStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(ConfigPaths::rooted(dir.path())).unwrap();
        (dir, store)
    }

    #[test]
    fn settings_fall_back_to_defaults() {
        let (_dir, store) = store();
        assert_eq!(store.load_settings().unwrap(), AppSettings::default());
    }

    #[test]
    fn last_state_is_kept_apart_from_the_profiles() {
        let (_dir, store) = store();
        assert_eq!(store.load_last_state().unwrap(), None);

        let state = Profile::synced("Zuletzt verwendet", EffectSettings::solid(Rgb::new(1, 2, 3)));
        store.save_last_state(&state).unwrap();

        assert_eq!(store.load_last_state().unwrap(), Some(state));
        assert!(store.list_profiles().unwrap().is_empty());
    }

    #[test]
    fn profile_roundtrip_and_listing() {
        let (_dir, store) = store();
        let profile = Profile::synced("Abend", EffectSettings::solid(Rgb::new(255, 80, 0)));
        store.save_profile(&profile).unwrap();

        assert_eq!(store.list_profiles().unwrap(), vec!["Abend".to_string()]);
        assert_eq!(store.load_profile("Abend").unwrap(), profile);
    }

    #[test]
    fn umlauts_survive_the_roundtrip() {
        let (_dir, store) = store();
        store.save_profile(&Profile::new("Büro Grün")).unwrap();

        assert_eq!(store.list_profiles().unwrap(), vec!["Büro Grün".to_string()]);
        assert_eq!(store.load_profile("Büro Grün").unwrap().name, "Büro Grün");
    }

    #[test]
    fn renaming_moves_the_file() {
        let (_dir, store) = store();
        store.save_profile(&Profile::new("Alt")).unwrap();
        store.rename_profile("Alt", "Neu").unwrap();

        assert!(!store.profile_exists("Alt"));
        assert_eq!(store.list_profiles().unwrap(), vec!["Neu".to_string()]);
    }

    #[test]
    fn renaming_to_the_same_file_keeps_the_profile() {
        let (_dir, store) = store();
        store.save_profile(&Profile::new("nacht")).unwrap();
        // "Nacht" und "nacht" landen in derselben Datei
        store.rename_profile("nacht", "Nacht").unwrap();

        assert_eq!(store.list_profiles().unwrap(), vec!["Nacht".to_string()]);
    }

    #[test]
    fn broken_profile_does_not_break_the_listing() {
        let (_dir, store) = store();
        store.save_profile(&Profile::new("Heil")).unwrap();
        std::fs::write(store.paths().profile_file("kaputt"), "{{{").unwrap();

        assert_eq!(store.list_profiles().unwrap(), vec!["Heil".to_string()]);
    }

    #[test]
    fn missing_profile_reports_its_name() {
        let (_dir, store) = store();
        let error = store.load_profile("Fehlt").unwrap_err();
        assert!(matches!(error, Error::ProfileNotFound(name) if name == "Fehlt"));
    }
}
