//! Treiber fuer die Tastatur Trust GXT 871 ZORA.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, EffectKind, EffectSettings, Error,
    Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::transport::hid::{HidTransport, InterfaceFilter};
use crate::trust::keyboard::protocol::{
    firmware_effect, save_profile_packet, Command, Packet, LED_SLOTS, PACKET_LEN, PALETTE, REPORT_ID,
};

pub const DRIVER_NAME: &str = "trust-zora";

const VENDOR_TRUST: u16 = 0x145F;

/// Modelle, die diese Firmware-Reihe verwenden.
///
/// Die europaeische und die amerikanische Ausfuehrung tragen unterschiedliche
/// Produktkennungen, sprechen aber dasselbe Protokoll.
const SUPPORTED_PRODUCTS: &[(u16, &str)] = &[
    (0x0348, "Trust GXT 871 ZORA"),
    (0x033E, "Trust GXT 871 ZORA (US)"),
];

/// Das Interface mit den herstellereigenen Sammlungen.
///
/// Nicht ueber die HID Usage Page auffindbar: hidapi meldet unter Linux die
/// Usage Page der ersten Sammlung eines Interface, und das ist hier die
/// gewoehnliche Tastatursammlung. Die Steuersammlung liegt dahinter.
const CONTROL_INTERFACE: i32 = 1;

/// Argument, das die Herstellersoftware an allen Konfigurationspaketen
/// mitschickt. Es waehlt das Profil im Geraet.
const ACTIVE_PROFILE: u8 = 0x01;

/// Bildabstand, mit dem die Herstellersoftware ihre Effekte schickt.
const MIN_FRAME_INTERVAL_MS: u32 = 40;

pub struct TrustKeyboardFactory;

impl DriverFactory for TrustKeyboardFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();

        for (product_id, model) in SUPPORTED_PRODUCTS {
            let filter =
                InterfaceFilter::new(VENDOR_TRUST, *product_id).with_interface(CONTROL_INTERFACE);

            for (index, opened) in HidTransport::open_all(&context.hid, &filter).into_iter().enumerate() {
                match opened {
                    Ok(transport) => match ZoraKeyboard::open(transport, *product_id, model, index) {
                        Ok(device) => devices.push(Box::new(device)),
                        Err(err) => tracing::warn!("{model} uebersprungen: {err}"),
                    },
                    Err(err) => tracing::warn!("{model} nicht erreichbar: {err}"),
                }
            }
        }

        devices
    }
}

pub struct ZoraKeyboard {
    transport: HidTransport,
    info: DeviceInfo,
    /// Der zuletzt geschriebene Firmware-Zustand.
    ///
    /// Wird beim Verlassen des Direktmodus wieder aufgespielt. Ohne ihn bliebe
    /// das zuletzt gesendete Bild stehen, sobald urblightning aufhoert zu senden.
    last_firmware_config: Option<Packet>,
    direct_mode: bool,
}

impl ZoraKeyboard {
    fn open(transport: HidTransport, product_id: u16, model: &str, index: usize) -> Result<Self> {
        // Das Lesen des Konfigurationsblocks bestaetigt, dass hinter diesem
        // Interface tatsaechlich die erwartete Firmware sitzt
        let config = read_config(&transport)?;
        tracing::debug!("{model} erkannt, Windows-Taste gesperrt: {}", config.win_lock());

        Ok(Self {
            transport,
            info: build_device_info(product_id, model, index),
            last_firmware_config: Some(config),
            direct_mode: false,
        })
    }

    /// Schreibt einen Konfigurationsblock zurueck an das Geraet.
    fn write_config(&mut self, mut packet: Packet) -> Result<()> {
        packet.retarget(Command::WriteConfig, ACTIVE_PROFILE);
        self.transport.send_feature_report(packet.as_bytes())?;
        self.last_firmware_config = Some(packet);
        Ok(())
    }
}

impl RgbDevice for ZoraKeyboard {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()> {
        if zone_index != 0 {
            return Err(Error::ZoneNotFound {
                device: self.info.id.clone(),
                zone: zone_index,
            });
        }

        let firmware = firmware_effect(effect.kind).ok_or_else(|| {
            Error::unsupported(&self.info.id, format!("Effekt {} nur in Software", effect.kind.label()))
        })?;

        // Der aktuelle Block wird gelesen und nur in den Feldern veraendert, die
        // die Beleuchtung betreffen. Alles andere, etwa die Tastenbelegung und
        // die Sperre der Windows-Taste, bleibt so, wie der Nutzer es haben will.
        let mut config = read_config(&self.transport)?;

