//! Treiber fuer die Maus Trust GXT 923 YBAR.
//!
//! # Zwei Eigenheiten bestimmen den gesamten Aufbau
//!
//! **Die Maus gibt ihren Zustand nicht heraus.** Die Herstellersoftware fragt
//! sie nie ab, sie fuehrt ihr Profil in einer eigenen Datei. Genauso macht es
//! urblightning: der Profilblock liegt hier im Prozess und wird vollstaendig
//! geschrieben. Ein Lesen-Aendern-Schreiben gibt es nicht.
//!
//! Daraus folgt, dass urblightning mit dem ersten Schreibvorgang die
//! Zustaendigkeit fuer DPI-Stufen und Abfragerate uebernimmt. Damit dabei
//! nichts verloren geht, sind beide hier einstellbar und stehen als
//! Geraeteeinstellungen in der Oberflaeche.
//!
//! **Jede Aenderung landet im Flash-Speicher.** Einen fluechtigen Schreibweg
//! gibt es nicht, und ein vollstaendiger Vorgang dauert rund eine halbe
//! Sekunde. Wuerde bei jeder Reglerbewegung geschrieben, waere der Speicher
//! schnell verbraucht. Der Treiber sammelt Aenderungen deshalb und gibt sie
//! erst in [`RgbDevice::flush`] ab, wenn eine Weile Ruhe war.

use std::time::{Duration, Instant};

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, DeviceModel, DeviceSetting,
    EffectKind, EffectSettings, Error, ModelKey, Result, SettingOption, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::transport::hid::{HidTransport, InterfaceFilter};
use crate::trust::mouse::profile::{defaults, dpi_of, ProfileBlock, DPI_STAGES, POLLING_RATES_HZ};
use crate::trust::mouse::protocol::{
    encode_level, firmware_effect, header, ColorSource, Command, LightingRecord, CHUNK_LEN,
    INTER_PACKET_DELAY_MS, PREFLIGHT_ARGUMENT, UNLOCK_PAYLOAD,
};

pub const DRIVER_NAME: &str = "trust-ybar";

const VENDOR_TRUST: u16 = 0x145F;
const PRODUCT_GXT_923: u16 = 0x030F;

/// Das Interface mit der herstellereigenen Sammlung.
///
/// Es ist das einzige mit einem eigenen Ausgangsendpunkt. Die Berichte dort
/// tragen keine Kennung, deshalb muss jedem Paket ein Nullbyte vorangestellt
/// werden.
const CONTROL_INTERFACE: i32 = 2;

/// Profil, in das geschrieben wird. Das Geraet fuehrt zwei, urblightning
/// verwendet nur das erste.
const PROFILE_INDEX: u8 = 0;

/// Wie lange Ruhe herrschen muss, bevor gesammelte Aenderungen geschrieben werden.
///
/// Beim Ziehen an einem Regler kommen Aenderungen im Abstand von wenigen
/// Millisekunden. Ohne diese Wartezeit wuerde jede davon einen Schreibvorgang in
/// den Flash-Speicher ausloesen.
const SETTLE_DELAY: Duration = Duration::from_millis(700);

/// Schluessel der Geraeteeinstellungen.
mod keys {
    pub const POLLING_RATE: &str = "polling-rate";
    /// Vor die Stufennummer gesetzt, also `dpi-stage-0` bis `dpi-stage-5`.
    pub const DPI_STAGE_PREFIX: &str = "dpi-stage-";
}

/// So viele DPI-Stufen bietet urblightning an.
///
/// Das Geraet fuehrt acht, die Herstellersoftware belegt sechs. Bei sechs zu
/// bleiben haelt die Oberflaeche uebersichtlich und entspricht dem, was von der
/// Herstellersoftware her bekannt ist.
const OFFERED_DPI_STAGES: usize = 6;

