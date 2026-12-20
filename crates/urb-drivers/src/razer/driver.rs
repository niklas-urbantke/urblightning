//! Treiber fuer Razer-Maeuse mit erweiterter Matrix, derzeit die Mamba Elite.
//!
//! Die Maus fuehrt je Zone einen Effekt und eine Helligkeit. Beides laesst
//! sich fluechtig setzen, also ohne den Flash-Speicher zu beschreiben; das ist
//! der Unterschied zu den beiden aelteren Maeusen im Projekt, bei denen jede
//! Aenderung im Dauerspeicher landet. Gesammelt werden muss hier deshalb
//! nichts, und gerechnete Effekte sind unbedenklich.
//!
//! Beide Wege stehen zur Verfuegung:
//!
//! - Die Firmware kennt Statisch, Atmen, Farbatmen, Farbwechsel, Funkeln und
//!   ihre Welle. Letztere ist Razers eigener Regenbogen, der ueber alle zwanzig
//!   Leuchtstellen laeuft, und laeuft ohne urblightning weiter.
//! - Im Direktmodus nimmt die Maus ein Bild aus zwanzig Farbwerten an. Die
//!   Reihenfolge steht in [`crate::razer::model`].
//!
//! Was die Maus nicht verraet, ist ihr eingestellter Effekt: lesen laesst sich
//! nur die Helligkeit. Der Treiber fuehrt den Effekt deshalb als Schattenkopie.
//! Umgestellt werden kann die Maus ohne urblightning ohnehin nur von Synapse,
//! und das laeuft unter Linux nicht.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceModel, EffectKind, EffectSettings, Error,
    Hsv, Result, Rgb, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::razer::link::{exchange, send};
use crate::razer::model::{RazerModel, MODELS};
use crate::razer::protocol::{self, FirmwareEffect, Storage};
use crate::razer::{CONTROL_INTERFACE, CONTROL_USAGE, CONTROL_USAGE_PAGE, VENDOR_ID};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "razer";

/// Effekte, die die Firmware selbst rechnet.
const HARDWARE_KINDS: [EffectKind; 6] = [
    EffectKind::Off,
    EffectKind::Static,
    EffectKind::Breathing,
    EffectKind::ColorBreathing,
    EffectKind::ColorCycle,
    EffectKind::Rainbow,
];

/// Effekte, deren Farben die Firmware selbst erzeugt.
const SELF_COLORED: [EffectKind; 3] = [
    EffectKind::ColorBreathing,
    EffectKind::ColorCycle,
    EffectKind::Rainbow,
];

/// Laufrichtung der Welle. Die Firmware nimmt eins und zwei, so steht es im
/// Geraeteeintrag von OpenRazer (`WAVE_DIRS`).
const WAVE_FORWARD: u8 = 0x01;
const WAVE_BACKWARD: u8 = 0x02;

pub struct RazerMouseFactory;

impl DriverFactory for RazerMouseFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn models(&self) -> Vec<DeviceModel> {
        MODELS
            .iter()
            .map(|model| {
                DeviceModel::usb(DRIVER_NAME, VENDOR_ID, model.product_id, model.name, "Razer", model.kind)
                    .with_note(model.note)
            })
            .collect()
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let mut devices: Vec<Box<dyn RgbDevice>> = Vec::new();

        for model in MODELS {
            let key = urb_core::ModelKey::usb(DRIVER_NAME, VENDOR_ID, model.product_id);
            if !context.wants(&key) {
                continue;
            }

            let filter = InterfaceFilter::new(VENDOR_ID, model.product_id)
                .with_usage(CONTROL_USAGE_PAGE, CONTROL_USAGE)
                .with_interface(CONTROL_INTERFACE);

            for (index, opened) in HidTransport::open_all(&context.hid, &filter).into_iter().enumerate() {
                match opened {
                    Ok(transport) => match RazerMouse::open(transport, model, index) {
                        Ok(mouse) => devices.push(Box::new(mouse)),
                        Err(err) => tracing::warn!("{} antwortet nicht: {err}", model.name),
                    },
                    Err(err) => tracing::warn!("{} nicht erreichbar: {err}", model.name),
                }
            }
        }

        devices
    }
}

/// Was aus einem Effekt der Oberflaeche fuer die Firmware wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FirmwareSetting {
    effect: FirmwareEffect,
    /// Laufrichtung oder Unterart, je nach Effekt.
    flags: u8,
    /// Tempo. Kleinere Werte laufen schneller.
    rate: u8,
    /// Farbe, soweit der Effekt eine verwendet.
    color: Option<Rgb>,
    /// Helligkeit, die getrennt gesetzt wird.
    brightness: u8,
}

