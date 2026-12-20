//! Treiber fuer die Tastatur Sharkoon SKILLER SGK50 S3 ueber VIA.
//!
//! Die Tastatur fuehrt vier Werte: Effekt, Helligkeit, Tempo und Farbe als
//! Farbton und Saettigung. Alle vier lassen sich lesen. Gesetzt wird wie bei
//! VIA nur im Arbeitsspeicher, das ist schnell und schont den Speicher der
//! Tastatur. Dauerhaft abgelegt wird nur auf ausdruecklichen Wunsch, ueber
//! [`RgbDevice::persist`], wie beim Mainboard.
//!
//! Einzelne Tasten lassen sich ueber VIA nicht faerben, einen Direktmodus
//! gibt es deshalb nicht. Dafuer bringt die Firmware 46 eigene Effekte mit, die
//! die Oberflaeche als eigene Liste anbietet.
//!
//! Die Tastatur laesst sich auch selbst umstellen, ueber Tastenkuerzel mit Fn.
//! Der Treiber liest deshalb regelmaessig nach und meldet Abweichungen.

use std::time::{Duration, Instant};

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, DeviceModel, EffectSettings, Error,
    Hsv, ModelKey, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::qmk::effects::{self, HARDWARE_KINDS, HIGHEST};
use crate::qmk::link::exchange;
use crate::qmk::protocol::{Request, Value};
use crate::qmk::{PRODUCT_SGK50_S3, RAW_USAGE, RAW_USAGE_PAGE, SHARKOON_VENDOR_ID};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "qmk-via";

/// Abstand, in dem die Werte nachgelesen werden.
///
/// Vier kurze Anfragen ueber Kabel, zusammen wenige Millisekunden.
const POLL_INTERVAL: Duration = Duration::from_secs(3);

pub struct ViaKeyboardFactory;

impl DriverFactory for ViaKeyboardFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        vec![DeviceModel::usb(
            DRIVER_NAME,
            SHARKOON_VENDOR_ID,
            PRODUCT_SGK50_S3,
            "Sharkoon SKILLER SGK50 S3",
            "Sharkoon",
            DeviceKind::Keyboard,
        )
        .with_note("QMK-Firmware über VIA, 46 eigene Effekte. Einzelne Tasten lassen sich nicht färben.")]
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        if !context.wants(&ModelKey::usb(DRIVER_NAME, SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3)) {
            return Vec::new();
        }

        let filter = InterfaceFilter::new(SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3)
            .with_usage(RAW_USAGE_PAGE, RAW_USAGE);

        HidTransport::open_all(&context.hid, &filter)
            .into_iter()
            .enumerate()
            .filter_map(|(index, opened)| match opened {
                Ok(transport) => match Sgk50s3::open(transport, index) {
                    Ok(keyboard) => Some(Box::new(keyboard) as Box<dyn RgbDevice>),
                    Err(err) => {
                        tracing::warn!("Sharkoon SGK50 S3 antwortet nicht über VIA: {err}");
                        None
                    }
                },
                Err(err) => {
                    tracing::warn!("Sharkoon SGK50 S3 nicht erreichbar: {err}");
                    None
                }
            })
            .collect()
    }
}

/// Die vier Werte, wie die Tastatur sie fuehrt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lighting {
    effect: u8,
    brightness: u8,
    speed: u8,
    hue: u8,
    saturation: u8,
}

impl Lighting {
    fn read(transport: &HidTransport) -> Result<Self> {
        let get = |value| exchange(transport, &Request::get(value));
        let color = get(Value::Color)?;
        Ok(Self {
            effect: get(Value::Effect)?[3],
            brightness: get(Value::Brightness)?[3],
            speed: get(Value::Speed)?[3],
            hue: color[3],
            saturation: color[4],
        })
    }