/// Die drei Laengen, die die Herstellersoftware ankuendigt.
///
/// Sie sagen nichts darueber aus, wie viele Bytes tatsaechlich folgen: beim
/// Entsperren und beim Uebernehmen wird acht angekuendigt und trotzdem ein
/// volles Paket geschickt.
const LEN_SHORT: u16 = 0x0008;
const LEN_CHUNK: u16 = 0x0040;
const LEN_PROFILE: u16 = 0x0200;

/// Kleinste und groesste Aufloesung, dazu die Schrittweite der Firmware.
const DPI_MIN: i64 = 200;
const DPI_MAX: i64 = 7200;
const DPI_STEP: i64 = 40;

pub struct TrustMouseFactory;

impl DriverFactory for TrustMouseFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        vec![DeviceModel::usb(
            DRIVER_NAME,
            VENDOR_TRUST,
            PRODUCT_GXT_923,
            "Trust GXT 923 YBAR",
            "Trust",
            DeviceKind::Mouse,
        )
        .with_note(
            "Jede Änderung schreibt den vollständigen Profilblock in den Dauerspeicher. \
             urblightning führt deshalb auch DPI-Stufen und Abfragerate dieser Maus.",
        )]
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        if !context.wants(&ModelKey::usb(DRIVER_NAME, VENDOR_TRUST, PRODUCT_GXT_923)) {
            return Vec::new();
        }

        let filter =
            InterfaceFilter::new(VENDOR_TRUST, PRODUCT_GXT_923).with_interface(CONTROL_INTERFACE);

        HidTransport::open_all(&context.hid, &filter)
            .into_iter()
            .enumerate()
            .filter_map(|(index, opened)| match opened {
                Ok(transport) => {
                    Some(Box::new(YbarMouse::new(transport, index)) as Box<dyn RgbDevice>)
                }
                Err(err) => {
                    tracing::warn!("Trust GXT 923 nicht erreichbar: {err}");
                    None
                }
            })
            .collect()
    }
}

pub struct YbarMouse {
    transport: HidTransport,
    info: DeviceInfo,
    /// Der Zustand, den die Maus nach Kenntnis von urblightning hat.
    block: ProfileBlock,
    /// Gespeicherte Werte der DPI-Stufen, also Aufloesung geteilt durch vierzig.
    dpi_stages: [u8; DPI_STAGES],
    /// Kennung der eingestellten Abfragerate.
    polling_rate: u8,
    /// Zeitpunkt der letzten Aenderung, solange noch nicht geschrieben wurde.
    pending_since: Option<Instant>,
}

impl YbarMouse {
    fn new(transport: HidTransport, index: usize) -> Self {
        let mut mouse = Self {
            transport,
            info: build_device_info(index),
            block: ProfileBlock::vendor_defaults(),
            dpi_stages: defaults::DPI_STAGES,
            polling_rate: defaults::POLLING_RATE,
            pending_since: None,
        };
        mouse.refresh_settings();
        mouse
    }

    /// Merkt vor, dass geschrieben werden muss.
    fn mark_dirty(&mut self) {
        self.pending_since = Some(Instant::now());
    }

    /// Baut die Liste der Einstellungen aus dem aktuellen Zustand neu auf.
    fn refresh_settings(&mut self) {
        let mut settings = Vec::with_capacity(OFFERED_DPI_STAGES + 1);

        let current_rate = POLLING_RATES_HZ
            .get(self.polling_rate as usize)
            .copied()
            .unwrap_or(1000);

        settings.push(
            DeviceSetting::choice(
                keys::POLLING_RATE,
                "Abfragerate",
                current_rate as i64,
                POLLING_RATES_HZ
                    .iter()
                    .map(|hz| SettingOption::new(*hz as i64, format!("{hz} Hz")))
                    .collect(),
            )
            .with_description("Wie oft die Maus ihre Position meldet."),
        );

        for stage in 0..OFFERED_DPI_STAGES {
            settings.push(
                DeviceSetting::number(
                    format!("{}{stage}", keys::DPI_STAGE_PREFIX),
                    format!("Stufe {}", stage + 1),
                    dpi_of(self.dpi_stages[stage]) as i64,
                    DPI_MIN,
                    DPI_MAX,
                    DPI_STEP,
                )
                .with_unit("dpi")
                .with_group("DPI-Stufen"),
            );
        }

        self.info.settings = settings;
    }