impl FirmwareSetting {
    /// Uebersetzt einen Effekt, soweit die Firmware ihn kennt.
    ///
    /// Die Firmware fuehrt Farbe und Helligkeit getrennt, wie bei der
    /// VIA-Tastatur: eine dunkle Farbe wird als ihr Farbton mit kleinerer
    /// Helligkeit geschrieben.
    fn from_effect(effect: &EffectSettings) -> Option<Self> {
        let hsv = Hsv::from_rgb(effect.color(0));

        let (firmware, flags, rate, colored) = match effect.kind {
            EffectKind::Off => (FirmwareEffect::Off, 0, 0, false),
            EffectKind::Static => (FirmwareEffect::Static, 0, 0, true),
            EffectKind::Breathing => (FirmwareEffect::Breathing, 0, 0, true),
            // Atmen ohne Farbangabe laesst die Firmware die Farbe selbst waehlen
            EffectKind::ColorBreathing => (FirmwareEffect::Breathing, 0, 0, false),
            EffectKind::ColorCycle => (FirmwareEffect::SpectrumCycle, 0, 0, false),
            // Razers Welle ist ein Regenbogen ueber die Leuchtstellen, also
            // das, was urblightning Regenbogen nennt. Die Welle von
            // urblightning verlaeuft dagegen zwischen zwei gewaehlten Farben
            // und bleibt deshalb dem Direktmodus vorbehalten.
            EffectKind::Rainbow => (
                FirmwareEffect::Wave,
                match effect.direction {
                    urb_core::Direction::Forward => WAVE_FORWARD,
                    urb_core::Direction::Backward => WAVE_BACKWARD,
                },
                wave_rate(effect.speed),
                false,
            ),
            // Den stehenden Regenbogen kennt die Firmware nicht: ihre Welle
            // laeuft immer. Er wird als einziges Bild gerechnet.
            EffectKind::RainbowStill
            | EffectKind::Wave
            | EffectKind::Flash
            | EffectKind::Twinkle => return None,
        };

        let level = if colored { effect.brightness * hsv.value } else { effect.brightness };

        Some(Self {
            effect: firmware,
            flags,
            rate,
            color: colored.then(|| Hsv::new(hsv.hue, hsv.saturation, 1.0).to_rgb()),
            brightness: to_byte(level),
        })
    }
}

/// Tempo der Welle. Die Firmware zaehlt andersherum: kleinere Werte laufen
/// schneller. Razers eigener Standardwert ist 0x28, der liegt hier in der
/// Mitte des Reglers.
fn wave_rate(speed: f32) -> u8 {
    const SLOWEST: f32 = 0x50 as f32;
    const FASTEST: f32 = 0x0A as f32;
    let speed = if speed.is_finite() { speed.clamp(0.0, 1.0) } else { 0.5 };
    (SLOWEST - speed * (SLOWEST - FASTEST)).round() as u8
}

fn to_byte(fraction: f32) -> u8 {
    let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    (fraction * 255.0).round() as u8
}

pub struct RazerMouse {
    transport: HidTransport,
    info: DeviceInfo,
    model: &'static RazerModel,
    /// Ob die Maus gerade auf das selbst gerechnete Bild eingestellt ist.
    direct: bool,
    /// Das zuletzt geschriebene Bild. Gleiche Bilder werden uebersprungen,
    /// weil ein Bild auch dann ueber den Steuerendpunkt geht, wenn sich nichts
    /// geaendert hat.
    last_frame: Vec<Rgb>,
    /// Wie viele verschiedene Bilder seit dem Scharfschalten geschrieben
    /// wurden. Daran erkennt [`RgbDevice::release`], ob ein bewegter Effekt
    /// lief oder ein stehendes Bild gewollt war.
    distinct_frames: usize,
    /// Was der Treiber zuletzt je Zone gesetzt hat, fuer das dauerhafte Ablegen.
    current: Vec<Option<FirmwareSetting>>,
}

impl RazerMouse {
    fn open(transport: HidTransport, model: &'static RazerModel, index: usize) -> Result<Self> {
        // Erst lesen: die Firmware-Version ist die einzige Anfrage, die jedes
        // Modell beantwortet, und belegt, dass der Kanal der richtige ist.
        let version = exchange(&transport, &protocol::firmware_version(model.transaction_id))?;
        let version = version.arguments();
        tracing::info!(
            "{} gefunden, Firmware {}.{}",
            model.name,
            version.first().copied().unwrap_or(0),
            version.get(1).copied().unwrap_or(0)
        );

        Ok(Self {
            transport,
            info: build_device_info(model, index),
            model,
            direct: false,
            last_frame: Vec::new(),
            distinct_frames: 0,
            current: vec![None; model.zones.len()],
        })
    }

