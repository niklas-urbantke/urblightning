//! Maus Trust GXT 923 YBAR.
//!
//! Wird erkannt, aber nicht angesteuert. Fuer dieses Modell liegt kein
//! Protokoll vor: die Herstellersoftware der Maus ist eine andere als die der
//! Tastatur und war nicht auf dieselbe Weise auszuwerten.
//!
//! Geraten wird bewusst nichts. Bei Geraeten dieser Bauart fuehrt dieselbe
//! Report-Kennung, ueber die die Beleuchtung laeuft, auch in das Ladeprogramm
//! der Firmware. Ein falsch geratenes Kommando macht die Maus unbrauchbar.
//!
//! Die Maus erscheint trotzdem in der Uebersicht. Ein Geraet, das
//! stillschweigend fehlt, sieht aus wie ein Erkennungsfehler und schickt die
//! Suche in die falsche Richtung.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, EffectSettings, Error, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const DRIVER_NAME: &str = "trust-ybar";

const VENDOR_TRUST: u16 = 0x145F;
const PRODUCT_GXT_923: u16 = 0x030F;

/// Das Interface mit der herstellereigenen Sammlung.
///
/// Es ist das einzige mit einem eigenen Ausgangsendpunkt und damit der
/// wahrscheinliche Weg fuer Beleuchtungsbefehle.
const CONTROL_INTERFACE: i32 = 2;

const NOTE: &str = concat!(
    "Erkannt, aber nicht ansteuerbar. Fuer dieses Modell liegt kein Protokoll vor. ",
    "Geratene Pakete koennen die Firmware zerstoeren, deshalb schreibt urblightning ",
    "hier nichts. Wie die Unterstuetzung nachgeliefert werden kann, steht in ",
    "docs/protokolle/trust-ybar.html."
);

pub struct TrustMouseFactory;

impl DriverFactory for TrustMouseFactory {
    fn name(&self) -> &'static str {
        DRIVER_NAME
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        let filter =
            InterfaceFilter::new(VENDOR_TRUST, PRODUCT_GXT_923).with_interface(CONTROL_INTERFACE);

        HidTransport::open_all(&context.hid, &filter)
            .into_iter()
            .enumerate()
            .filter_map(|(index, opened)| match opened {
                // Der Geraetegriff wird nicht behalten: geschrieben wird nichts,
                // und ein offener Griff wuerde nur das Diagnosewerkzeug behindern
                Ok(_transport) => Some(Box::new(YbarMouse::new(index)) as Box<dyn RgbDevice>),
                Err(err) => {
                    tracing::warn!("Trust GXT 923 nicht erreichbar: {err}");
                    None
                }
            })
            .collect()
    }
}

struct YbarMouse {
    info: DeviceInfo,
}

impl YbarMouse {
    fn new(index: usize) -> Self {
        Self {
            info: DeviceInfo {
                id: DeviceId::new(DRIVER_NAME, VENDOR_TRUST, PRODUCT_GXT_923, index),
                name: "Trust GXT 923 YBAR".to_string(),
                vendor: "Trust".to_string(),
                kind: DeviceKind::Mouse,
                driver: DRIVER_NAME.to_string(),
                transport: "hidraw".to_string(),
                zones: vec![Zone::single(0, "Beleuchtung")],
                capabilities: Capabilities {
                    controllable: false,
                    hardware_effects: Vec::new(),
                    direct_mode: false,
                    per_zone_color: false,
                    hardware_brightness: false,
                    hardware_speed: false,
                    persistent: false,
                    ..Default::default()
                },
                note: Some(NOTE.to_string()),
            },
        }
    }

    fn refuse(&self) -> Error {
        Error::unsupported(&self.info.id, NOTE)
    }
}

impl RgbDevice for YbarMouse {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, _zone_index: usize, _effect: &EffectSettings) -> Result<()> {
        Err(self.refuse())
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        // Abschalten ist immer schon erfuellt, weil nie etwas geschrieben wird
        if enabled {
            Err(self.refuse())
        } else {
            Ok(())
        }
    }

    fn write_frame(&mut self, _frame: &DeviceFrame) -> Result<()> {
        Err(self.refuse())
    }

    fn persist(&mut self) -> Result<()> {
        Err(self.refuse())
    }
}