    /// Schickt ein Paket in zwei Stufen: Kopf als Feature-Report, dann die
    /// Nutzdaten ueber den Ausgangsendpunkt.
    ///
    /// Die angekuendigte Laenge ist nicht die Laenge der Nutzdaten. Beim
    /// Entsperren und beim Uebernehmen kuendigt die Herstellersoftware acht
    /// Byte an, schickt aber trotzdem ein volles Paket hinterher. Gesendet
    /// werden immer ganze Pakete zu 64 Byte, so viele wie die angekuendigte
    /// Laenge erfordert, mindestens eines.
    fn send(&self, command: Command, argument: u8, declared_len: u16, payload: &[u8]) -> Result<()> {
        let head = header(command, argument, declared_len);

        // Die Berichte tragen keine Kennung, deshalb ein fuehrendes Nullbyte
        let mut feature = [0_u8; 9];
        feature[1..].copy_from_slice(&head);
        self.transport.send_feature_report(&feature)?;
        pause();

        let packets = (declared_len as usize).div_ceil(CHUNK_LEN).max(1);
        for index in 0..packets {
            let mut packet = [0_u8; CHUNK_LEN + 1];

            let start = index * CHUNK_LEN;
            if start < payload.len() {
                let end = (start + CHUNK_LEN).min(payload.len());
                packet[1..=(end - start)].copy_from_slice(&payload[start..end]);
            }

            self.transport.write(&packet)?;
            pause();
        }

        Ok(())
    }

    fn unlock(&self) -> Result<()> {
        self.send(Command::Unlock, 0x00, LEN_SHORT, &UNLOCK_PAYLOAD)
    }

    /// Der vollstaendige Ablauf, mit dem die Herstellersoftware schreibt.
    ///
    /// Die Reihenfolge ist nicht frei: das Entsperren steht dreimal darin, und
    /// ohne den Vorlauf und das abschliessende Uebernehmen bleibt die Aenderung
    /// wirkungslos. Der Makroblock entfaellt, weil urblightning keine Makros
    /// fuehrt und die Herstellersoftware ihn bei leerem Inhalt ebenfalls
    /// auslaesst.
    fn write_profile(&mut self) -> Result<()> {
        self.unlock()?;
        self.send(Command::Commit, PREFLIGHT_ARGUMENT, LEN_SHORT, &[])?;
        self.unlock()?;

        let mut selector = [0_u8; CHUNK_LEN];
        selector[0] = PROFILE_INDEX;
        selector[3] = 0x03;
        selector[0x0E] = 0x5A;
        selector[0x0F] = 0xA5;
        self.send(Command::SelectProfile, 0x00, LEN_CHUNK, &selector)?;

        let block = *self.block.as_bytes();
        self.send(Command::ProfileBlock, PROFILE_INDEX, LEN_PROFILE, &block)?;

        self.unlock()?;
        self.send(Command::Commit, 0x00, LEN_SHORT, &[])?;

        self.pending_since = None;
        Ok(())
    }
}

/// Die Pause, die die Herstellersoftware nach jedem Paket einlegt.
fn pause() {
    std::thread::sleep(Duration::from_millis(INTER_PACKET_DELAY_MS));
}

