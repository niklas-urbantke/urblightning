//! Duenne Huelle um hidapi.
//!
//! Nimmt den Treibern drei wiederkehrende Aufgaben ab: das richtige HID-
//! Interface eines Geraets finden, Report-Kennungen richtig herum in den Puffer
//! legen und Fehler in verstaendliche Meldungen uebersetzen. Insbesondere die
//! fehlende Schreibberechtigung auf `/dev/hidraw*` ist der mit Abstand
//! haeufigste Stolperstein und bekommt deshalb einen eigenen Fehlerfall.

use hidapi::{HidApi, HidDevice};
use urb_core::{Error, Result};

/// Suchmuster fuer ein bestimmtes HID-Interface eines USB-Geraets.
///
/// Geraete mit Beleuchtung melden fast immer mehrere Interfaces: eines fuer die
/// eigentliche Eingabe und ein herstellereigenes fuer die Steuerung. Nur das
/// zweite nimmt Beleuchtungskommandos an, deshalb reicht die USB-Kennung allein
/// zum Auswaehlen nicht aus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterfaceFilter {
    pub vendor_id: u16,
    pub product_id: u16,
    /// HID Usage Page des gesuchten Interface, falls bekannt.
    pub usage_page: Option<u16>,
    /// HID Usage innerhalb der Page, falls bekannt.
    pub usage: Option<u16>,
    /// USB-Interfacenummer, falls bekannt. Greift, wenn die Usage Page auf
    /// dieser Plattform nicht ausgelesen werden kann.
    pub interface_number: Option<i32>,
}

impl InterfaceFilter {
    pub fn new(vendor_id: u16, product_id: u16) -> Self {
        Self {
            vendor_id,
            product_id,
            usage_page: None,
            usage: None,
            interface_number: None,
        }
    }

    pub fn with_usage(mut self, usage_page: u16, usage: u16) -> Self {
        self.usage_page = Some(usage_page);
        self.usage = Some(usage);
        self
    }

    pub fn with_interface(mut self, interface_number: i32) -> Self {
        self.interface_number = Some(interface_number);
        self
    }

    fn matches(&self, candidate: &hidapi::DeviceInfo) -> bool {
        if candidate.vendor_id() != self.vendor_id || candidate.product_id() != self.product_id {
            return false;
        }
        if let Some(usage_page) = self.usage_page {
            if candidate.usage_page() != usage_page {
                return false;
            }
        }
        if let Some(usage) = self.usage {
            if candidate.usage() != usage {
                return false;
            }
        }
        if let Some(interface_number) = self.interface_number {
            if candidate.interface_number() != interface_number {
                return false;
            }
        }
        true
    }
}

/// Ein geoeffnetes HID-Interface.
pub struct HidTransport {
    device: HidDevice,
    /// Geraetepfad, nur fuer Fehlermeldungen und Protokoll.
    path: String,
}

impl HidTransport {
    /// Oeffnet alle Geraeteknoten, die auf das Muster passen.
    ///
    /// Ein Interface kann mehrere HID-Sammlungen tragen, und hidapi meldet jede
    /// davon als eigenen Eintrag, obwohl alle auf denselben Geraeteknoten
    /// zeigen. Die Tastatur bringt es so auf sechs Eintraege fuer ein Interface.
    /// Ohne Aussortieren wuerde derselbe Knoten mehrfach geoeffnet und das
    /// Geraet mehrfach in der Liste erscheinen.
    ///
    /// Mehrere Treffer bleiben moeglich, wenn dasselbe Modell mehrfach steckt.
    /// Die Reihenfolge entspricht der Aufzaehlung durch hidapi und ist damit
    /// ueber Neustarts hinweg stabil genug fuer die Geraetekennung.
    pub fn open_all(api: &HidApi, filter: &InterfaceFilter) -> Vec<Result<Self>> {
        let mut seen_paths = std::collections::HashSet::new();

        api.device_list()
            .filter(|candidate| filter.matches(candidate))
            .filter_map(|candidate| {
                let path = candidate.path().to_string_lossy().into_owned();
                if !seen_paths.insert(path.clone()) {
                    return None;
                }

                Some(
                    candidate
                        .open_device(api)
                        .map(|device| Self { device, path: path.clone() })
                        .map_err(|err| translate_open_error(err, &path)),
                )
            })
            .collect()
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Schreibt einen Feature-Report. `buffer[0]` muss die Report-Kennung sein.
    pub fn send_feature_report(&self, buffer: &[u8]) -> Result<()> {
        self.device
            .send_feature_report(buffer)
            .map_err(|err| Error::transport(format!("{}: Feature-Report abgelehnt: {err}", self.path)))
    }

    /// Liest einen Feature-Report. `buffer[0]` muss vor dem Aufruf die
    /// Report-Kennung enthalten, danach steht dort das erste Datenbyte.
    ///
    /// Gibt die Anzahl tatsaechlich gelesener Bytes zurueck. Manche Treiber
    /// erkennen ihre Protokollvariante genau an dieser Laenge.
    pub fn get_feature_report(&self, buffer: &mut [u8]) -> Result<usize> {
        self.device
            .get_feature_report(buffer)
            .map_err(|err| Error::transport(format!("{}: Feature-Report nicht lesbar: {err}", self.path)))
    }

    /// Schreibt auf den Interrupt-Endpunkt.
    pub fn write(&self, buffer: &[u8]) -> Result<usize> {
        self.device
            .write(buffer)
            .map_err(|err| Error::transport(format!("{}: Schreiben fehlgeschlagen: {err}", self.path)))
    }

    /// Liest vom Interrupt-Endpunkt mit Zeitgrenze in Millisekunden.
    pub fn read_timeout(&self, buffer: &mut [u8], timeout_ms: i32) -> Result<usize> {
        self.device
            .read_timeout(buffer, timeout_ms)
            .map_err(|err| Error::transport(format!("{}: Lesen fehlgeschlagen: {err}", self.path)))
    }

    /// Herstellerzeichenkette, falls das Geraet eine liefert.
    pub fn manufacturer(&self) -> Option<String> {
        self.device.get_manufacturer_string().ok().flatten()
    }

    /// Produktzeichenkette, falls das Geraet eine liefert.
    pub fn product(&self) -> Option<String> {
        self.device.get_product_string().ok().flatten()
    }
}

/// Uebersetzt hidapi-Fehler beim Oeffnen in etwas, mit dem der Nutzer etwas
/// anfangen kann.
///
/// hidapi meldet fehlende Rechte nur als allgemeinen Textfehler. Da genau
/// dieser Fall bei frisch eingerichteten Systemen fast immer die Ursache ist,
/// wird er hier herausgefischt und auf den Hinweis zu den udev-Regeln gelenkt.
fn translate_open_error(error: hidapi::HidError, path: &str) -> Error {
    let message = error.to_string();
    let looks_like_permissions = message.contains("Permission denied")
        || message.contains("permission")
        || message.contains("EACCES");

    if looks_like_permissions {
        Error::PermissionDenied { path: path.to_string() }
    } else {
        Error::transport(format!("{path} liess sich nicht oeffnen: {message}"))
    }
}
