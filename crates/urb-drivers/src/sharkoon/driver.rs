//! Treiber fuer die Maus Sharkoon SKILLER SGM50W.
//!
//! # Was ihn von der Trust-Maus unterscheidet
//!
//! **Die SGM50W gibt ihren Zustand heraus.** Ihr Einstellungsspeicher laesst
//! sich lesen, jeder Wert traegt eine eigene Pruefsumme. Der Treiber liest den
//! Beleuchtungsblock beim Oeffnen und schreibt danach nur diesen Block zurueck.
//! DPI-Stufen, Abfragerate und Tastenbelegung bleiben, wie die Maus sie hat,
//! urblightning muss sie weder kennen noch fuehren.
//!
//! **Jede Aenderung landet trotzdem im Dauerspeicher.** Einen fluechtigen Weg
//! gibt es nicht. Der Treiber sammelt Aenderungen deshalb und schreibt erst,
//! wenn eine Weile Ruhe war, genau wie bei der Trust-Maus.
//!
//! **Im Funkbetrieb schlaeft die Maus schnell ein.** Dann antwortet nur der
//! Empfaenger, ihr Speicher ist nicht erreichbar. Eine aufgeschobene Aenderung
//! bleibt in diesem Fall liegen und wird geschrieben, sobald die Maus bewegt
//! wird. Eine Fehlermeldung waere hier irrefuehrend: am Geraet ist nichts
//! kaputt, es wartet nur.

use std::time::{Duration, Instant};

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, DeviceModel, EffectKind,
    EffectSettings, Error, ModelKey, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::sharkoon::lighting::{
    self, button_next, effect_kind, firmware_mode, firmware_preset, firmware_steps_itself,
    fraction_from_level, level_from_fraction, Calibration, Lighting, Mode,
};
use crate::sharkoon::link::{
    is_linked, read_flash, take_button_presses, wait_for_link, write_flash,
};
use crate::sharkoon::{
    CONTROL_INTERFACE, PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED, VENDOR_ID,
};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "sharkoon-sgm50w";

/// Wie lange Ruhe herrschen muss, bevor gesammelte Aenderungen geschrieben werden.
const SETTLE_DELAY: Duration = Duration::from_millis(700);

/// Mindestabstand zwischen zwei Versuchen, eine schlafende Maus zu erreichen.
///
/// Ohne ihn wuerde bei jedem Takt des Hintergrundfadens erneut gefragt, und
/// jede Frage kostet bis zu einer dreiviertel Sekunde Wartezeit.
const ASLEEP_RETRY: Duration = Duration::from_secs(2);

/// Abstand, in dem der Beleuchtungsblock nachgelesen wird.
///
/// Die Maus laesst sich mit ihrer Taste auf der Unterseite umstellen und legt
/// den neuen Modus im selben Block ab. Lesen kostet den Dauerspeicher nichts,
/// und ein Paket ist in wenigen Millisekunden beantwortet. Schlaeft die Maus,
/// antwortet nur der Empfaenger, gelesen wird dann erst nach dem Aufwachen.
const POLL_INTERVAL: Duration = Duration::from_secs(3);

/// Wie lange nach einer am Geraet erkannten Umstellung ein Tastendruck noch
/// dieser Umstellung zugerechnet wird.
///
/// Die Firmware schreibt den neuen Modus und meldet den Tastendruck fast
/// gleichzeitig. Liest der Treiber dazwischen nach, sieht er schon den neuen
/// Modus, bevor er vom Druck erfaehrt. Am Geraet beobachtet: nach Fliessen
/// stand dann schon Neon da, und die erweiterte Runde riss ab.
const PRESS_WINDOW: Duration = Duration::from_secs(2);

/// Wartezeit vor dem eigenen Schreibvorgang nach einem Druck auf Fliessen.
///
/// Die Firmware schreibt dort selbst Neon. Der eigene Block muss danach
/// ankommen, sonst bliebe Neon stehen. Bei allen anderen Schritten schreibt
/// die Firmware nichts, dort wird sofort geschrieben.
const FIRMWARE_GRACE: Duration = Duration::from_millis(300);

/// So lange wird beim Beenden auf eine schlafende Maus gewartet.
///
/// Beim Abmelden und Herunterfahren bleibt nicht beliebig Zeit. Wer die
/// Anwendung beendet, hat die Maus aber meist gerade bewegt.
const RELEASE_WAIT: Duration = Duration::from_secs(2);