        // Aus kennt die Firmware nicht, wohl aber die Helligkeitsstufe null
        let brightness = if effect.kind == EffectKind::Off { 0.0 } else { effect.brightness };
        // Regenbogen und Farbwechsel erzeugen ihre Farben selbst
        let multicolor = matches!(effect.kind, EffectKind::Rainbow | EffectKind::ColorCycle);

        config.set_firmware_effect(firmware, effect.color(0), brightness, effect.speed, multicolor);
        config.set_direction(effect.direction == urb_core::Direction::Backward);

        self.direct_mode = false;
        self.write_config(config)
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled == self.direct_mode {
            return Ok(());
        }

        // Der Direktmodus braucht kein eigenes Kommando: gesendete Bilder
        // ueberdecken den laufenden Firmware-Effekt, solange sie kommen.
        if !enabled {
            if let Some(config) = self.last_firmware_config.clone() {
                self.write_config(config)?;
            }
        }

        self.direct_mode = enabled;
        Ok(())
    }

    fn write_frame(&mut self, frame: &DeviceFrame) -> Result<()> {
        self.direct_mode = true;

        let Some(zone) = frame.zone(0) else {
            return Ok(());
        };

        let mut packet = Packet::new(Command::PerKeyFrame, 0);
        packet.set_frame(&zone.leds);
        self.transport.send_feature_report(packet.as_bytes())
    }

    fn persist(&mut self) -> Result<()> {
        if self.direct_mode {
            return Err(Error::unsupported(
                &self.info.id,
                "Im Direktmodus gibt es keinen Firmware-Effekt, den das Geraet behalten koennte",
            ));
        }

        self.transport
            .send_feature_report(save_profile_packet(0).as_bytes())
    }

    fn release(&mut self) -> Result<()> {
        // Ohne das Zurueckstellen bliebe das zuletzt gesendete Bild stehen
        self.set_direct_mode(false)
    }
}

/// Fordert den Konfigurationsblock an und liest ihn aus.
fn read_config(transport: &HidTransport) -> Result<Packet> {
    let request = Packet::new(Command::ReadConfig, ACTIVE_PROFILE);
    transport.send_feature_report(request.as_bytes())?;

    let mut buffer = vec![0_u8; PACKET_LEN];
    buffer[0] = REPORT_ID;
    let read = transport.get_feature_report(&mut buffer)?;

    if read == 0 {
        return Err(Error::transport("Die Tastatur hat keinen Konfigurationsblock geliefert"));
    }

    buffer.truncate(read);
    Ok(Packet::from_response(&buffer))
}

fn build_device_info(product_id: u16, model: &str, index: usize) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_TRUST, product_id, index),
        name: model.to_string(),
        vendor: "Trust".to_string(),
        kind: DeviceKind::Keyboard,
        driver: DRIVER_NAME.to_string(),
        transport: "hidraw".to_string(),
        // Die Firmware fuehrt ein festes Raster von Leuchtstellen, in dem nicht
        // jede Stelle mit einer Taste belegt ist. Ueberzaehlige Stellen bleiben
        // wirkungslos, deshalb wird das Raster als durchgehende Kette gefuehrt.
        zones: vec![Zone::linear(0, "Tastenfeld", LED_SLOTS, false)],
        capabilities: Capabilities {
            controllable: true,
            hardware_effects: vec![
                EffectKind::Off,
                EffectKind::Static,
                EffectKind::Breathing,
                EffectKind::ColorCycle,
                EffectKind::Rainbow,
                EffectKind::Wave,
                EffectKind::Flash,
                EffectKind::Twinkle,
            ],
            direct_mode: true,
            per_zone_color: false,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            min_frame_interval_ms: MIN_FRAME_INTERVAL_MS,
            firmware_palette: Some(PALETTE.to_vec()),
        },
        note: Some(
            concat!(
                "Firmware-Effekte kennen nur sieben feste Farben. Eine frei gewaehlte Farbe ",
                "wird auf die naechstliegende gerundet. Freie Farben gibt es im Direktmodus, ",
                "der aber eine laufende Anwendung braucht."
            )
            .to_string(),
        ),
    }
}

// Beim Uebersetzen sicherstellen, dass die drei Farbebenen in das Paket passen
const _: () = assert!(8 + LED_SLOTS * 3 <= PACKET_LEN);