    fn zone(&self, zone_index: usize) -> Result<&'static crate::razer::model::ZoneLayout> {
        self.model
            .zones
            .get(zone_index)
            .ok_or_else(|| Error::ZoneNotFound { device: self.info.id.clone(), zone: zone_index })
    }

    /// Schreibt Effekt und Helligkeit einer Zone.
    fn write(&mut self, zone_index: usize, setting: FirmwareSetting, storage: Storage) -> Result<()> {
        let led_id = self.zone(zone_index)?.led_id;
        let colors: Vec<Rgb> = setting.color.into_iter().collect();

        exchange(
            &self.transport,
            &protocol::effect(
                self.model.transaction_id,
                storage,
                led_id,
                setting.effect,
                setting.flags,
                setting.rate,
                &colors,
            ),
        )?;
        exchange(
            &self.transport,
            &protocol::brightness(self.model.transaction_id, storage, led_id, setting.brightness),
        )?;

        self.direct = false;
        self.current[zone_index] = Some(setting);
        Ok(())
    }
}

impl RgbDevice for RazerMouse {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, zone_index: usize, effect: &EffectSettings) -> Result<()> {
        let setting = FirmwareSetting::from_effect(effect).ok_or_else(|| {
            Error::unsupported(
                &self.info.id,
                format!("Effekt {} kennt die Firmware nicht", effect.kind.label()),
            )
        })?;
        self.write(zone_index, setting, Storage::Volatile)
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if !enabled {
            self.direct = false;
            return Ok(());
        }
        if self.direct {
            return Ok(());
        }

        exchange(&self.transport, &protocol::custom_frame_mode(self.model.transaction_id))?;
        // Die Helligkeit gilt auch fuer das selbst gerechnete Bild. Stand sie
        // von einem frueheren Effekt niedrig, kaeme das Bild gedaempft an.
        for zone in self.model.zones {
            exchange(
                &self.transport,
                &protocol::brightness(self.model.transaction_id, Storage::Volatile, zone.led_id, 0xFF),
            )?;
        }

        self.direct = true;
        self.last_frame.clear();
        self.distinct_frames = 0;
        Ok(())
    }

    fn write_frame(&mut self, frame: &DeviceFrame) -> Result<()> {
        self.set_direct_mode(true)?;

        // Die Zonen in die Reihenfolge der Firmware bringen
        let mut picture = vec![Rgb::BLACK; self.model.columns];
        for (zone_index, layout) in self.model.zones.iter().enumerate() {
            let Some(zone_frame) = frame.zone(zone_index) else {
                continue;
            };
            for (offset, led) in zone_frame.leds.iter().take(layout.led_count).enumerate() {
                picture[layout.first_column + offset] = *led;
            }
        }

        if picture == self.last_frame {
            return Ok(());
        }

        let last = (self.model.columns - 1) as u8;
        send(
            &self.transport,
            &protocol::frame_row(self.model.transaction_id, 0, 0, last, &picture),
        )?;
        self.last_frame = picture;
        self.distinct_frames += 1;
        Ok(())
    }

    /// Legt die zuletzt gesetzten Effekte dauerhaft in der Maus ab.
    fn persist(&mut self) -> Result<()> {
        if self.direct {
            return Err(Error::unsupported(
                &self.info.id,
                "Ein gerechneter Effekt lässt sich nicht in der Maus ablegen",
            ));
        }

        for zone_index in 0..self.model.zones.len() {
            let Some(setting) = self.current[zone_index] else {
                continue;
            };
            self.write(zone_index, setting, Storage::Persistent)?;
        }
        Ok(())
    }

    /// Beim Beenden bekommt die Maus Razers eigenen Regenbogen &ndash; aber
    /// nur, wenn ein bewegter Effekt lief.
    ///
    /// Ohne das bliebe sie auf dem Standbild eines bewegten Effekts stehen.
    /// Ein Firmware-Effekt laeuft dagegen weiter, auch wenn urblightning
    /// nicht mehr laeuft.
    ///
    /// Stand dagegen ein stehendes Bild, etwa der stehende Regenbogen, dann
    /// ist genau das gewollt, und es bleibt. Das Bild haelt sich ohnehin ohne
    /// die Anwendung, solange die Maus mit Strom versorgt ist. Erkennbar ist
    /// der Fall daran, dass nur ein einziges Bild geschrieben wurde.
    fn release(&mut self) -> Result<()> {
        if !self.direct || self.distinct_frames <= 1 {
            return Ok(());
        }

        for zone in self.model.zones {
            exchange(
                &self.transport,
                &protocol::effect(
                    self.model.transaction_id,
                    Storage::Volatile,
                    zone.led_id,
                    FirmwareEffect::Wave,
                    WAVE_FORWARD,
                    0x28,
                    &[],
                ),
            )?;
        }
        self.direct = false;
        Ok(())
    }
}