/// Was angenommen wird, wenn die Maus beim Start schlaeft und ihr Block sich
/// nicht lesen laesst: der Auslieferungszustand.
const FACTORY_LIGHTING: Lighting = Lighting {
    mode: Mode::Neon,
    color: urb_core::Rgb::new(0xFF, 0, 0),
    speed: 6,
    brightness: 6,
};

pub struct SharkoonMouseFactory;

impl DriverFactory for SharkoonMouseFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        vec![DeviceModel::usb(
            DRIVER_NAME,
            VENDOR_ID,
            PRODUCT_SGM50W_RECEIVER,
            "Sharkoon SKILLER SGM50W",
            "Sharkoon",
            DeviceKind::Mouse,
        )
        .with_usb(VENDOR_ID, PRODUCT_SGM50W_WIRED)
        .with_note(
            "Im Funkbetrieb schläft die Maus nach wenigen Sekunden ein. urblightning verfolgt \
             die Runde ihrer Beleuchtungstaste, solange es läuft.",
        )]
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();

        // Beide Kennungen gehoeren zu einem Geraet, der Katalog fuehrt es
        // deshalb unter der des Empfaengers
        if !context.wants(&ModelKey::usb(DRIVER_NAME, VENDOR_ID, PRODUCT_SGM50W_RECEIVER)) {
            return Vec::new();
        }

        for product_id in [PRODUCT_SGM50W_RECEIVER, PRODUCT_SGM50W_WIRED] {
            let filter =
                InterfaceFilter::new(VENDOR_ID, product_id).with_interface(CONTROL_INTERFACE);

            for opened in HidTransport::open_all(&context.hid, &filter) {
                match opened {
                    Ok(transport) => {
                        let index = devices.len();
                        devices.push(Box::new(Sgm50w::new(transport, product_id, index)));
                    }
                    Err(err) => tracing::warn!("Sharkoon SGM50W nicht erreichbar: {err}"),
                }
            }
        }

        devices
    }
}

pub struct Sgm50w {
    transport: HidTransport,
    info: DeviceInfo,
    /// Der Block, wie er zuletzt in der Maus stand. `None`, wenn sie beim
    /// Start schlief und er sich nicht lesen liess.
    written: Option<[u8; lighting::LEN]>,
    /// Die Beleuchtung, die in die Maus soll.
    wanted: Lighting,
    /// Umrechnung der Farben auf die Leuchtdioden.
    calibration: Calibration,
    /// Wann der vorgemerkte Block frühestens geschrieben wird. `None`, wenn
    /// nichts aussteht.
    write_at: Option<Instant>,
    /// Zeitpunkt, zu dem die Maus zuletzt schlafend angetroffen wurde.
    asleep_since: Option<Instant>,
    /// Zeitpunkt des letzten Nachlesens.
    last_poll: Instant,
    /// Der Block hat sich am Geraet geaendert und das ist noch nicht gemeldet.
    changed_on_device: bool,
    /// Die Beleuchtung vor der letzten am Geraet erkannten Umstellung, mit
    /// dem Zeitpunkt der Erkennung. Siehe [`PRESS_WINDOW`].
    before_device_change: Option<(Lighting, Instant)>,
    /// Zuletzt gewaehlte Farbe, Tempo und Helligkeit fuer Statisch und Atmen.
    ///
    /// Im Block stehen sie nicht verlaesslich: schaltet die Taste durch die
    /// Modi der Firmware, setzt diese die Farbe auf ihr Rot zurueck. Ohne
    /// eigene Merkfaehigkeit kaeme Statisch in der erweiterten Runde rot
    /// zurueck, am Geraet beobachtet.
    chosen: Option<Lighting>,
}

impl Sgm50w {
    fn new(transport: HidTransport, product_id: u16, index: usize) -> Self {
        let calibration = Calibration::default();
        let written = read_current(&transport);
        let decoded = written.and_then(|block| Lighting::decode(&block, &calibration));
        let wanted = decoded.unwrap_or(FACTORY_LIGHTING);
        let chosen = decoded.filter(|lighting| uses_color(lighting.mode));

        Self {
            transport,
            info: build_device_info(product_id, index),
            written,
            wanted,
            calibration,
            write_at: None,
            asleep_since: None,
            last_poll: Instant::now(),
            changed_on_device: false,
            before_device_change: None,
            chosen,
        }
    }

