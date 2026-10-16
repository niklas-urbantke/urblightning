//! Die RGB-Speicherriegel des Rechners als Gruppe.
//!
//! Die Riegel haben keine eigene USB-Kennung und erscheinen in urblightning
//! nicht als eigenes Geraet, sondern als Zonen des Mainboards, in dessen
//! Steckplaetzen sie sitzen. Diese Gruppe liefert dafuer Erkennung, Effekte
//! und Direktmodus.

use urb_core::{EffectSettings, Error, Result, Rgb};

use crate::ene::link::SmbusLink;
use crate::ene::protocol::{
    color_bytes, color_from_bytes, native_mode, parse_version, speed_from_value, speed_value, EneMode,
    APPLY, CONFIG_LED_COUNT, POWER_ON_ADDRESS, RAM_ADDRESSES, REG_APPLY, REG_COLORS_DIRECT,
    REG_COLORS_EFFECT, REG_CONFIG_TABLE, REG_DEVICE_NAME, REG_DIRECT, REG_DIRECTION, REG_I2C_ADDRESS,
    REG_MODE, REG_SLOT_INDEX, REG_SPEED, SLOT_COUNT, SUPPORTED_VERSIONS,
};

/// Ein erkannter Riegel.
#[derive(Debug, Clone)]
pub struct DramModule {
    pub address: u16,
    pub led_count: usize,
    /// Zuletzt im Direktmodus geschriebene Farben, um Gleiches nicht erneut
    /// ueber den langsamen Bus zu schicken.
    last_frame: Option<Vec<Rgb>>,
}

/// Alle Riegel an einem Bus.
pub struct DramSet {
    link: SmbusLink,
    modules: Vec<DramModule>,
    direct_mode: bool,
}

impl DramSet {
    /// Sucht die Riegel. Ohne Bus, Rechte oder Riegel kommt `None` zurueck,
    /// das Mainboard laeuft dann ohne RAM-Zonen weiter.
    pub fn discover() -> Option<Self> {
        let mut link = match SmbusLink::open_dram_bus() {
            Ok(link) => link,
            Err(err) => {
                tracing::info!("Speicherriegel nicht erreichbar: {err}");
                return None;
            }
        };

        distribute_addresses(&mut link);

        let modules: Vec<DramModule> = RAM_ADDRESSES
            .iter()
            .filter_map(|&address| identify(&mut link, address))
            .collect();

        if modules.is_empty() {
            tracing::info!("{}: keine ansteuerbaren Speicherriegel", link.path().display());
            return None;
        }
        for module in &modules {
            tracing::info!(
                "{}: Speicherriegel an 0x{:02x} mit {} LEDs",
                link.path().display(),
                module.address,
                module.led_count
            );
        }
        Some(Self { link, modules, direct_mode: false })
    }

    pub fn modules(&self) -> &[DramModule] {
        &self.modules
    }

    fn module(&self, index: usize) -> Result<&DramModule> {
        self.modules
            .get(index)
            .ok_or_else(|| Error::transport(format!("Speicherriegel {} unbekannt", index + 1)))
    }

    /// Setzt einen eingebauten Effekt auf einem Riegel.
    pub fn apply_effect(&mut self, index: usize, effect: &EffectSettings) -> Result<()> {
        let module = self.module(index)?.clone();
        let mode = native_mode(effect.kind)
            .ok_or_else(|| Error::transport(format!("Effekt {} nur in Software", effect.kind.label())))?;

        // Eine eigene Helligkeit hat der Baustein nicht, sie steckt in den Farben
        let color = effect.color(0).scaled(effect.brightness);
        let colors = vec![color; module.led_count];
        let address = module.address;

        self.link.ene_write(address, REG_MODE, mode as u8)?;
        self.link.ene_write(address, REG_SPEED, speed_value(effect.speed))?;
        self.link.ene_write(address, REG_DIRECTION, 0)?;
        self.link.ene_write(address, REG_APPLY, APPLY)?;
        if mode.uses_colors() {
            self.link.ene_write_block(address, REG_COLORS_EFFECT, &color_bytes(&colors))?;
        }
        // Wie bei OpenRGB: die eingebauten Effekte erst nach dem Effekt einschalten
        self.link.ene_write(address, REG_DIRECT, 0)?;
        self.link.ene_write(address, REG_APPLY, APPLY)?;

        if let Some(module) = self.modules.get_mut(index) {
            module.last_frame = None;
        }
        Ok(())
    }

    /// Liest den eingebauten Effekt eines Riegels.
    pub fn read_effect(&mut self, index: usize) -> Option<EffectSettings> {
        let address = self.module(index).ok()?.address;
        if self.link.ene_read(address, REG_DIRECT).ok()? != 0 {
            return None;
        }
        let mode = EneMode::from_raw(self.link.ene_read(address, REG_MODE).ok()?)?;
        let speed = speed_from_value(self.link.ene_read(address, REG_SPEED).ok()?);
        let mut first = [0_u8; 3];
        for (offset, byte) in first.iter_mut().enumerate() {
            *byte = self.link.ene_read(address, REG_COLORS_EFFECT + offset as u16).ok()?;
        }
        Some(
            EffectSettings {
                kind: mode.kind(),
                colors: vec![color_from_bytes(first)],
                speed,
                ..EffectSettings::default()
            }
            .normalized(),
        )
    }