fn build_device_info(model: &'static RazerModel, index: usize) -> DeviceInfo {
    let zones = model
        .zones
        .iter()
        .enumerate()
        .map(|(index, layout)| Zone {
            index,
            name: layout.name.to_string(),
            kind: layout.kind,
            led_count: layout.led_count,
            resizable: false,
        })
        .collect();

    DeviceInfo {
        id: DeviceId::new(DRIVER_NAME, VENDOR_ID, model.product_id, index),
        name: model.name.to_string(),
        vendor: "Razer".to_string(),
        kind: model.kind,
        driver: DRIVER_NAME.to_string(),
        transport: "hidraw".to_string(),
        zones,
        capabilities: Capabilities {
            controllable: true,
            hardware_effects: HARDWARE_KINDS.to_vec(),
            direct_mode: true,
            per_zone_color: true,
            hardware_brightness: true,
            hardware_speed: true,
            persistent: true,
            always_persistent: false,
            self_colored_effects: SELF_COLORED.to_vec(),
            device_effects: Vec::new(),
            // Ein Bild ist ein einziger Bericht ueber den Steuerendpunkt
            min_frame_interval_ms: 20,
            firmware_palette: None,
        },
        note: Some(model.note.to_string()),
        settings: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::{Direction, ZoneKind};

    fn settings(kind: EffectKind) -> EffectSettings {
        EffectSettings { kind, ..EffectSettings::default() }
    }

    #[test]
    fn the_rainbow_becomes_razers_own_wave() {
        let effect = EffectSettings { speed: 0.5, ..settings(EffectKind::Rainbow) };
        let setting = FirmwareSetting::from_effect(&effect).unwrap();

        assert_eq!(setting.effect, FirmwareEffect::Wave);
        assert_eq!(setting.flags, WAVE_FORWARD);
        assert_eq!(setting.color, None, "die Welle färbt sich selbst");
    }

    #[test]
    fn the_wave_runs_the_other_way_on_request() {
        let effect = EffectSettings { direction: Direction::Backward, ..settings(EffectKind::Rainbow) };
        assert_eq!(FirmwareSetting::from_effect(&effect).unwrap().flags, WAVE_BACKWARD);
    }

    #[test]
    fn a_faster_wave_gets_a_smaller_rate() {
        assert!(wave_rate(1.0) < wave_rate(0.0));
        assert_eq!(wave_rate(0.5), 0x2D);
    }

    #[test]
    fn a_dark_colour_becomes_less_brightness() {
        let effect = EffectSettings {
            colors: vec![Rgb::new(128, 0, 0)],
            brightness: 1.0,
            ..settings(EffectKind::Static)
        };
        let setting = FirmwareSetting::from_effect(&effect).unwrap();

        assert_eq!(setting.color, Some(Rgb::new(255, 0, 0)), "voller Farbton");
        assert_eq!(setting.brightness, 128);
    }

    #[test]
    fn effects_the_firmware_lacks_are_refused() {
        for kind in [EffectKind::Wave, EffectKind::Flash, EffectKind::Twinkle] {
            assert!(
                FirmwareSetting::from_effect(&settings(kind)).is_none(),
                "{kind:?} sollte dem Direktmodus überlassen werden"
            );
        }
    }

    #[test]
    fn every_hardware_effect_really_translates() {
        for kind in HARDWARE_KINDS {
            assert!(
                FirmwareSetting::from_effect(&settings(kind)).is_some(),
                "{kind:?} ist als Firmware-Effekt gemeldet, lässt sich aber nicht übersetzen"
            );
        }
    }

    #[test]
    fn the_device_description_matches_the_model() {
        let info = build_device_info(&crate::razer::model::MAMBA_ELITE, 0);

        assert_eq!(info.zones.len(), 4);
        assert_eq!(info.total_led_count(), 20);
        assert_eq!(info.id.as_str(), "razer:1532:006c:0");
        assert_eq!(info.zones[2].kind, ZoneKind::Linear);
    }
}