    /// Liest den Block nach und merkt sich, wenn er sich am Geraet geaendert hat.
    ///
    /// Fehler werden nur protokolliert. Beim Einschlafen und Aufwachen gehen
    /// einzelne Anfragen verloren, das ist kein Grund fuer eine Meldung in der
    /// Oberflaeche.
    fn poll(&mut self) {
        self.last_poll = Instant::now();
        if !matches!(is_linked(&self.transport), Ok(true)) {
            return;
        }

        let block: [u8; lighting::LEN] =
            match read_flash(&self.transport, lighting::ADDRESS, lighting::LEN)
                .map(<[u8; lighting::LEN]>::try_from)
            {
                Ok(Ok(block)) => block,
                Ok(Err(_)) => return,
                Err(err) => {
                    tracing::debug!("Sharkoon SGM50W: Nachlesen fehlgeschlagen: {err}");
                    return;
                }
            };

        // Ein Tastendruck, der waehrend des Lesens eingetroffen ist, gehoert zu
        // genau dieser Aenderung. Er wird verarbeitet, das Gelesene verworfen:
        // das naechste Nachlesen prueft das Ergebnis
        let presses = take_button_presses(&self.transport);
        if presses > 0 {
            for _ in 0..presses {
                self.on_button_press();
            }
            return;
        }

        if Some(block) == self.written {
            return;
        }
        let Some(lighting) = Lighting::decode(&block, &self.calibration) else {
            tracing::warn!("Sharkoon SGM50W: Beleuchtungsblock unbekannt aufgebaut: {block:02x?}");
            return;
        };

        tracing::info!("Sharkoon SGM50W: am Gerät umgestellt auf {:?}", lighting.mode);
        self.before_device_change = Some((self.wanted, Instant::now()));
        self.written = Some(block);
        self.wanted = lighting;
        self.changed_on_device = true;
    }

    /// Verfolgt die Runde der Beleuchtungstaste und fuehrt sie fort, wo die
    /// Firmware es nicht tut.
    ///
    /// Die Runde steht in [`button_next`]. Jeder Druck wird einzeln
    /// verarbeitet, auch die Schritte, die die Firmware selbst erledigt: deren
    /// Ergebnis ist bekannt ([`firmware_preset`]), der Treiber muss nicht erst
    /// nachlesen. Das haelt die Runde auch bei schnellem Druecken beisammen.
    ///
    /// Gibt zurueck, ob sich etwas geaendert hat.
    fn on_button_press(&mut self) -> bool {
        // Hat das Nachlesen die Umstellung durch genau diesen Druck schon
        // gesehen, zaehlt der Zustand davor
        let base = match self.before_device_change.take() {
            Some((before, seen))
                if seen.elapsed() < PRESS_WINDOW
                    && button_next(before.mode) == Some(self.wanted.mode) =>
            {
                before
            }
            _ => self.wanted,
        };
        let Some(next_mode) = button_next(base.mode) else {
            return false;
        };
        let preset = firmware_preset(next_mode)
            .and_then(|block| Lighting::decode(&block, &self.calibration).map(|lighting| (block, lighting)));

        match preset {
            // Diesen Schritt geht die Firmware selbst. Nur wenn noch ein eigener
            // Block aussteht, steht sie nicht dort, wo der Treiber sie vermutet,
            // dann wird geschrieben.
            Some((block, lighting)) if firmware_steps_itself(base.mode) && self.write_at.is_none() => {
                self.wanted = lighting;
                self.written = Some(block);
            }
            Some((_, lighting)) => {
                self.wanted = lighting;
                self.write_at = Some(Instant::now());
            }
            None => {
                let template = self.chosen.unwrap_or(Lighting {
                    mode: next_mode,
                    color: base.color,
                    speed: 6,
                    brightness: lighting::LEVELS as u8,
                });
                let delay = if base.mode == Mode::Flow && self.write_at.is_none() {
                    FIRMWARE_GRACE
                } else {
                    Duration::ZERO
                };
                self.wanted = Lighting { mode: next_mode, ..template };
                self.write_at = Some(Instant::now() + delay);
            }
        }

        tracing::info!("Sharkoon SGM50W: Taste, weiter mit {:?}", self.wanted.mode);
        self.changed_on_device = true;
        true
    }

    /// Merkt einen Schreibvorgang vor, wenn der Block sich vom geschriebenen
    /// unterscheidet. Spart beim Laden eines Profils einen ueberfluessigen
    /// Schreibvorgang in den Dauerspeicher.
    fn update_pending(&mut self) {
        let block = self.wanted.encode(&self.calibration);
        self.write_at = (Some(block) != self.written).then(|| Instant::now() + SETTLE_DELAY);
    }