    /// Schaltet alle Riegel in den Direktmodus oder zurueck zu ihren Effekten.
    pub fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        if enabled == self.direct_mode {
            return Ok(());
        }
        for index in 0..self.modules.len() {
            let address = self.modules[index].address;
            self.link.ene_write(address, REG_DIRECT, u8::from(enabled))?;
            self.link.ene_write(address, REG_APPLY, APPLY)?;
            self.modules[index].last_frame = None;
        }
        self.direct_mode = enabled;
        Ok(())
    }

    /// Schreibt die Farben eines Riegels im Direktmodus.
    ///
    /// Gleiche Farben wie zuletzt werden uebersprungen. Der SMBus braucht fuer
    /// acht LEDs gut ein Dutzend Uebertragungen zu je rund zwei Millisekunden.
    pub fn write_frame(&mut self, index: usize, leds: &[Rgb]) -> Result<()> {
        self.set_direct_mode(true)?;
        let module = self.module(index)?;
        let mut colors = leds.to_vec();
        colors.resize(module.led_count, Rgb::BLACK);
        if module.last_frame.as_ref() == Some(&colors) {
            return Ok(());
        }
        let address = module.address;
        self.link.ene_write_block(address, REG_COLORS_DIRECT, &color_bytes(&colors))?;
        self.modules[index].last_frame = Some(colors);
        Ok(())
    }
}

/// Verteilt Riegel, die noch an der Einschaltadresse sitzen, auf eigene
/// Adressen. Ablauf genau wie in `DetectENESMBusDRAMControllers` von OpenRGB:
/// je Steckplatz die naechste freie Adresse waehlen, Steckplatz und Adresse
/// setzen. Nur der Riegel in diesem Steckplatz nimmt die Adresse an. Antwortet
/// an der Einschaltadresse niemand mehr, ist alles verteilt.
///
/// Zusaetzlich zu OpenRGB wird vorher geprueft, ob an der Einschaltadresse
/// wirklich ein ENE-Baustein antwortet.
fn distribute_addresses(link: &mut SmbusLink) {
    if !answers_like_ene(link, POWER_ON_ADDRESS) {
        return;
    }
    tracing::info!("Speicherriegel an der Einschaltadresse, verteile sie");

    let mut candidates = RAM_ADDRESSES.iter().copied();
    for slot in 0..SLOT_COUNT {
        if link.read_byte(POWER_ON_ADDRESS).is_err() {
            break;
        }
        let Some(free) = candidates.find(|&address| link.read_byte(address).is_err()) else {
            break;
        };
        tracing::debug!("Steckplatz {slot} auf Adresse 0x{free:02x}");
        let assigned = link
            .ene_write(POWER_ON_ADDRESS, REG_SLOT_INDEX, slot)
            .and_then(|()| link.ene_write(POWER_ON_ADDRESS, REG_I2C_ADDRESS, (free as u8) << 1));
        if let Err(err) = assigned {
            tracing::warn!("Verteilen der Speicherriegel abgebrochen: {err}");
            break;
        }
    }
}

/// Erkennungsprobe von OpenRGB: die Register `0xA0` bis `0xAF` des Bausteins
/// liefern ihre eigene Nummer ab null.
fn answers_like_ene(link: &mut SmbusLink, address: u16) -> bool {
    if link.read_byte(address).is_err() && link.read_byte_data(address, 0x00).is_err() {
        return false;
    }
    (0xA0_u8..0xB0).all(|register| link.read_byte_data(address, register).ok() == Some(register - 0xA0))
}

/// Wie oft eine unbekannte Kennung gelesen wird, bevor der Riegel als fremd gilt.
const IDENTIFY_ATTEMPTS: u32 = 4;
const IDENTIFY_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(250);

fn read_version(link: &mut SmbusLink, address: u16) -> Option<String> {
    let mut raw = [0_u8; 16];
    for (offset, byte) in raw.iter_mut().enumerate() {
        *byte = link.ene_read(address, REG_DEVICE_NAME + offset as u16).ok()?;
    }
    Some(parse_version(&raw))
}

/// Prueft eine Adresse und liest Kennung und LED-Zahl.
fn identify(link: &mut SmbusLink, address: u16) -> Option<DramModule> {
    if !answers_like_ene(link, address) {
        return None;
    }

    // Greift ein anderes Programm zugleich auf den Riegel zu, verschiebt es
    // den Registerzeiger, und die Kennung kommt verstuemmelt an. Beim
    // Anmelden passiert das mit dem Profil von OpenRGB: gelesen wurde einmal
    // "UDA0-E6K5-0101". Deshalb wird eine unbekannte Kennung mehrfach gelesen.
    let mut version = String::new();
    for attempt in 1..=IDENTIFY_ATTEMPTS {
        version = read_version(link, address)?;
        if SUPPORTED_VERSIONS.contains(&version.as_str()) {
            break;
        }
        tracing::debug!("Speicherriegel an 0x{address:02x}: Kennung {version:?} im {attempt}. Versuch");
        std::thread::sleep(IDENTIFY_RETRY_PAUSE);
    }
    if !SUPPORTED_VERSIONS.contains(&version.as_str()) {
        tracing::info!("Speicherriegel an 0x{address:02x} mit Baustein {version:?} wird nicht angesteuert");
        return None;
    }

    let led_count = usize::from(link.ene_read(address, REG_CONFIG_TABLE + CONFIG_LED_COUNT).ok()?);
    if led_count == 0 {
        return None;
    }
    Some(DramModule { address, led_count, last_frame: None })
}
