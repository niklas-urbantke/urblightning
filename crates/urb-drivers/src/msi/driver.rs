//! Treiber fuer MSI-Mainboards mit Mystic-Light-Beleuchtung.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, EffectKind, EffectSettings, Error,
    Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::msi::protocol::{
    native_mode, ConfigPacket, MsiZone, PerLedPacket, CONFIG_LEN, ONBOARD_LED_COUNT, REPORT_CONFIG,
    SYNC_MODE_STRIP_LIMIT,
};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "msi-mystic-light";

const VENDOR_MSI: u16 = 0x1462;

/// Boards, deren Beleuchtung ueber das 185-Byte-Protokoll laeuft.
///
/// Die eigentliche Pruefung passiert nicht ueber diese Liste, sondern ueber die
/// Laenge des Konfigurationspakets, das das Board zurueckliefert. Die Liste
/// begrenzt nur, welche Geraete ueberhaupt angesprochen werden, damit ein
/// unbekanntes MSI-Geraet nicht versehentlich Pakete zugeschickt bekommt.
const SUPPORTED_PRODUCTS: &[(u16, &str)] = &[(0x7C56, "MSI MPG B550 Gaming Plus")];

/// Kleinste Firmware-Version, die dieses Paketformat zuverlaessig beherrscht.
const MINIMUM_FIRMWARE: u8 = 6;

/// Kuerzester Abstand zwischen zwei Direktmodus-Paketen.
///
/// Die Firmware verschluckt Pakete, wenn sie schneller kommen. Der Wert
/// begrenzt die Effektmaschine auf gut sechzig Bilder je Sekunde, was fuer
/// sechs Onboard-Punkte und zwei Streifen mehr als ausreicht.
const MIN_FRAME_INTERVAL_MS: u32 = 15;

pub struct MysticLightFactory;

impl DriverFactory for MysticLightFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();

        for (product_id, model) in SUPPORTED_PRODUCTS {
            let filter = InterfaceFilter::new(VENDOR_MSI, *product_id);
            for (index, opened) in HidTransport::open_all(&context.hid, &filter).into_iter().enumerate() {
                let transport = match opened {
                    Ok(transport) => transport,
                    Err(err) => {
                        tracing::warn!("Mystic Light nicht erreichbar: {err}");
                        continue;
                    }
                };

                match MysticLightDevice::open(transport, *product_id, model, index) {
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
    /// Der Zustand, den urblightning auf dem Board sehen will.
    desired: ConfigPacket,
    /// Der letzte Zustand vor dem Umschalten in den Direktmodus. Beim Beenden
    /// wird er wiederhergestellt, damit das Board nicht dunkel bleibt.
    before_direct: Option<ConfigPacket>,
    direct_mode: bool,
}

impl MysticLightDevice {
    fn open(transport: HidTransport, product_id: u16, model: &str, index: usize) -> Result<Self> {
        // Die Paketlaenge ist das eigentliche Erkennungsmerkmal der Protokollvariante
        let current = read_config(&transport)?;

        // Die Versionsabfrage laeuft ueber den Interrupt-Endpunkt und antwortet
        // nicht auf jedem Board. Eine Null bedeutet deshalb nicht Version null,
        // sondern dass keine brauchbare Antwort kam. Abgelehnt wird nur bei
        // einer gelesenen, zu niedrigen Version. Die eigentliche Absicherung
        // ist ohnehin die Paketlaenge: sie hat die Protokollvariante oben
        // bereits bestaetigt.
        match read_firmware_version(&transport) {
            Some(version) if version >= MINIMUM_FIRMWARE => {
                tracing::debug!("{model}: Firmware-Version {version}");
            }
            Some(version) if version > 0 => {
                return Err(Error::transport(format!(
                    "{model}: Firmware-Version {version} ist zu alt, benötigt wird mindestens {MINIMUM_FIRMWARE}"
                )));
            }
            _ => tracing::debug!("{model}: Firmware-Version nicht auslesbar, wird übergangen"),
        }

        let info = build_device_info(product_id, model, index, &current);

        Ok(Self {
            transport,
            info,
            desired: current,
            before_direct: None,
            direct_mode: false,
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

    fn zone_for_index(&self, zone_index: usize) -> Result<MsiZone> {
        MsiZone::ALL
            .get(zone_index)
            .copied()
            .ok_or_else(|| Error::ZoneNotFound {
                device: self.info.id.clone(),
                zone: zone_index,
            })
    }

    /// Die eingestellten Streifenlaengen der beiden adressierbaren Header.
    fn strip_lengths(&self) -> [usize; 2] {
        let length_of = |zone: MsiZone| {
            self.info
                .zones
                .iter()
                .find(|candidate| MsiZone::ALL.get(candidate.index) == Some(&zone))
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
        let zone = self.zone_for_index(zone_index)?;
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

        if zone.is_addressable() {
            if let Some(configured) = self.info.zone(zone_index) {
                self.desired.set_zone_led_count(zone, configured.led_count);
            }
        }

        self.write_config(false)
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
        if let Some(described) = self.info.zones.iter_mut().find(|entry| entry.index == zone_index) {
            described.led_count = capped;
        }
        self.desired.set_zone_led_count(zone, capped);

        // Der Direktmodus haengt an den Streifenlaengen und muss neu scharf
        // geschaltet werden, sonst landen die Farben an falschen Stellen
        if self.direct_mode {
            self.desired = ConfigPacket::direct_mode_arming(self.strip_lengths());
        }

        self.write_config(false)
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled == self.direct_mode {
            return Ok(());
        }

        if enabled {
            self.before_direct = Some(self.desired.clone());
            self.desired = ConfigPacket::direct_mode_arming(self.strip_lengths());
        } else {
            // Ohne gemerkten Zustand bleibt nur ein sauberer Ausgangszustand
            self.desired = self.before_direct.take().unwrap_or_else(ConfigPacket::blank);
        }

        self.direct_mode = enabled;
        self.write_config(false)
    }

    fn write_frame(&mut self, frame: &DeviceFrame) -> Result<()> {
        if !self.direct_mode {
            self.set_direct_mode(true)?;
        }

        let mut packet = PerLedPacket::new();
        for zone_frame in &frame.zones {
            let zone = self.zone_for_index(zone_frame.zone_index)?;
            packet.set_zone_colors(zone, &zone_frame.leds);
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
fn build_device_info(product_id: u16, model: &str, index: usize, current: &ConfigPacket) -> DeviceInfo {
    let zones = MsiZone::ALL
        .iter()
        .enumerate()
        .map(|(zone_index, &zone)| build_zone(zone_index, zone, current))
        .collect();

    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_MSI, product_id, index),
        name: model.to_string(),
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

fn build_zone(zone_index: usize, zone: MsiZone, current: &ConfigPacket) -> Zone {
    match zone {
        // Der 12-Volt-Header faerbt den ganzen Streifen gleich, egal wie lang er ist
        MsiZone::JRgb1 => Zone::single(zone_index, zone.label()),
        MsiZone::Onboard => Zone::linear(zone_index, zone.label(), ONBOARD_LED_COUNT, false),
        MsiZone::JRainbow1 | MsiZone::JRainbow2 => {
            // Die zuletzt eingestellte Streifenlaenge steht noch im Board. Sie
            // ist die beste verfuegbare Schaetzung, weil die Firmware die
            // tatsaechliche Laenge nicht messen kann.
            let stored = current.zone_led_count(zone).unwrap_or(0);
            let led_count = if stored == 0 { SYNC_MODE_STRIP_LIMIT } else { stored };
            Zone::linear(zone_index, zone.label(), led_count, true)
        }
    }
}