    /// Uebersetzt einen Effekt der Oberflaeche in die Werte der Tastatur.
    ///
    /// Die Firmware fuehrt Farbe und Helligkeit getrennt. Eine dunkle Farbe
    /// wird deshalb als ihr Farbton mit entsprechend kleinerer Helligkeit
    /// geschrieben, bei Effekten, die die Farbe gar nicht verwenden, zaehlt
    /// nur der Regler.
    fn from_effect(effect: &EffectSettings, current: &Lighting) -> Option<Self> {
        let id = match effect.device_effect {
            Some(id) if id <= u16::from(HIGHEST) => id as u8,
            _ => effects::for_kind(effect.kind)?,
        };

        let hsv = Hsv::from_rgb(effect.color(0));
        let colored = effects::uses_color(id);
        let level = if colored { effect.brightness * hsv.value } else { effect.brightness };

        Some(Self {
            effect: id,
            brightness: to_byte(level),
            speed: to_byte(effect.speed),
            // Ohne Farbe bleibt die bisherige stehen, damit ein Wechsel ueber
            // einen Regenbogen sie nicht verliert
            hue: if colored { to_byte(hsv.hue / 360.0) } else { current.hue },
            saturation: if colored { to_byte(hsv.saturation) } else { current.saturation },
        })
    }

    /// Umkehrung fuer die Anzeige.
    fn to_effect(self) -> EffectSettings {
        let (kind, device_effect) = effects::describe(self.effect);
        let hsv = Hsv::new(f32::from(self.hue) / 255.0 * 360.0, f32::from(self.saturation) / 255.0, 1.0);
        EffectSettings {
            kind,
            device_effect,
            colors: vec![hsv.to_rgb()],
            speed: f32::from(self.speed) / 255.0,
            brightness: f32::from(self.brightness) / 255.0,
            ..EffectSettings::default()
        }
        .normalized()
    }
}

fn to_byte(fraction: f32) -> u8 {
    let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    (fraction * 255.0).round() as u8
}

pub struct Sgk50s3 {
    transport: HidTransport,
    info: DeviceInfo,
    /// Was die Tastatur nach Kenntnis des Treibers gerade zeigt.
    current: Lighting,
    last_poll: Instant,
    changed_on_device: bool,
}

impl Sgk50s3 {
    fn open(transport: HidTransport, index: usize) -> Result<Self> {
        let current = Lighting::read(&transport)?;
        Ok(Self {
            transport,
            info: build_device_info(index),
            current,
            last_poll: Instant::now(),
            changed_on_device: false,
        })
    }

    /// Schreibt nur die Werte, die sich geaendert haben.
    fn write(&mut self, wanted: Lighting) -> Result<()> {
        let set = |value, data: &[u8]| exchange(&self.transport, &Request::set(value, data));

        if wanted.effect != self.current.effect {
            set(Value::Effect, &[wanted.effect])?;
        }
        if (wanted.hue, wanted.saturation) != (self.current.hue, self.current.saturation) {
            set(Value::Color, &[wanted.hue, wanted.saturation])?;
        }
        if wanted.brightness != self.current.brightness {
            set(Value::Brightness, &[wanted.brightness])?;
        }
        if wanted.speed != self.current.speed {
            set(Value::Speed, &[wanted.speed])?;
        }

        self.current = wanted;
        Ok(())
    }
}

impl RgbDevice for Sgk50s3 {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()> {
        if zone_index != 0 {
            return Err(Error::ZoneNotFound { device: self.info.id.clone(), zone: zone_index });
        }
        let wanted = Lighting::from_effect(effect, &self.current).ok_or_else(|| {
            Error::unsupported(
                &self.info.id,
                format!("Effekt {} kennt die Tastatur nicht", effect.kind.label()),
            )
        })?;
        self.write(wanted)
    }

    fn current_effect(&self, zone_index: usize) -> Option<EffectSettings> {
        (zone_index == 0).then(|| self.current.to_effect())
    }

    fn take_external_changes(&mut self) -> Vec<(usize, EffectSettings)> {
        if std::mem::take(&mut self.changed_on_device) {
            vec![(0, self.current.to_effect())]
        } else {
            Vec::new()
        }
    }

    fn flush(&mut self) -> Result<()> {
        if self.last_poll.elapsed() < POLL_INTERVAL {
            return Ok(());
        }
        self.last_poll = Instant::now();

        match Lighting::read(&self.transport) {
            Ok(read) if read != self.current => {
                tracing::info!("Sharkoon SGK50 S3: an der Tastatur umgestellt auf Effekt {}", read.effect);
                self.current = read;
                self.changed_on_device = true;
            }
            Ok(_) => {}
            Err(err) => tracing::debug!("Sharkoon SGK50 S3: Nachlesen fehlgeschlagen: {err}"),
        }
        Ok(())
    }