    /// Schreibt den gewuenschten Block, falls die Maus erreichbar ist.
    ///
    /// Gibt `Ok(false)` zurueck, wenn sie schlaeft. Die Aenderung bleibt dann
    /// vorgemerkt.
    fn write_now(&mut self) -> Result<bool> {
        if !is_linked(&self.transport)? {
            self.asleep_since = Some(Instant::now());
            tracing::debug!("Sharkoon SGM50W schläft, Beleuchtung wird später geschrieben");
            return Ok(false);
        }

        let block = self.wanted.encode(&self.calibration);
        tracing::debug!("Sharkoon SGM50W: Beleuchtungsblock {block:02x?}");
        if let Err(err) = write_flash(&self.transport, lighting::ADDRESS, &block) {
            // Zwischen Pruefung und Schreiben kann die Maus einschlafen, am
            // Geraet beobachtet als "keine Antwort auf Kommando 0x07". Dann
            // gilt sie als schlafend, die Aenderung bleibt vorgemerkt. Ein
            // Fehler ist es nur, wenn sie wach ist und trotzdem ablehnt.
            if matches!(is_linked(&self.transport), Ok(true)) {
                return Err(err);
            }
            self.asleep_since = Some(Instant::now());
            tracing::debug!("Sharkoon SGM50W beim Schreiben eingeschlafen, später erneut");
            return Ok(false);
        }

        self.written = Some(block);
        self.write_at = None;
        self.asleep_since = None;
        Ok(true)
    }
}

/// Modi, die die gewaehlte Farbe zeigen. Alle anderen erzeugen ihre Farben
/// selbst.
fn uses_color(mode: Mode) -> bool {
    matches!(mode, Mode::Static | Mode::Breathing)
}

/// Liest den Beleuchtungsblock, sofern die Maus wach ist und er zur bekannten
/// Belegung passt.
fn read_current(transport: &HidTransport) -> Option<[u8; lighting::LEN]> {
    if !is_linked(transport).ok()? {
        tracing::info!("Sharkoon SGM50W schläft beim Start, Beleuchtung unbekannt");
        return None;
    }
    let block: [u8; lighting::LEN] =
        read_flash(transport, lighting::ADDRESS, lighting::LEN).ok()?.try_into().ok()?;
    if Lighting::decode(&block, &Calibration::default()).is_none() {
        tracing::warn!("Sharkoon SGM50W: Beleuchtungsblock unbekannt aufgebaut: {block:02x?}");
        return None;
    }
    Some(block)
}

impl RgbDevice for Sgm50w {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()> {
        if zone_index != 0 {
            return Err(Error::ZoneNotFound { device: self.info.id.clone(), zone: zone_index });
        }

        let mode = firmware_mode(effect.kind).ok_or_else(|| {
            Error::unsupported(
                &self.info.id,
                format!(
                    "Effekt {} kann die Maus nicht, und gerechnete Effekte gibt es hier nicht",
                    effect.kind.label()
                ),
            )
        })?;

        self.wanted = Lighting {
            mode,
            color: effect.color(0),
            speed: level_from_fraction(effect.speed),
            brightness: level_from_fraction(effect.brightness),
        };
        if uses_color(mode) {
            self.chosen = Some(self.wanted);
        }

        self.update_pending();
        Ok(())
    }

    fn current_effect(&self, zone_index: usize) -> Option<EffectSettings> {
        // Schlief die Maus beim Start, ist ihr Zustand unbekannt. Dann lieber
        // nichts melden als den angenommenen Auslieferungszustand.
        if zone_index != 0 || self.written.is_none() {
            return None;
        }
        Some(
            EffectSettings {
                kind: effect_kind(self.wanted.mode)?,
                colors: vec![self.wanted.color],
                speed: fraction_from_level(self.wanted.speed),
                brightness: fraction_from_level(self.wanted.brightness),
                ..EffectSettings::default()
            }
            .normalized(),
        )
    }

    fn take_external_changes(&mut self) -> Vec<(usize, EffectSettings)> {
        if !std::mem::take(&mut self.changed_on_device) {
            return Vec::new();
        }
        // Farbatmen hat kein Gegenstueck unter den Effekten und bleibt ungemeldet
        self.current_effect(0).map(|effect| vec![(0, effect)]).unwrap_or_default()
    }