impl RgbDevice for YbarMouse {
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
            Error::unsupported(
                &self.info.id,
                format!(
                    "Effekt {} kann die Maus nicht, und gerechnete Effekte gibt es hier nicht",
                    effect.kind.label()
                ),
            )
        })?;

        self.block.set_active_effect(firmware);
        self.block.set_record(
            firmware,
            LightingRecord {
                source: ColorSource::Custom,
                brightness: encode_level(effect.brightness),
                speed: encode_level(effect.speed),
                color: effect.color(0),
            },
        );

        self.mark_dirty();
        Ok(())
    }

    fn set_setting(&mut self, key: &str, value: i64) -> Result<()> {
        let setting = self
            .info
            .settings
            .iter()
            .find(|candidate| candidate.key == key)
            .ok_or_else(|| {
                Error::unsupported(&self.info.id, format!("Einstellung {key} gibt es hier nicht"))
            })?;

        // Der Treiber begrenzt selbst, statt sich auf die Oberflaeche zu
        // verlassen. Ein Wert, den die Firmware nicht darstellen kann, darf
        // auch aus einer von Hand bearbeiteten Datei nicht durchkommen.
        let value = setting.clamp(value);

        if key == keys::POLLING_RATE {
            let index = POLLING_RATES_HZ
                .iter()
                .position(|hz| *hz as i64 == value)
                .unwrap_or(defaults::POLLING_RATE as usize);
            self.polling_rate = index as u8;
            self.block.set_polling_rate(index as u8);
        } else if let Some(stage) = key.strip_prefix(keys::DPI_STAGE_PREFIX) {
            let stage: usize = stage.parse().map_err(|_| {
                Error::unsupported(&self.info.id, format!("Ungültige Stufe in {key}"))
            })?;
            if stage >= OFFERED_DPI_STAGES {
                return Err(Error::unsupported(
                    &self.info.id,
                    format!("Stufe {stage} gibt es nicht"),
                ));
            }

            self.dpi_stages[stage] = (value / DPI_STEP) as u8;
            self.block.set_dpi_stage(stage, value as u16);
        } else {
            return Err(Error::unsupported(
                &self.info.id,
                format!("Einstellung {key} gibt es hier nicht"),
            ));
        }

        self.refresh_settings();
        self.mark_dirty();
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        let Some(since) = self.pending_since else {
            return Ok(());
        };
        if since.elapsed() < SETTLE_DELAY {
            return Ok(());
        }

        tracing::debug!("Trust GXT 923: schreibe Profil in den Dauerspeicher");
        self.write_profile()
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
        Err(Error::unsupported(
            &self.info.id,
            "Die Maus nimmt keine einzelnen Bilder entgegen",
        ))
    }

    fn persist(&mut self) -> Result<()> {
        // Es gibt keinen anderen Weg: jeder Schreibvorgang ist bereits dauerhaft
        self.write_profile()
    }

    fn release(&mut self) -> Result<()> {
        // Aufgeschobene Aenderungen duerfen beim Beenden nicht verlorengehen
        if self.pending_since.is_some() {
            self.write_profile()?;
        }
        Ok(())
    }
}

fn build_device_info(index: usize) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_TRUST, PRODUCT_GXT_923, index),
        name: "Trust GXT 923 YBAR".to_string(),
        vendor: "Trust".to_string(),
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
                EffectKind::Flash,
                EffectKind::ColorCycle,
            ],
            // Kein Direktmodus: jedes Bild waere ein Schreibvorgang im Flash
            direct_mode: false,
            per_zone_color: false,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            always_persistent: true,
            self_colored_effects: Vec::new(),
            device_effects: Vec::new(),
            min_frame_interval_ms: 0,
            firmware_palette: None,
        },
        note: Some(
            concat!(
                "Die Maus gibt ihren Zustand nicht heraus und nimmt Änderungen nur als ganzes ",
                "Profil entgegen. urblightning führt es deshalb selbst, samt DPI-Stufen und ",
                "Abfragerate. Jede Änderung landet im Dauerspeicher, sie wird darum erst nach ",
                "einer kurzen Pause geschrieben und nicht bei jeder Reglerbewegung."
            )
            .to_string(),
        ),
        settings: Vec::new(),
    }
}