    fn write_frame(&mut self, _frame: &DeviceFrame) -> Result<()> {
        Err(Error::unsupported(&self.info.id, "Einzelne Tasten lassen sich über VIA nicht färben"))
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled {
            return Err(Error::unsupported(&self.info.id, "VIA kennt keinen Direktmodus"));
        }
        Ok(())
    }

    fn persist(&mut self) -> Result<()> {
        exchange(&self.transport, &Request::save()).map(|_| ())
    }
}

fn build_device_info(index: usize) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, SHARKOON_VENDOR_ID, PRODUCT_SGK50_S3, index),
        name: "Sharkoon SKILLER SGK50 S3".to_string(),
        vendor: "Sharkoon".to_string(),
        kind: DeviceKind::Keyboard,
        driver: DRIVER_NAME.to_string(),
        transport: "hidraw".to_string(),
        zones: vec![Zone::single(0, "Tastenfeld")],
        capabilities: Capabilities {
            controllable: true,
            hardware_effects: HARDWARE_KINDS.to_vec(),
            direct_mode: false,
            per_zone_color: false,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            // Gesetzt wird nur im Arbeitsspeicher, gesichert auf Wunsch
            always_persistent: false,
            self_colored_effects: Vec::new(),
            device_effects: effects::device_effects(),
            min_frame_interval_ms: 0,
            firmware_palette: None,
        },
        note: Some(
            concat!(
                "Änderungen gehen wie bei VIA zunächst nur in den Arbeitsspeicher der Tastatur. ",
                "„In das Gerät schreiben“ legt sie dauerhaft ab, sonst gilt nach dem Aus- und ",
                "Einstecken wieder der gespeicherte Zustand. Unter den allgemeinen Effekten ",
                "stehen alle 46 Effekte der Firmware zur Auswahl."
            )
            .to_string(),
        ),
        settings: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::{EffectKind, Rgb};

    const CURRENT: Lighting = Lighting { effect: 1, brightness: 255, speed: 111, hue: 9, saturation: 255 };

    #[test]
    fn general_effects_pick_their_firmware_effect() {
        let effect = EffectSettings { kind: EffectKind::Breathing, ..EffectSettings::default() };
        assert_eq!(Lighting::from_effect(&effect, &CURRENT).unwrap().effect, 5);

        let effect = EffectSettings { kind: EffectKind::Flash, ..EffectSettings::default() };
        assert!(Lighting::from_effect(&effect, &CURRENT).is_none());
    }

    #[test]
    fn a_device_effect_wins_over_the_general_one() {
        let effect = EffectSettings {
            kind: EffectKind::Twinkle,
            device_effect: Some(32),
            ..EffectSettings::default()
        };
        assert_eq!(Lighting::from_effect(&effect, &CURRENT).unwrap().effect, 32);
    }

    #[test]
    fn dark_colours_become_less_brightness() {
        let effect = EffectSettings {
            kind: EffectKind::Static,
            colors: vec![Rgb::new(128, 0, 0)],
            brightness: 1.0,
            ..EffectSettings::default()
        };
        let lighting = Lighting::from_effect(&effect, &CURRENT).unwrap();
        assert_eq!((lighting.hue, lighting.saturation), (0, 255));
        assert_eq!(lighting.brightness, 128);
    }

    #[test]
    fn effects_without_colour_keep_the_previous_one() {
        let effect = EffectSettings {
            kind: EffectKind::Rainbow,
            colors: vec![Rgb::new(0, 0, 255)],
            ..EffectSettings::default()
        };
        let lighting = Lighting::from_effect(&effect, &CURRENT).unwrap();
        assert_eq!((lighting.hue, lighting.saturation), (CURRENT.hue, CURRENT.saturation));
    }

    #[test]
    fn values_read_from_the_keyboard_round_trip() {
        // Am Geraet gelesen: einfarbig, volle Helligkeit, Tempo 111, Farbton 9
        let effect = CURRENT.to_effect();
        assert_eq!(effect.kind, EffectKind::Static);
        assert_eq!(effect.device_effect, None);
        assert_eq!(Lighting::from_effect(&effect, &CURRENT), Some(CURRENT));
    }
}
