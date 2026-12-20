//! Treiber fuer die Tastatur Trust GXT 871 ZORA.
//!
//! # Die Tastatur laesst sich nicht auslesen
//!
//! Das Geraet beantwortet keinen einzigen Lesebefehl. Jeder Versuch, einen
//! Feature-Report zu lesen, wird mit einem Abbruch quittiert, unabhaengig von
//! Report-Kennung und Laenge. Die Firmware setzt nur den Schreibweg um.
//!
//! Daraus folgen zwei Dinge:
//!
//! 1. Der Zustand wird hier im Prozess gefuehrt, nicht im Geraet abgefragt.
//!    urblightning haelt eine Schattenkopie des Konfigurationsblocks und
//!    schreibt sie vollstaendig, wenn sich etwas aendert.
//! 2. Ein Lesen-Aendern-Schreiben ist unmoeglich. Der Block enthaelt neben der
//!    Beleuchtung auch die Sperre der Windows-Taste. Sie wird beim Schreiben
//!    zwangslaeufig auf den hier gefuehrten Wert gesetzt.
//!
//! Erkannt wird das Geraet trotzdem zuverlaessig: es quittiert jedes Kommando
//! mit einer neun Byte langen Bestaetigung auf dem Interrupt-Endpunkt. Wer
//! quittiert, traegt die erwartete Firmware.

use std::time::Duration;

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, DeviceModel, EffectKind,
    EffectSettings, Error, ModelKey, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::transport::hid::{HidTransport, InterfaceFilter};
