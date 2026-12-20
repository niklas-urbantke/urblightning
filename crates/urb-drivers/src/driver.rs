//! Die Schnittstelle, die jeder Treiber erfuellt.
//!
//! Die Trennung laeuft entlang der Frage, wer den Effekt rechnet:
//!
//! - [`RgbDevice::apply_effect`] reicht einen Effekt an die Firmware durch. Er
//!   laeuft danach ohne urblightning weiter, auch wenn die Anwendung beendet wird.
//! - [`RgbDevice::write_frame`] schreibt fertig gerechnete Farbwerte. Damit
//!   laesst sich jeder Effekt darstellen, aber nur solange die Anwendung laeuft.
//!
//! Welcher Weg genommen wird, entscheidet nicht der Treiber allein, sondern die
//! Effektmaschine anhand von `DeviceInfo::capabilities`.

use urb_core::{DeviceFrame, DeviceInfo, DeviceModel, EffectSettings, ModelSelection, Result};

/// Ein angeschlossenes, geoeffnetes Beleuchtungsgeraet.
///
/// Die Aufrufe sind nicht nebenlaeufig gedacht. Jedes Geraet gehoert genau
/// einem Besitzer, die Serialisierung uebernimmt die Ebene darueber.
pub trait RgbDevice: Send {
    fn info(&self) -> &DeviceInfo;

    /// Setzt einen Effekt fuer eine Zone in der Firmware.
    ///
    /// Gibt `Error::Unsupported` zurueck, wenn die Firmware diesen Effekt nicht
    /// kennt. Der Aufrufer weicht dann auf [`RgbDevice::write_frame`] aus.
    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()>;

    /// Aendert die eingestellte LED-Anzahl einer Zone.
    ///
    /// Nur bei Zonen sinnvoll, die als `resizable` gemeldet sind: dort haengt
    /// ein Streifen, dessen Laenge nur der Nutzer kennt. Die Voreinstellung
    /// lehnt den Aufruf ab, weil die meisten Geraete eine feste Bestueckung haben.
    fn set_zone_led_count(&mut self, zone_index: usize, _led_count: usize) -> Result<()> {
        Err(urb_core::Error::ZoneNotFound {
            device: self.info().id.clone(),
            zone: zone_index,
        })
    }

    /// Schaltet den Direktmodus scharf oder ab.
    ///
    /// Viele Geraete brauchen dafuer ein eigenes Kommando und nehmen erst
    /// danach Frames an. Treiber ohne Direktmodus geben `Unsupported` zurueck.
    fn set_direct_mode(&mut self, _enabled: bool) -> Result<()> {
        Ok(())
    }

    /// Der Effekt, den das Geraet gerade selbst zeigt, soweit es ihn verraet.
    ///
    /// Wird beim Start gelesen, damit die Oberflaeche den echten Zustand zeigt
    /// statt einer Voreinstellung. Die meisten Geraete geben ihren Zustand
    /// nicht heraus, die Voreinstellung meldet deshalb nichts.
    fn current_effect(&self, _zone_index: usize) -> Option<EffectSettings> {
        None
    }

    /// Effekte, die am Geraet selbst umgestellt wurden, seit zuletzt gefragt
    /// wurde, etwa ueber eine Taste. Je Zone der neue Zustand.
    ///
    /// Wird regelmaessig nach [`RgbDevice::flush`] abgeholt. Geraete, die ihren
    /// Zustand nicht herausgeben, melden nie etwas.
    fn take_external_changes(&mut self) -> Vec<(usize, EffectSettings)> {
        Vec::new()
    }

    /// Schreibt fertige Farbwerte fuer alle Zonen des Geraets.
    fn write_frame(&mut self, frame: &DeviceFrame) -> Result<()>;

    /// Aendert eine Einstellung jenseits der Beleuchtung.
    ///
    /// Der Schluessel stammt aus `DeviceInfo::settings`. Geraete ohne solche
    /// Einstellungen lehnen jeden Aufruf ab.
    fn set_setting(&mut self, key: &str, _value: i64) -> Result<()> {
        Err(urb_core::Error::unsupported(
            &self.info().id,
            format!("Einstellung {key} gibt es hier nicht"),
        ))
    }

