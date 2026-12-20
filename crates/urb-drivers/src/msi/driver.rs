//! Treiber fuer MSI-Mainboards mit Mystic-Light-Beleuchtung.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, DeviceModel, EffectKind,
    EffectSettings, Error, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::ene::DramSet;
use crate::msi::protocol::{
    native_mode, BoardProfile, ConfigPacket, MsiZone, PerLedPacket, BOARDS, CONFIG_LEN,
    REPORT_CONFIG, SYNC_MODE_STRIP_LIMIT,
};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "msi-mystic-light";

const VENDOR_MSI: u16 = 0x1462;

/// Katalogeintrag der Speicherriegel. Sie haengen am SMBus und haben keine
/// USB-Kennung, brauchen also einen eigenen Schluessel.
const DRAM_MODEL_KEY: &str = "ene-dram";

// Welche Boards angesprochen werden, steht in `BOARDS` im Protokollmodul.
// Die eigentliche Pruefung ist die Laenge des Konfigurationspakets, das das
// Board zurueckliefert. Die Liste begrenzt nur, welche Geraete ueberhaupt
// angesprochen werden, damit ein unbekanntes MSI-Geraet nicht versehentlich
// Pakete zugeschickt bekommt.

/// Kuerzester Abstand zwischen zwei Direktmodus-Paketen.
///
/// Die Firmware verschluckt Pakete, wenn sie schneller kommen. Der Wert
/// begrenzt die Effektmaschine auf gut sechzig Bilder je Sekunde, was fuer
/// sechs Onboard-Punkte und zwei Streifen mehr als ausreicht.
const MIN_FRAME_INTERVAL_MS: u32 = 15;

/// Pause nach jedem eigenen Paket eines Streifens im Direktmodus.
const STRIP_PACKET_PAUSE: std::time::Duration = std::time::Duration::from_millis(13);

pub struct MysticLightFactory;

impl DriverFactory for MysticLightFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        let mut models: Vec<DeviceModel> = BOARDS
            .iter()
            .map(|board| {
                DeviceModel::usb(DRIVER_NAME, VENDOR_MSI, board.product_id, board.model, "MSI", DeviceKind::Motherboard)
            })
            .collect();

        models.push(
            DeviceModel::raw(DRIVER_NAME, DRAM_MODEL_KEY, "RGB-Speicherriegel (ENE)", "ENE", DeviceKind::Memory)
                .with_note(
                    "Riegel mit ENE-Baustein am SMBus, etwa T-Force Delta. Sie erscheinen als \
                     zusätzliche Zonen des Mainboards. Nur ankreuzen, wenn kein zweites Programm \
                     am SMBus arbeitet: OpenRGB und urblightning stören sich dort.",
                ),
        );
        models
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();
        // Die Speicherriegel stecken im ersten erkannten Board
        let mut dram = None;
        let mut dram_searched = false;
        let wants_dram = context.wants(&urb_core::ModelKey::from_raw(DRAM_MODEL_KEY));

        for board in &BOARDS {
            if !context.wants(&urb_core::ModelKey::usb(DRIVER_NAME, VENDOR_MSI, board.product_id)) {
                continue;
            }
            let filter = InterfaceFilter::new(VENDOR_MSI, board.product_id);
            for (index, opened) in HidTransport::open_all(&context.hid, &filter).into_iter().enumerate() {
                let transport = match opened {
                    Ok(transport) => transport,
                    Err(err) => {
                        tracing::warn!("Mystic Light nicht erreichbar: {err}");
                        continue;
                    }
                };

                if wants_dram && !dram_searched {
                    dram = DramSet::discover();
                    dram_searched = true;
                }

                match MysticLightDevice::open(transport, board, index, dram.take()) {
                    Ok(device) => devices.push(Box::new(device)),
                    Err(err) => tracing::warn!("Mystic Light übersprungen: {err}"),
                }
            }
        }

        devices
    }
}

