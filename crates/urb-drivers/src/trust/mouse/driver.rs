//! Maus Trust GXT 923 YBAR.
//!
//! Wird erkannt, aber noch nicht angesteuert.
//!
//! # Das Protokoll ist bekannt
//!
//! Es liess sich aus der Herstellersoftware gewinnen, anders als bei der
//! Tastatur allerdings aus dem Maschinencode: dieses Programm ist nativ
//! geschrieben und nicht in lesbarem JavaScript. Die vollstaendigen Angaben
//! stehen in `docs/protokolle/trust-ybar.html`.
//!
//! # Warum trotzdem nichts geschrieben wird
//!
//! Die Maus kennt keinen fluechtigen Schreibweg. Jede Aenderung schreibt den
//! kompletten 512-Byte-Profilblock in ihren Dauerspeicher. Lesen laesst sich
//! der Block nicht, er muesste also vollstaendig selbst erzeugt werden,
//! einschliesslich DPI-Stufen und Tastenbelegung. Von denen sind rund 470 Byte
//! noch nicht entschluesselt.
//!
//! Ein unvollstaendiger Block wuerde diese Einstellungen loeschen. Deshalb
//! bleibt es beim Erkennen, bis der Bauplan vollstaendig ist.
//!
//! Zwei Regeln stehen fuer den spaeteren Treiber bereits fest:
//!
//! - Keine gerechneten Effekte auf diesem Geraet. Jedes Bild waere ein
//!   Schreibvorgang in den Dauerspeicher. Bewegtes laeuft ausschliesslich ueber
//!   die Effektmaschine der Maus.
//! - Nur die sechs bekannten Kommandos zulassen und jeden anderen Wert
//!   abweisen. Erlauben statt verbieten, weil sich nicht feststellen laesst,
//!   was unbekannte Kommandos in der Firmware ausloesen.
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
    "Erkannt, aber noch nicht ansteuerbar. Das Protokoll ist bekannt, aber die Maus ",
    "schreibt jede Aenderung in ihren Dauerspeicher und laesst sich nicht auslesen. ",
    "Ein unvollstaendig erzeugter Profilblock wuerde DPI-Stufen und Tastenbelegung ",
    "loeschen. Solange der Bauplan nicht vollstaendig ist, schreibt urblightning hier ",
    "nichts. Einzelheiten in docs/protokolle/trust-ybar.html."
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