    /// Schreibt aufgeschobene Aenderungen.
    ///
    /// Wird regelmaessig aufgerufen, wenn gerade nichts anderes zu tun ist.
    /// Gedacht fuer Geraete, deren Schreibvorgang teuer ist: sie sammeln
    /// Aenderungen und geben sie hier gebuendelt ab, statt bei jeder
    /// Reglerbewegung einzeln zu schreiben.
    ///
    /// Die Voreinstellung tut nichts, weil die meisten Geraete sofort schreiben.
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }

    /// Uebernimmt die aktuellen Einstellungen dauerhaft in den Flash-Speicher.
    ///
    /// Wird nur auf ausdrueckliche Anweisung des Nutzers aufgerufen. Der
    /// Flash-Speicher der Geraete vertraegt nur begrenzt viele Schreibvorgaenge,
    /// deshalb laeuft der Alltagsbetrieb ausschliesslich fluechtig.
    fn persist(&mut self) -> Result<()>;

    /// Bringt das Geraet in einen Zustand, in dem es ohne urblightning
    /// sinnvoll weiterleuchtet. Wird beim Beenden aufgerufen.
    fn release(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Erkennt Geraete eines Herstellers und oeffnet sie.
///
/// Jeder Treiber bringt genau eine Fabrik mit. Die Registrierung sammelt sie
/// ein, damit ein neuer Treiber nur an einer Stelle eingetragen werden muss.
pub trait DriverFactory: Send + Sync {
    /// Kurzname, taucht in `DeviceInfo::driver` und in Protokollmeldungen auf.
    fn name(&self) -> &'static str;

    /// Die Modelle, die dieser Treiber bedient.
    ///
    /// Sie stehen im Katalog, aus dem der Nutzer auswaehlt, was er besitzt.
    /// Der Eintrag beschreibt das Modell und darf deshalb nichts voraussetzen,
    /// was erst am angesteckten Geraet feststeht.
    fn models(&self) -> Vec<DeviceModel>;

    /// Sucht passende Geraete und oeffnet sie.
    ///
    /// Gesucht wird nur nach Modellen, die `context.selection` zulaesst. Ein
    /// Treiber, der nichts findet, gibt eine leere Liste zurueck. Fehler beim
    /// Oeffnen eines einzelnen Geraets werden protokolliert und uebersprungen,
    /// damit ein defektes Geraet nicht die uebrigen blockiert.
    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>>;
}

/// Was eine Fabrik zum Suchen braucht.
pub struct ProbeContext {
    /// Gemeinsamer hidapi-Zustand. Wird einmal angelegt und geteilt, weil das
    /// wiederholte Aufzaehlen aller USB-Geraete sonst spuerbar Zeit kostet.
    pub hid: hidapi::HidApi,
    /// Welche Modelle der Nutzer angekreuzt hat.
    ///
    /// Jede Fabrik fragt sie, bevor sie ein Modell ueberhaupt sucht. Damit
    /// bleibt ein nicht gewaehltes Geraet unberuehrt, auch wenn es steckt.
    pub selection: ModelSelection,
}

impl ProbeContext {
    /// Sucht ohne Einschraenkung, also nach allem, was die Treiber kennen.
    pub fn new() -> Result<Self> {
        Self::with_selection(ModelSelection::Everything)
    }

    pub fn with_selection(selection: ModelSelection) -> Result<Self> {
        let hid = hidapi::HidApi::new()
            .map_err(|err| urb_core::Error::transport(format!("hidapi nicht verfügbar: {err}")))?;
        Ok(Self { hid, selection })
    }

    /// Ob dieses Modell gesucht werden soll.
    pub fn wants(&self, key: &urb_core::ModelKey) -> bool {
        self.selection.allows(key)
    }
}