pub struct MysticLightDevice {
    transport: HidTransport,
    info: DeviceInfo,
    /// Bestueckung des Boards: Zonen und ihre Plaetze im Direktmodus.
    board: &'static BoardProfile,
    /// Ob der Zustand der Zonen vom Board gelesen wurde. Falsch, wenn es beim
    /// Start noch im Direktmodus stand, dann ist er unbekannt.
    state_known: bool,
    /// Der Zustand, den urblightning auf dem Board sehen will.
    desired: ConfigPacket,
    /// Der letzte Zustand vor dem Umschalten in den Direktmodus. Beim Beenden
    /// wird er wiederhergestellt, damit das Board nicht dunkel bleibt.
    before_direct: Option<ConfigPacket>,
    direct_mode: bool,
    /// Die Speicherriegel, als Zonen hinter denen des Boards.
    dram: Option<DramSet>,
    /// Der eingebaute Effekt je Riegel, beim Start gelesen und danach
    /// nachgefuehrt. Lesen kostet am SMBus Zeit und braucht Schreibzugriff.
    dram_effects: Vec<Option<EffectSettings>>,
}

/// Wohin ein Zonenindex des Geraets fuehrt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Board(MsiZone),
    /// Index des Speicherriegels.
    Dram(usize),
}

impl MysticLightDevice {
    fn open(
        transport: HidTransport,
        board: &'static BoardProfile,
        index: usize,
        mut dram: Option<DramSet>,
    ) -> Result<Self> {
        let model = board.model;
        // Die Paketlaenge ist das eigentliche Erkennungsmerkmal der Protokollvariante
        let current = read_config(&transport)?;

        // Die Versionsabfrage laeuft ueber den Interrupt-Endpunkt und antwortet
        // nicht auf jedem Board. Eine Null bedeutet deshalb nicht Version null,
        // sondern dass keine brauchbare Antwort kam. Abgelehnt wird nur bei
        // einer gelesenen, zu niedrigen Version. Die eigentliche Absicherung
        // ist ohnehin die Paketlaenge: sie hat die Protokollvariante oben
        // bereits bestaetigt.
        match read_firmware_version(&transport) {
            Some(version) if version >= board.minimum_firmware => {
                tracing::debug!("{model}: Firmware-Version {version}");
            }
            Some(version) if version > 0 => {
                return Err(Error::transport(format!(
                    "{model}: Firmware-Version {version} ist zu alt, benötigt wird mindestens {}",
                    board.minimum_firmware
                )));
            }
            _ => tracing::debug!("{model}: Firmware-Version nicht auslesbar, wird übergangen"),
        }

        // Wurde urblightning zuletzt beendet, ohne das Board freizugeben, steht
        // es noch im Direktmodus. Dieser Zustand taugt weder als Vorlage noch
        // als Quelle der Streifenlaengen: dort stehen die Hoechstwerte 200 und
        // 240, die die Firmware fuer eigene Pakete verlangt. Am B650 EDGE
        // erschienen so 240 LEDs, und das Verlassen des Direktmodus stellte
        // ihn wieder her, das Board blieb dunkel.
        let left_armed = current.is_direct_mode();
        if left_armed {
            tracing::info!("{model}: stand noch im Direktmodus, der gelesene Zustand wird verworfen");
        }
        let known = if left_armed { None } else { Some(&current) };
        let dram_leds: Vec<usize> = dram
            .as_ref()
            .map(|set| set.modules().iter().map(|module| module.led_count).collect())
            .unwrap_or_default();
        let info = build_device_info(board, index, known, &dram_leds);
        let desired = if left_armed { ConfigPacket::blank(board) } else { current };
        let dram_effects = match dram.as_mut() {
            Some(set) => (0..dram_leds.len()).map(|module| set.read_effect(module)).collect(),
            None => Vec::new(),
        };

        Ok(Self {
            transport,
            info,
            board,
            state_known: !left_armed,
            desired,
            before_direct: None,
            direct_mode: false,
            dram,
            dram_effects,
        })
    }

    /// Schreibt den gewuenschten Zustand auf das Board.
    ///
    /// Geschrieben wird zweimal: erst der aktuelle Zustand des Boards, dann der
    /// neue. Die Herstellersoftware macht es genauso, und ohne die erste
    /// Sendung verschluckt die Firmware Aenderungen gelegentlich.
    fn write_config(&mut self, save: bool) -> Result<()> {
        if let Ok(mut current) = read_config(&self.transport) {
            current.set_save(save);
            self.transport.send_feature_report(current.as_bytes())?;
        }

        self.desired.set_save(save);
        let result = self.transport.send_feature_report(self.desired.as_bytes());
        // Das Flash-Kennzeichen darf nie im Zustand haengen bleiben
        self.desired.set_save(false);
        result
    }

