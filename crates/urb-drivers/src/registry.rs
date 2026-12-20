//! Sammelt alle Treiber ein und haelt die geoeffneten Geraete.
//!
//! Ein neuer Treiber wird ausschliesslich in [`factories`] eingetragen. Alles
//! andere, von der Erkennung bis zur Oberflaeche, arbeitet danach ohne
//! Aenderung mit ihm weiter.

use urb_core::{DeviceId, DeviceInfo, DeviceModel, EffectSettings, Error, ModelSelection, Result};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::msi::MysticLightFactory;
use crate::qmk::ViaKeyboardFactory;
use crate::razer::RazerMouseFactory;
use crate::sharkoon::SharkoonMouseFactory;
use crate::trust::{TrustKeyboardFactory, TrustMouseFactory};

/// Alle mitgelieferten Treiber.
///
/// Die Reihenfolge bestimmt die Anzeige in der Oberflaeche: erst das Mainboard,
/// dann die Peripherie.
pub fn factories() -> Vec<Box<dyn DriverFactory>> {
    vec![
        Box::new(MysticLightFactory),
        Box::new(TrustKeyboardFactory),
        Box::new(TrustMouseFactory),
        Box::new(SharkoonMouseFactory),
        Box::new(RazerMouseFactory),
        Box::new(ViaKeyboardFactory),
    ]
}

/// Der vollstaendige Katalog: alle Modelle, die urblightning kennt.
///
/// Daraus baut die Oberflaeche die Auswahl. Ob ein Modell gerade steckt,
/// spielt hier keine Rolle.
pub fn catalog() -> Vec<DeviceModel> {
    factories().iter().flat_map(|factory| factory.models()).collect()
}

/// Die geoeffneten Geraete des laufenden Systems.
pub struct DeviceRegistry {
    devices: Vec<Box<dyn RgbDevice>>,
}

impl DeviceRegistry {
    /// Sucht nach allem, was die Treiber kennen.
    pub fn probe() -> Result<Self> {
        Self::probe_selected(ModelSelection::Everything)
    }

    /// Sucht nur nach den Modellen, die der Nutzer angekreuzt hat.
    ///
    /// Geraete, die nicht in der Auswahl stehen, werden nicht einmal
    /// geoeffnet. Das ist nicht nur Anzeigesache: ein geoeffnetes Geraet
    /// bekommt beim Beenden einen Abschlusszustand geschrieben, und das soll
    /// nur Geraeten widerfahren, die der Nutzer urblightning anvertraut hat.
    pub fn probe_selected(selection: ModelSelection) -> Result<Self> {
        let context = ProbeContext::with_selection(selection)?;
        let mut devices = Vec::new();

        for factory in factories() {
            let found = factory.probe(&context);
            tracing::info!("Treiber {} hat {} Geräte gefunden", factory.name(), found.len());
            devices.extend(found);
        }

        Ok(Self { devices })
    }

    /// Registrierung ohne Hardwaresuche. Fuer Tests und fuer Geraete, die von
    /// aussen dazukommen, etwa ueber die OpenRGB-Bruecke.
    pub fn from_devices(devices: Vec<Box<dyn RgbDevice>>) -> Self {
        Self { devices }
    }

    /// Nimmt weitere Geraete auf.
    pub fn extend(&mut self, devices: Vec<Box<dyn RgbDevice>>) {
        self.devices.extend(devices);
    }

    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Beschreibung aller Geraete, wie die Oberflaeche sie braucht.
    pub fn infos(&self) -> Vec<DeviceInfo> {
        self.devices.iter().map(|device| device.info().clone()).collect()
    }

    /// Was die Geraete beim Oeffnen selbst ueber ihren Zustand verraten haben,
    /// je Geraet und Zone.
    pub fn current_effects(&self) -> Vec<(DeviceId, usize, EffectSettings)> {
        self.devices
            .iter()
            .flat_map(|device| {
                let info = device.info();
                info.zones.iter().filter_map(move |zone| {
                    device
                        .current_effect(zone.index)
                        .map(|effect| (info.id.clone(), zone.index, effect))
                })
            })
            .collect()
    }

    pub fn get(&self, id: &DeviceId) -> Result<&dyn RgbDevice> {
        self.devices
            .iter()
            .find(|device| &device.info().id == id)
            .map(|device| device.as_ref())
            .ok_or_else(|| Error::DeviceNotFound(id.clone()))
    }

    pub fn get_mut(&mut self, id: &DeviceId) -> Result<&mut Box<dyn RgbDevice>> {
        self.devices
            .iter_mut()
            .find(|device| &device.info().id == id)
            .ok_or_else(|| Error::DeviceNotFound(id.clone()))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn RgbDevice>> {
        self.devices.iter_mut()
    }

    /// Gibt alle Geraete frei. Fehler einzelner Geraete werden protokolliert,
    /// damit ein haengendes Geraet das Beenden nicht aufhaelt.
    pub fn release_all(&mut self) {
        for device in &mut self.devices {
            if let Err(err) = device.release() {
                tracing::warn!("{} ließ sich nicht freigeben: {err}", device.info().id);
            }
        }
    }
}
