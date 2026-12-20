//! Die Effektmaschine: haelt die Geraete und setzt Profile auf ihnen um.
//!
//! Der Ablauf ist immer derselbe. [`LightingEngine::apply_profile`] verteilt das
//! Profil und schreibt alles, was einmalig zu schreiben ist. Danach ruft der
//! Aufrufer regelmaessig [`LightingEngine::tick`] auf, was ausschliesslich die
//! Geraete bedient, die bewegte Effekte in Software brauchen.

use std::collections::HashMap;
use std::time::Instant;

use urb_core::{DeviceFrame, DeviceId, DeviceInfo, EffectSettings, Error, Profile, ZoneFrame};
use urb_drivers::DeviceRegistry;

use crate::planner::{plan, DevicePlan, RenderMode};
use crate::renderer::render;
use crate::timing::RenderContext;

/// Ein Fehler, der genau ein Geraet betrifft.
///
/// Wird gesammelt statt geworfen: ein Geraet, das sich abmeldet, darf die
/// uebrigen nicht daran hindern, ihr Profil zu bekommen.
#[derive(Debug, Clone)]
pub struct DeviceFailure {
    pub device: DeviceId,
    pub message: String,
}

impl DeviceFailure {
    fn new(device: &DeviceId, error: Error) -> Self {
        Self {
            device: device.clone(),
            message: error.to_string(),
        }
    }
}

pub struct LightingEngine {
    registry: DeviceRegistry,
    plans: Vec<DevicePlan>,
    /// Wiederverwendete Puffer, damit nicht jedes Bild neuen Speicher anfordert.
    buffers: HashMap<DeviceId, DeviceFrame>,
    /// Startzeitpunkt des aktuellen Profils. Alle Effekte rechnen relativ dazu,
    /// damit sie beim Profilwechsel gemeinsam von vorn beginnen.
    started: Instant,
}

impl LightingEngine {
    pub fn new(registry: DeviceRegistry) -> Self {
        Self {
            registry,
            plans: Vec::new(),
            buffers: HashMap::new(),
            started: Instant::now(),
        }
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.registry.infos()
    }

    /// Tauscht die Geraete aus, etwa nachdem der Nutzer seine Auswahl
    /// geaendert hat.
    ///
    /// Die bisherigen Geraete werden vorher freigegeben, damit keines im
    /// Direktmodus dunkel stehen bleibt. Plaene und Puffer gelten danach
    /// nicht mehr: sie zeigen auf Geraete, die es hier nicht mehr gibt. Der
    /// Aufrufer muss anschliessend das Profil neu anwenden.
    pub fn replace_registry(&mut self, registry: DeviceRegistry) {
        self.registry.release_all();
        self.registry = registry;
        self.plans.clear();
        self.buffers.clear();
        self.started = Instant::now();
    }

    pub fn device_count(&self) -> usize {
        self.registry.len()
    }

    /// Aendert die eingestellte Streifenlaenge einer Zone.
    ///
    /// Die Laenge steckt in der Geraetebeschreibung und nicht im Profil, weil
    /// sie eine Eigenschaft der Verkabelung ist und nicht der Beleuchtung. Sie
    /// gilt deshalb ueber alle Profile hinweg.
    pub fn set_zone_led_count(&mut self, device: &DeviceId, zone_index: usize, led_count: usize) -> Result<(), Error> {
        self.registry.get_mut(device)?.set_zone_led_count(zone_index, led_count)?;
        // Der bisherige Puffer hat die alte Groesse und wird beim naechsten
        // Anwenden des Profils neu aufgebaut
        self.buffers.remove(device);
        Ok(())
    }

    /// Setzt ein Profil auf allen Geraeten um.
    ///
    /// Gibt die Geraete zurueck, bei denen etwas schiefgegangen ist. Eine leere
    /// Liste bedeutet, dass alles geschrieben wurde.
    pub fn apply_profile(&mut self, profile: &Profile) -> Vec<DeviceFailure> {
        // Streifenlaengen zuerst: sie bestimmen, wie viele Farben die Plaene
        // je Zone rechnen
        let mut failures = self.apply_led_counts(profile);

        self.plans = plan(&self.registry.infos(), profile);
        self.started = Instant::now();
        self.buffers.clear();

        // Die Plaene werden kurz beiseitegelegt, weil das Schreiben die
        // Registrierung veraenderlich braucht
        let plans = std::mem::take(&mut self.plans);

        for entry in &plans {
            if let Err(error) = self.realize(entry) {
                tracing::warn!("{}: {error}", entry.device);
                failures.push(DeviceFailure::new(&entry.device, error));
            }
        }

        self.plans = plans;
        failures
    }

    /// Uebernimmt die im Profil hinterlegten Streifenlaengen.
    ///
    /// Nur wo sie vom aktuellen Wert abweichen. Beim Mainboard ist jede
    /// Aenderung ein Schreibvorgang und schaltet den Direktmodus neu scharf,
    /// das soll nicht bei jeder Farbaenderung geschehen.
    fn apply_led_counts(&mut self, profile: &Profile) -> Vec<DeviceFailure> {
        let mut failures = Vec::new();
        for (id, entry) in &profile.devices {
            let Ok(device) = self.registry.get_mut(id) else {
                continue;
            };
            for (&zone_index, &led_count) in &entry.zone_led_counts {
                let differs = device
                    .info()
                    .zone(zone_index)
                    .is_some_and(|zone| zone.resizable && zone.led_count != led_count);
                if differs {
                    tracing::debug!("{id}: Zone {zone_index} laut Profil auf {led_count} LEDs");
                    if let Err(error) = device.set_zone_led_count(zone_index, led_count) {
                        failures.push(DeviceFailure::new(id, error));
                    }
                }
            }
        }
        failures
    }