    fn slot(&self, zone_index: usize) -> Result<Slot> {
        let board_zones = self.board.zones.len();
        if let Some(zone) = self.board.zones.get(zone_index) {
            return Ok(Slot::Board(*zone));
        }
        let module = zone_index - board_zones;
        if module < self.dram_effects.len() {
            return Ok(Slot::Dram(module));
        }
        Err(Error::ZoneNotFound {
            device: self.info.id.clone(),
            zone: zone_index,
        })
    }

    fn zone_for_index(&self, zone_index: usize) -> Result<MsiZone> {
        match self.slot(zone_index)? {
            Slot::Board(zone) => Ok(zone),
            Slot::Dram(_) => Err(Error::unsupported(&self.info.id, "Speicherriegel sind keine Board-Zone")),
        }
    }

    fn dram(&mut self) -> Result<&mut DramSet> {
        let id = self.info.id.clone();
        self.dram
            .as_mut()
            .ok_or_else(|| Error::unsupported(&id, "Keine Speicherriegel erkannt"))
    }

    /// Die eingestellten Streifenlaengen der beiden adressierbaren Header.
    fn strip_lengths(&self) -> [usize; 2] {
        let length_of = |zone: MsiZone| {
            self.info
                .zones
                .iter()
                .find(|candidate| self.board.zones.get(candidate.index) == Some(&zone))
                .map(|candidate| candidate.led_count)
                .unwrap_or(0)
        };
        [length_of(MsiZone::JRainbow1), length_of(MsiZone::JRainbow2)]
    }
}

impl RgbDevice for MysticLightDevice {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()> {
        let zone = match self.slot(zone_index)? {
            Slot::Board(zone) => zone,
            Slot::Dram(module) => {
                if self.direct_mode {
                    self.set_direct_mode(false)?;
                }
                self.dram()?.apply_effect(module, effect)?;
                self.dram_effects[module] = Some(effect.clone());
                return Ok(());
            }
        };
        let mode = native_mode(effect.kind).ok_or_else(|| {
            Error::unsupported(&self.info.id, format!("Effekt {} nur in Software", effect.kind.label()))
        })?;

        // Ein Firmware-Effekt und der Direktmodus schliessen einander aus
        if self.direct_mode {
            self.set_direct_mode(false)?;
        }

        self.desired.set_zone_effect(
            zone,
            mode,
            effect.color(0),
            effect.color(1),
            effect.speed,
            effect.brightness,
        );

        // Ohne eigene Onboard-Punkte fuehrt der Onboard-Block den Effekt der
        // Platinenbeleuchtung und der 12-Volt-Header mit
        let leads_onboard = matches!(zone, MsiZone::JPipe1 | MsiZone::JRgb1 | MsiZone::JRgb2);
        if self.board.onboard_leds == 0 && leads_onboard {
            self.desired.lead_onboard_master(mode);
        }

        if zone.is_addressable() {
            if let Some(configured) = self.info.zone(zone_index) {
                self.desired.set_zone_led_count(zone, configured.led_count);
            }
        }

        self.write_config(false)
    }

    fn current_effect(&self, zone_index: usize) -> Option<EffectSettings> {
        // Im Direktmodus rechnet urblightning selbst, der Block sagt nichts
        if self.direct_mode {
            return None;
        }
        let zone = match self.slot(zone_index).ok()? {
            Slot::Board(zone) => zone,
            Slot::Dram(module) => return self.dram_effects.get(module).cloned().flatten(),
        };
        if !self.state_known {
            return None;
        }
        let state = self.desired.zone_state(zone)?;
        Some(
            EffectSettings {
                kind: state.kind,
                colors: vec![state.primary, state.secondary],
                speed: state.speed,
                brightness: state.brightness,
                ..EffectSettings::default()
            }
            .normalized(),
        )
    }