use crate::trust::keyboard::protocol::{
    firmware_effect, parse_ack, save_profile_packet, Command, Packet, ACK_LEN, LED_SLOTS,
    PACKET_LEN, PALETTE,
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
/// Die Auswahl muss ueber die Interfacenummer laufen. Ein Oeffnen allein ueber
/// die USB-Kennung landet auf Interface 0, das nur die gewoehnliche Tastatur
/// traegt und jeden Schreibversuch abweist.
const CONTROL_INTERFACE: i32 = 1;

/// Argument, das die Herstellersoftware an Konfigurationspaketen mitschickt.
const ACTIVE_PROFILE: u8 = 0x01;

/// Wartezeit auf die Bestaetigung des Geraets.
///
/// Gemessen kommt sie nach dreissig bis neunzig Millisekunden. Der Wert liegt
/// darueber, damit die Erkennung nicht an einer langsamen Antwort scheitert.
const ACK_TIMEOUT_MS: i32 = 250;

/// Kuerzester Abstand zwischen zwei Bildern.
///
/// Nicht frei gewaehlt, sondern gemessen: ein vollstaendiges Paket ueber den
/// Steuerendpunkt dauert rund 67 Millisekunden, weil das Geraet mit voller
/// Geschwindigkeit und acht Byte je Paket arbeitet. Schneller geht es nicht,
/// und ein kuerzerer Takt wuerde nur einen Rueckstau erzeugen.
const MIN_FRAME_INTERVAL_MS: u32 = 70;

pub struct TrustKeyboardFactory;

impl DriverFactory for TrustKeyboardFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        SUPPORTED_PRODUCTS
            .iter()
            .map(|(product_id, model)| {
                DeviceModel::usb(DRIVER_NAME, VENDOR_TRUST, *product_id, *model, "Trust", DeviceKind::Keyboard)
                    .with_note(
                        "Die Tastatur beantwortet keinen Lesebefehl. urblightning führt ihren \
                         Zustand deshalb selbst und setzt beim Schreiben die Sperre der \
                         Windows-Taste zurück.",
                    )
            })
            .collect()
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();

        for (product_id, model) in SUPPORTED_PRODUCTS {
            if !context.wants(&ModelKey::usb(DRIVER_NAME, VENDOR_TRUST, *product_id)) {
                continue;
            }
            let filter =
                InterfaceFilter::new(VENDOR_TRUST, *product_id).with_interface(CONTROL_INTERFACE);

            for (index, opened) in HidTransport::open_all(&context.hid, &filter).into_iter().enumerate() {
                match opened {
                    Ok(transport) => match ZoraKeyboard::open(transport, *product_id, model, index) {
                        Ok(device) => devices.push(Box::new(device)),
                        Err(err) => tracing::warn!("{model} übersprungen: {err}"),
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
    /// Der Zustand, den die Tastatur nach Kenntnis von urblightning hat.
    ///
    /// Sie kann nicht danach gefragt werden, deshalb ist diese Kopie die
    /// einzige Wahrheit. Sie wird vollstaendig geschrieben, sobald sich etwas
    /// aendert.
    config: Packet,
    direct_mode: bool,
}

impl ZoraKeyboard {
    fn open(transport: HidTransport, product_id: u16, model: &str, index: usize) -> Result<Self> {
        confirm_firmware(&transport, model)?;

        // Ausgangszustand: ruhiges Standlicht in Weiss. Etwas anderes laesst
        // sich nicht ermitteln, weil das Geraet seinen Zustand nicht herausgibt.
        let mut config = Packet::new(Command::WriteConfig, ACTIVE_PROFILE);
        config.set_firmware_effect(
            firmware_effect(EffectKind::Static).expect("Standlicht ist immer abbildbar"),
            urb_core::Rgb::WHITE,
            1.0,
            0.5,
            false,
        );

        Ok(Self {
            transport,
            info: build_device_info(product_id, model, index),
            config,
            direct_mode: false,
        })
    }

    /// Schreibt die Schattenkopie an das Geraet.
    fn write_config(&mut self) -> Result<()> {
        self.config.retarget(Command::WriteConfig, ACTIVE_PROFILE);
        self.transport.send_feature_report(self.config.as_bytes())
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

        // Aus kennt die Firmware nicht, wohl aber die Helligkeitsstufe null
        let brightness = if effect.kind == EffectKind::Off { 0.0 } else { effect.brightness };
        // Regenbogen und Farbwechsel erzeugen ihre Farben selbst
        let multicolor = matches!(effect.kind, EffectKind::Rainbow | EffectKind::ColorCycle);

        self.config.set_firmware_effect(
            firmware,
            effect.color(0),
            brightness,
            effect.speed,
            multicolor,
        );
        self.config
            .set_direction(effect.direction == urb_core::Direction::Backward);

        self.direct_mode = false;
        self.write_config()
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled == self.direct_mode {
            return Ok(());
        }

        // Der Direktmodus braucht kein eigenes Kommando: gesendete Bilder
        // ueberdecken den laufenden Firmware-Effekt, solange sie kommen.
        // Beim Verlassen muss der Firmware-Effekt neu geschrieben werden,
        // sonst bliebe das zuletzt gesendete Bild stehen.
        self.direct_mode = enabled;
        if enabled {
            Ok(())
        } else {
            self.write_config()
        }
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
                "Im Direktmodus gibt es keinen Firmware-Effekt, den das Gerät behalten könnte",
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

/// Stellt fest, ob hinter diesem Knoten die erwartete Firmware sitzt.
///
/// Gelesen werden kann nichts, also wird ein harmloses Kommando geschickt und
/// auf die Bestaetigung gewartet. Verwendet wird die Abfrage des
/// Konfigurationsblocks: sie veraendert am Geraet nichts, obwohl die Antwort
/// darauf niemals eintrifft.
fn confirm_firmware(transport: &HidTransport, model: &str) -> Result<()> {
    // Aeltere Meldungen wegraeumen, damit nicht ein liegengebliebener
    // Tastenanschlag als Bestaetigung durchgeht
    let mut scratch = [0_u8; ACK_LEN];
    while transport.read_timeout(&mut scratch, 0).unwrap_or(0) > 0 {}

    let request = Packet::new(Command::ReadConfig, ACTIVE_PROFILE);
    transport.send_feature_report(request.as_bytes())?;

    // Zwischen den Bestaetigungen koennen Tastenanschlaege liegen, deshalb wird
    // mehrfach gelesen statt nur einmal
    let deadline = std::time::Instant::now() + Duration::from_millis(ACK_TIMEOUT_MS as u64);
    while std::time::Instant::now() < deadline {
        let mut report = [0_u8; ACK_LEN];
        let read = transport.read_timeout(&mut report, ACK_TIMEOUT_MS)?;
        if read == 0 {
            break;
        }

        if let Some(ack) = parse_ack(&report[..read]) {
            tracing::debug!("{model} bestätigt Kommando 0x{:02x}", ack.command);
            return Ok(());
        }
    }

    Err(Error::transport(format!(
        "{model}: keine Bestätigung erhalten, vermutlich eine andere Firmware"
    )))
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
            // Gesichert wird nur auf Anweisung, sonst schreibt der Treiber fluechtig
            always_persistent: false,
            self_colored_effects: Vec::new(),
            device_effects: Vec::new(),
            min_frame_interval_ms: MIN_FRAME_INTERVAL_MS,
            firmware_palette: Some(PALETTE.to_vec()),
        },
        note: Some(
            concat!(
                "Firmware-Effekte kennen nur sieben feste Farben, eine freie Wahl wird gerundet. ",
                "Freie Farben gibt es im Direktmodus, der aber eine laufende Anwendung braucht ",
                "und wegen der Geschwindigkeit des Anschlusses auf etwa fünfzehn Bilder je ",
                "Sekunde begrenzt ist. Die Tastatur gibt ihren Zustand nicht heraus, deshalb ",
                "setzt ein Schreibvorgang die Sperre der Windows-Taste zurück."
            )
            .to_string(),
        ),
        settings: Vec::new(),
    }
}

// Beim Uebersetzen sicherstellen, dass die drei Farbebenen in das Paket passen
const _: () = assert!(8 + LED_SLOTS * 3 <= PACKET_LEN);
