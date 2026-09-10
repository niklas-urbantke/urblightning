//! Erkennung der Trust-Peripherie.
//!
//! Die Geraete werden erkannt und angezeigt, aber nicht angesteuert. Der Grund
//! steht ausfuehrlich im Kopf von [`super::inspect`]: ein Protokoll gibt es
//! oeffentlich nicht, und geratene Pakete koennen die Firmware zerstoeren.
//!
//! Die Geraete tauchen trotzdem in der Uebersicht auf. Ein Geraet, das
//! stillschweigend fehlt, sieht aus wie ein Fehler und laedt dazu ein, an den
//! falschen Stellen zu suchen. Ein Geraet mit sichtbarem Hinweis erklaert sich
//! selbst und nennt den Weg, wie die Unterstuetzung nachgeliefert werden kann.

use urb_core::{
    Capabilities, DeviceFrame, DeviceId, DeviceInfo, DeviceKind, EffectSettings, Error, Result, Zone,
};

use crate::driver::{DriverFactory, ProbeContext, RgbDevice};
use crate::transport::hid::{HidTransport, InterfaceFilter};

pub const KEYBOARD_DRIVER_NAME: &str = "trust-keyboard";
pub const MOUSE_DRIVER_NAME: &str = "trust-mouse";

const VENDOR_TRUST: u16 = 0x145F;
const PRODUCT_GXT_871: u16 = 0x0348;
const PRODUCT_GXT_923: u16 = 0x030F;

/// Das Interface, auf dem die Beleuchtung der Tastatur liegt.
///
/// Nicht ueber die HID Usage Page auswaehlbar: hidapi meldet unter Linux die
/// Usage Page der ersten Sammlung eines Interface, und das ist hier die
/// gewoehnliche Tastatursammlung. Die herstellereigenen Sammlungen stehen
/// dahinter und sind darueber nicht auffindbar.
const KEYBOARD_INTERFACE: i32 = 1;

/// Das Interface, auf dem die Beleuchtung der Maus liegt.
const MOUSE_INTERFACE: i32 = 2;

const UNSUPPORTED_NOTE: &str = concat!(
    "Beleuchtung erkannt, aber nicht ansteuerbar. Fuer dieses Modell ist kein ",
    "Protokoll veroeffentlicht. Geratene Pakete koennen die Firmware zerstoeren, ",
    "deshalb schreibt urblightning hier nichts. Der Weg zur Unterstuetzung steht ",
    "in docs/protokolle/trust-peripherie.html."
);

pub struct TrustKeyboardFactory;

impl DriverFactory for TrustKeyboardFactory {
    fn name(&self) -> &'static str {
        KEYBOARD_DRIVER_NAME
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        probe_devices(
            context,
            PRODUCT_GXT_871,
            KEYBOARD_INTERFACE,
            KEYBOARD_DRIVER_NAME,
            "Trust GXT 871 ZORA",
            DeviceKind::Keyboard,
            // Die tatsaechliche Anzahl der Tasten im Beleuchtungsraster ist
            // unbekannt, solange das Protokoll nicht entschluesselt ist
            Zone::single(0, "Tastenfeld"),
        )
    }
}

pub struct TrustMouseFactory;

impl DriverFactory for TrustMouseFactory {
    fn name(&self) -> &'static str {
        MOUSE_DRIVER_NAME
    }

    fn probe(&self, context: &ProbeContext) -> Vec<Box<dyn RgbDevice>> {
        probe_devices(
            context,
            PRODUCT_GXT_923,
            MOUSE_INTERFACE,
            MOUSE_DRIVER_NAME,
            "Trust GXT 923 YBAR",
            DeviceKind::Mouse,
            Zone::single(0, "Beleuchtung"),
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn probe_devices(
    context: &ProbeContext,
    product_id: u16,
    interface_number: i32,
    driver: &'static str,
    model: &str,
    kind: DeviceKind,
    zone: Zone,
) -> Vec<Box<dyn RgbDevice>> {
    let filter = InterfaceFilter::new(VENDOR_TRUST, product_id).with_interface(interface_number);

    HidTransport::open_all(&context.hid, &filter)
        .into_iter()
        .enumerate()
        .filter_map(|(index, opened)| match opened {
            // Der Geraetegriff wird nicht behalten: geschrieben wird ohnehin
            // nichts, und ein offener Griff wuerde nur das Diagnosewerkzeug
            // behindern, das denselben Knoten oeffnen will.
            Ok(_transport) => {
                let device = UncontrollableDevice {
                    info: DeviceInfo {
                        id: DeviceId::new(driver, VENDOR_TRUST, product_id, index),
                        name: model.to_string(),
                        vendor: "Trust".to_string(),
                        kind,
                        driver: driver.to_string(),
                        transport: "hidraw".to_string(),
                        zones: vec![zone.clone()],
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
                        note: Some(UNSUPPORTED_NOTE.to_string()),
                    },
                };
                Some(Box::new(device) as Box<dyn RgbDevice>)
            }
            Err(err) => {
                tracing::warn!("{model} nicht erreichbar: {err}");
                None
            }
        })
        .collect()
}

/// Ein erkanntes Geraet, das bewusst keine Befehle bekommt.
struct UncontrollableDevice {
    info: DeviceInfo,
}

impl UncontrollableDevice {
    fn refuse(&self) -> Error {
        Error::unsupported(&self.info.id, UNSUPPORTED_NOTE)
    }
}

impl RgbDevice for UncontrollableDevice {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn apply_effect(&mut self, _zone_index: usize, _effect: &EffectSettings) -> Result<()> {
        Err(self.refuse())
    }

    fn set_direct_mode(&mut self, enabled: bool) -> Result<()> {
        // Abschalten ist immer erfuellt, weil ohnehin nichts geschrieben wird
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