    fn set_zone_led_count(&mut self, zone_index: usize, led_count: usize) -> Result<()> {
        let zone = self.zone_for_index(zone_index)?;
        if !zone.is_addressable() {
            return Err(Error::unsupported(
                &self.info.id,
                format!("{} hat eine feste Bestückung", zone.label()),
            ));
        }

        let capped = led_count.min(zone.max_led_count());
        tracing::debug!("{}: {} auf {capped} LEDs", self.board.model, zone.label());
        if let Some(described) = self.info.zones.iter_mut().find(|entry| entry.index == zone_index) {
            described.led_count = capped;
        }
        self.desired.set_zone_led_count(zone, capped);

        // Der Direktmodus haengt an den Streifenlaengen und muss neu scharf
        // geschaltet werden, sonst landen die Farben an falschen Stellen
        if self.direct_mode {
            self.desired = ConfigPacket::direct_mode_arming(self.board, self.strip_lengths());
        }

        self.write_config(false)
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled == self.direct_mode {
            return Ok(());
        }
        tracing::debug!("{}: Direktmodus {}", self.board.model, if enabled { "an" } else { "aus" });

        if enabled {
            self.before_direct = Some(self.desired.clone());
            self.desired = ConfigPacket::direct_mode_arming(self.board, self.strip_lengths());
        } else {
            // Ohne gemerkten Zustand bleibt nur ein sauberer Ausgangszustand
            self.desired = self
                .before_direct
                .take()
                .unwrap_or_else(|| ConfigPacket::blank(self.board));
        }

        self.direct_mode = enabled;
        if let Some(dram) = self.dram.as_mut() {
            dram.set_direct_mode(enabled)?;
        }
        self.write_config(false)
    }

    fn write_frame(&mut self, frame: &DeviceFrame) -> Result<()> {
        if !self.direct_mode {
            self.set_direct_mode(true)?;
        }

        // Passen beide Streifen ins gemeinsame Paket, reicht eines. Sonst
        // bekommen die Streifen eigene Pakete, so ist der Direktmodus auch
        // scharf geschaltet worden.
        let shared = self.strip_lengths().iter().all(|&length| length <= SYNC_MODE_STRIP_LIMIT);

        let mut packet = PerLedPacket::new();
        let mut strips = Vec::new();
        for zone_frame in &frame.zones {
            let zone = match self.slot(zone_frame.zone_index)? {
                Slot::Board(zone) => zone,
                Slot::Dram(module) => {
                    self.dram()?.write_frame(module, &zone_frame.leds)?;
                    continue;
                }
            };
            match zone {
                MsiZone::JRainbow1 | MsiZone::JRainbow2 if !shared => {
                    let mut strip = PerLedPacket::for_strip(u8::from(zone == MsiZone::JRainbow2));
                    strip.set_strip_colors(&zone_frame.leds);
                    strips.push(strip);
                }
                _ => packet.set_zone_colors(self.board, zone, &zone_frame.leds),
            }
        }

        for strip in &strips {
            self.transport.send_feature_report(strip.as_bytes())?;
            // Abstand wie bei OpenRGB, sonst verschluckt die Firmware Pakete
            std::thread::sleep(STRIP_PACKET_PAUSE);
        }
        self.transport.send_feature_report(packet.as_bytes())?;
        Ok(())
    }

    fn persist(&mut self) -> Result<()> {
        if self.direct_mode {
            return Err(Error::unsupported(
                &self.info.id,
                "Im Direktmodus gibt es nichts, was das Board dauerhaft behalten könnte",
            ));
        }
        // Die Speicherriegel behalten ihren Effekt bis zum Ausschalten. Ihr
        // Flash ist gesperrt, siehe `ene::protocol::forbidden`.
        self.write_config(true)
    }

    fn release(&mut self) -> Result<()> {
        // Der Direktmodus haelt nur, solange urblightning Bilder liefert. Wird
        // er beim Beenden nicht verlassen, bleibt das Board dunkel stehen.
        if self.direct_mode {
            self.set_direct_mode(false)?;
        }
        Ok(())
    }
}

/// Liest das Konfigurationspaket vom Board.
fn read_config(transport: &HidTransport) -> Result<ConfigPacket> {
    let mut buffer = [0_u8; CONFIG_LEN];
    buffer[0] = REPORT_CONFIG;

    let read = transport.get_feature_report(&mut buffer)?;
    if read < CONFIG_LEN {
        return Err(Error::transport(format!(
            "Unerwartete Paketlänge {read}, erwartet werden {CONFIG_LEN} Bytes"
        )));
    }

    Ok(ConfigPacket::from_bytes(buffer))
}