    /// Schreibt einen Plan auf sein Geraet.
    fn realize(&mut self, entry: &DevicePlan) -> Result<(), Error> {
        match entry.mode {
            RenderMode::Firmware => {
                let device = self.registry.get_mut(&entry.device)?;
                device.set_direct_mode(false)?;
                for (zone_index, effect) in &entry.zones {
                    device.apply_effect(*zone_index, effect)?;
                }
                Ok(())
            }
            RenderMode::Software => {
                // Die Ausleihe des Geraets endet hier bewusst, damit danach
                // wieder auf die Puffer zugegriffen werden kann
                let buffer = {
                    let device = self.registry.get_mut(&entry.device)?;
                    device.set_direct_mode(true)?;
                    build_buffer(device.info(), entry)
                };
                self.buffers.insert(entry.device.clone(), buffer);

                // Auch statische Effekte brauchen genau ein Bild, sonst bliebe
                // das Geraet nach dem Umschalten in den Direktmodus dunkel
                self.draw(&entry.device, entry, 0.0)
            }
        }
    }

    /// Rechnet und schreibt ein Bild fuer ein Geraet.
    fn draw(&mut self, device_id: &DeviceId, entry: &DevicePlan, elapsed: f32) -> Result<(), Error> {
        let Some(buffer) = self.buffers.get_mut(device_id) else {
            return Ok(());
        };

        for (zone_index, effect) in &entry.zones {
            let Some(zone_frame) = buffer
                .zones
                .iter_mut()
                .find(|candidate| candidate.zone_index == *zone_index)
            else {
                continue;
            };

            let context = RenderContext::new(elapsed, zone_frame.len());
            render(effect, &context, zone_frame);
        }

        self.registry.get_mut(device_id)?.write_frame(buffer)
    }

    /// Zeichnet ein Bild fuer alle Geraete mit bewegten Effekten in Software.
    ///
    /// Ohne solche Geraete kehrt der Aufruf sofort zurueck. Der Aufrufer kann
    /// die Schleife dann ueber [`LightingEngine::needs_ticking`] ganz anhalten.
    pub fn tick(&mut self) -> Vec<DeviceFailure> {
        let elapsed = self.started.elapsed().as_secs_f32();
        let plans = std::mem::take(&mut self.plans);
        let mut failures = Vec::new();

        for entry in &plans {
            if !entry.needs_continuous_frames() {
                continue;
            }
            if let Err(error) = self.draw(&entry.device, entry, elapsed) {
                failures.push(DeviceFailure::new(&entry.device, error));
            }
        }

        self.plans = plans;
        failures
    }

    /// Ob ueberhaupt ein Geraet fortlaufend Bilder braucht.
    pub fn needs_ticking(&self) -> bool {
        self.plans.iter().any(DevicePlan::needs_continuous_frames)
    }

    /// Kuerzester Bildabstand, den alle beteiligten Geraete vertragen.
    ///
    /// Das langsamste Geraet gibt den Takt vor. Ein gemeinsamer Takt ist
    /// einfacher und sieht besser aus als je Geraet eigene Zeitpunkte, bei
    /// denen synchron gedachte Effekte sichtbar auseinanderlaufen.
    pub fn slowest_frame_interval_ms(&self) -> u32 {
        self.registry
            .infos()
            .iter()
            .map(|info| info.capabilities.min_frame_interval_ms)
            .max()
            .unwrap_or(33)
    }

    /// Aendert eine Geraeteeinstellung jenseits der Beleuchtung.
    pub fn set_setting(&mut self, device: &DeviceId, key: &str, value: i64) -> Result<(), Error> {
        self.registry.get_mut(device)?.set_setting(key, value)
    }

    /// Gibt aufgeschobene Schreibvorgaenge ab.
    ///
    /// Manche Geraete sammeln Aenderungen, weil ihr Schreibvorgang teuer ist.
    /// Der Aufruf gibt ihnen regelmaessig Gelegenheit, sie abzugeben.
    pub fn flush(&mut self) -> Vec<DeviceFailure> {
        let mut failures = Vec::new();
        for device in self.registry.iter_mut() {
            if let Err(error) = device.flush() {
                failures.push(DeviceFailure::new(&device.info().id.clone(), error));
            }
        }
        failures
    }

    /// Sammelt ein, was an den Geraeten selbst umgestellt wurde.
    pub fn take_external_changes(&mut self) -> Vec<(DeviceId, usize, EffectSettings)> {
        let mut changes = Vec::new();
        for device in self.registry.iter_mut() {
            let id = device.info().id.clone();
            for (zone, effect) in device.take_external_changes() {
                changes.push((id.clone(), zone, effect));
            }
        }
        changes
    }

    /// Uebernimmt die aktuellen Einstellungen eines Geraets in seinen Flash-Speicher.
    pub fn persist(&mut self, device: &DeviceId) -> Result<(), Error> {
        self.registry.get_mut(device)?.persist()
    }

    /// Gibt alle Geraete frei. Danach ist die Maschine nicht mehr zu gebrauchen.
    pub fn shutdown(&mut self) {
        self.plans.clear();
        self.registry.release_all();
    }
}

/// Legt fuer jede Zone eines Plans einen Puffer in der richtigen Groesse an.
fn build_buffer(info: &DeviceInfo, entry: &DevicePlan) -> DeviceFrame {
    let zones = entry
        .zones
        .iter()
        .map(|(zone_index, _)| {
            let led_count = info.zone(*zone_index).map(|zone| zone.led_count).unwrap_or(1);
            ZoneFrame::new(*zone_index, led_count)
        })
        .collect();

    DeviceFrame::new(zones)
}