    fn flush(&mut self) -> Result<()> {
        for _ in 0..take_button_presses(&self.transport) {
            self.on_button_press();
        }

        let Some(due) = self.write_at else {
            // Nichts zu schreiben: Gelegenheit, nach Aenderungen am Geraet zu sehen
            if self.last_poll.elapsed() >= POLL_INTERVAL {
                self.poll();
            }
            return Ok(());
        };
        if Instant::now() < due {
            return Ok(());
        }
        if self.asleep_since.is_some_and(|asleep| asleep.elapsed() < ASLEEP_RETRY) {
            return Ok(());
        }

        tracing::debug!("Sharkoon SGM50W: schreibe Beleuchtung in den Dauerspeicher");
        self.write_now().map(|_| ())
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled {
            return Err(Error::unsupported(
                &self.info.id,
                "Die Maus kennt keinen Direktmodus, jedes Bild wäre ein Schreibvorgang im Dauerspeicher",
            ));
        }
        Ok(())
    }

    fn write_frame(&mut self, _frame: &DeviceFrame) -> Result<()> {
        Err(Error::unsupported(&self.info.id, "Die Maus nimmt keine einzelnen Bilder entgegen"))
    }

    fn persist(&mut self) -> Result<()> {
        // Jeder Schreibvorgang ist ohnehin dauerhaft. Hier wird nur nicht
        // gewartet, sondern sofort geschrieben, was noch aussteht.
        if self.write_at.is_none() {
            return Ok(());
        }
        if self.write_now()? {
            Ok(())
        } else {
            Err(Error::transport("Die Maus schläft. Bitte bewegen und erneut sichern."))
        }
    }

    fn release(&mut self) -> Result<()> {
        // Statisch und Atmen schaltet die Taste der Maus nicht weiter. Ohne
        // urblightning, das die Runde dort fortfuehrt, waere sie wirkungslos.
        // Beim Beenden geht es deshalb auf Neon, dort schaltet die Firmware
        // selbst. Die gewaehlte Farbe bleibt im Profil der Anwendung erhalten.
        if uses_color(self.wanted.mode) {
            let neon = firmware_preset(Mode::Neon)
                .and_then(|block| Lighting::decode(&block, &self.calibration));
            if let Some(neon) = neon {
                tracing::info!("Sharkoon SGM50W: beim Beenden auf Farbwechsel, damit die Taste wirkt");
                self.wanted = neon;
                self.write_at = Some(Instant::now());
            }
        }

        // Aufgeschobene Aenderungen sollen beim Beenden nicht verlorengehen
        if self.write_at.is_some() {
            let _ = wait_for_link(&self.transport, RELEASE_WAIT);
            if !self.write_now()? {
                tracing::warn!("Sharkoon SGM50W schläft beim Beenden, letzte Änderung geht verloren");
            }
        }
        Ok(())
    }
}

fn build_device_info(product_id: u16, index: usize) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_ID, product_id, index),
        name: "Sharkoon SKILLER SGM50W".to_string(),
        vendor: "Sharkoon".to_string(),
        kind: DeviceKind::Mouse,
        driver: DRIVER_NAME.to_string(),
        transport: "hidraw".to_string(),
        zones: vec![Zone::single(0, "Beleuchtung")],
        capabilities: Capabilities {
            controllable: true,
            hardware_effects: vec![
                EffectKind::Off,
                EffectKind::Static,
                EffectKind::Breathing,
                EffectKind::ColorCycle,
                EffectKind::ColorBreathing,
                EffectKind::Wave,
                EffectKind::Rainbow,
            ],
            // Kein Direktmodus: jedes Bild waere ein Schreibvorgang im Flash
            direct_mode: false,
            per_zone_color: false,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            always_persistent: true,
            // Das Lauflicht laeuft an der Maus durch alle Farben
            self_colored_effects: vec![EffectKind::Wave],
            device_effects: Vec::new(),
            min_frame_interval_ms: 0,
            firmware_palette: None,
        },
        note: Some(
            concat!(
                "Jede Änderung landet im Dauerspeicher der Maus, sie wird darum erst nach einer ",
                "kurzen Pause geschrieben. Schläft die Maus, wartet die Änderung, bis sie ",
                "bewegt wird. Welle steuert das Lauflicht der Firmware an. Die Taste an der ",
                "Maus schaltet von sich aus nur Farbwechsel, Farbatmen, Welle und Regenbogen ",
                "durch. Solange urblightning läuft, kommen Statisch und Atmen dazu. Wird ",
                "urblightning beendet, während Statisch oder Atmen eingestellt ist, wechselt die ",
                "Maus auf Farbwechsel, damit ihre Taste weiter funktioniert. Ob der Schalter an ",
                "der Unterseite das Licht abschaltet, meldet die Maus nicht."
            )
            .to_string(),
        ),
        settings: Vec::new(),
    }
}