/// Fragt die Firmware nach ihrer Versionsnummer.
///
/// Laeuft ueber den Interrupt-Endpunkt und nicht ueber Feature-Reports. Nicht
/// jedes Board antwortet, deshalb ist das Ergebnis optional.
fn read_firmware_version(transport: &HidTransport) -> Option<u8> {
    const REPORT_FIRMWARE: u8 = 0x01;
    const REQUEST_APROM: u8 = 0xB0;
    const PADDING: u8 = 0xCC;
    const LENGTH: usize = 64;
    const RESPONSE_TIMEOUT_MS: i32 = 200;

    let mut request = [PADDING; LENGTH];
    request[0] = REPORT_FIRMWARE;
    request[1] = REQUEST_APROM;
    transport.write(&request).ok()?;

    let mut response = [0_u8; LENGTH];
    let read = transport.read_timeout(&mut response, RESPONSE_TIMEOUT_MS).ok()?;
    if read < 3 {
        return None;
    }

    // Die Version steckt als zwei Ziffern in einem Byte, die Hauptversion oben
    Some(response[2] >> 4)
}

/// Baut die Geraetebeschreibung aus dem gelesenen Zustand des Boards.
fn build_device_info(
    board: &BoardProfile,
    index: usize,
    current: Option<&ConfigPacket>,
    dram_leds: &[usize],
) -> DeviceInfo {
    let mut zones: Vec<Zone> = board
        .zones
        .iter()
        .enumerate()
        .map(|(zone_index, &zone)| build_zone(board, zone_index, zone, current))
        .collect();
    // Die Riegel kommen hinter die Zonen des Boards, so behalten diese ihre
    // Nummern im Profil, auch wenn die Riegel einmal nicht erkannt werden
    for (module, &led_count) in dram_leds.iter().enumerate() {
        zones.push(Zone::linear(zones.len(), format!("RAM {}", module + 1), led_count, false));
    }

    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_MSI, board.product_id, index),
        name: board.model.to_string(),
        vendor: "MSI".to_string(),
        kind: DeviceKind::Motherboard,
        driver: DRIVER_NAME.to_string(),
        transport: "hidraw".to_string(),
        zones,
        capabilities: Capabilities {
            controllable: true,
            hardware_effects: vec![
                EffectKind::Off,
                EffectKind::Static,
                EffectKind::Breathing,
                EffectKind::Flash,
                EffectKind::ColorCycle,
                EffectKind::Wave,
                EffectKind::Rainbow,
            ],
            direct_mode: true,
            per_zone_color: true,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            // Gesichert wird nur auf Anweisung, sonst schreibt der Treiber fluechtig
            always_persistent: false,
            self_colored_effects: Vec::new(),
            device_effects: Vec::new(),
            min_frame_interval_ms: MIN_FRAME_INTERVAL_MS,
            // Das Board nimmt freie Farbwerte an, keine feste Auswahl
            firmware_palette: None,
        },
        note: None,
        settings: Vec::new(),
    }
}

fn build_zone(board: &BoardProfile, zone_index: usize, zone: MsiZone, current: Option<&ConfigPacket>) -> Zone {
    match zone {
        // Der 12-Volt-Header faerbt den ganzen Streifen gleich, egal wie lang er ist
        MsiZone::JRgb1 | MsiZone::JRgb2 => Zone::single(zone_index, zone.label()),
        MsiZone::Onboard | MsiZone::JPipe1 => {
            Zone::linear(zone_index, zone.label(), board.fixed_led_count(zone), false)
        }
        MsiZone::JRainbow1 | MsiZone::JRainbow2 => {
            // Die zuletzt eingestellte Streifenlaenge steht noch im Board. Sie
            // ist die beste verfuegbare Schaetzung, weil die Firmware die
            // tatsaechliche Laenge nicht messen kann.
            let stored = current.and_then(|packet| packet.zone_led_count(zone)).unwrap_or(0);
            let led_count = if stored == 0 { SYNC_MODE_STRIP_LIMIT } else { stored };
            Zone::linear(zone_index, zone.label(), led_count, true)
        }
    }
}
