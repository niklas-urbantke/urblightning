//! Der Katalog: welche Geraete urblightning kennt, unabhaengig davon, ob
//! gerade eines davon angesteckt ist.
//!
//! Bis hierher entschied allein die Erkennung, welche Geraete die Anwendung
//! bedient. Das setzte voraus, dass jeder erkannte Treffer auch gewollt ist.
//! Mit dem Katalog kehrt sich das um: der Nutzer kreuzt an, was er besitzt,
//! die Erkennung schlaegt nur noch vor. Damit laeuft urblightning auch auf
//! einem Rechner, dessen Hardware niemand vorher kannte, und wer zwei Geraete
//! derselben Marke hat, bekommt nicht ungefragt beide angefasst.
//!
//! Ein Katalogeintrag beschreibt ein Modell, kein angestecktes Geraet. Was
//! daraus wird, wenn es wirklich steckt, steht in [`crate::DeviceInfo`].

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::device::DeviceKind;

/// Stabile Kennung eines Modells, z. B. `razer:1532:006c`.
///
/// Sie landet in den Einstellungen und muss deshalb ueber Versionen hinweg
/// gleich bleiben. Aufgebaut ist sie wie [`crate::DeviceId`], nur ohne den
/// Index: das Modell gibt es einmal, die Geraete dazu koennen mehrfach stecken.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModelKey(String);

impl ModelKey {
    pub fn usb(driver: &str, vendor_id: u16, product_id: u16) -> Self {
        Self(format!("{driver}:{vendor_id:04x}:{product_id:04x}"))
    }

    /// Fuer Geraete ohne eigene USB-Kennung, etwa die Speicherriegel am SMBus.
    pub fn from_raw(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ModelKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// USB-Kennung eines Modells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbId {
    pub vendor_id: u16,
    pub product_id: u16,
}

impl UsbId {
    pub fn new(vendor_id: u16, product_id: u16) -> Self {
        Self { vendor_id, product_id }
    }
}

/// Ein Modell, das urblightning ansteuern kann.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceModel {
    pub key: ModelKey,
    /// Anzeigename, so wie er auf dem Karton steht.
    pub name: String,
    pub vendor: String,
    pub kind: DeviceKind,
    /// Treiber, der dieses Modell bedient.
    pub driver: String,
    /// USB-Kennungen, unter denen dieses Modell auftreten kann.
    ///
    /// Meist genau eine. Die Sharkoon-Maus meldet sich ueber Kabel und ueber
    /// ihren Funkempfaenger mit verschiedenen Kennungen und ist trotzdem ein
    /// Geraet. Leer bei Geraeten ohne USB, etwa den Riegeln am SMBus.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usb_ids: Vec<UsbId>,
    /// Hinweis fuer die Auswahl, etwa eine Besonderheit des Modells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl DeviceModel {
    pub fn usb(
        driver: &str,
        vendor_id: u16,
        product_id: u16,
        name: impl Into<String>,
        vendor: impl Into<String>,
        kind: DeviceKind,
    ) -> Self {
        Self {
            key: ModelKey::usb(driver, vendor_id, product_id),
            name: name.into(),
            vendor: vendor.into(),
            kind,
            driver: driver.to_string(),
            usb_ids: vec![UsbId::new(vendor_id, product_id)],
            note: None,
        }
    }

    /// Ein Modell ohne USB-Kennung, etwa am SMBus.
    pub fn raw(
        driver: &str,
        key: impl Into<String>,
        name: impl Into<String>,
        vendor: impl Into<String>,
        kind: DeviceKind,
    ) -> Self {
        Self {
            key: ModelKey::from_raw(key),
            name: name.into(),
            vendor: vendor.into(),
            kind,
            driver: driver.to_string(),
            usb_ids: Vec::new(),
            note: None,
        }
    }

    /// Nimmt eine weitere USB-Kennung auf, unter der dasselbe Geraet auftritt.
    pub fn with_usb(mut self, vendor_id: u16, product_id: u16) -> Self {
        self.usb_ids.push(UsbId::new(vendor_id, product_id));
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// Welche Modelle angesteuert werden duerfen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModelSelection {
    /// Der Nutzer hat noch nichts ausgewaehlt. Dann gilt wie frueher alles,
    /// was gefunden wird, und die Oberflaeche bittet einmal um die Auswahl.
    #[default]
    Everything,
    /// Nur diese Modelle. Eine leere Auswahl heisst ausdruecklich: keines.
    Only(BTreeSet<ModelKey>),
}

impl ModelSelection {
    pub fn only<I>(keys: I) -> Self
    where
        I: IntoIterator<Item = ModelKey>,
    {
        Self::Only(keys.into_iter().collect())
    }

    /// Ob dieses Modell angesteuert werden soll.
    pub fn allows(&self, key: &ModelKey) -> bool {
        match self {
            ModelSelection::Everything => true,
            ModelSelection::Only(keys) => keys.contains(key),
        }
    }

    /// Ob der Nutzer schon einmal ausgewaehlt hat.
    pub fn is_chosen(&self) -> bool {
        matches!(self, ModelSelection::Only(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reads_like_a_device_id_without_its_index() {
        assert_eq!(ModelKey::usb("razer", 0x1532, 0x006C).as_str(), "razer:1532:006c");
    }

    #[test]
    fn without_a_choice_everything_is_allowed() {
        let selection = ModelSelection::Everything;
        assert!(selection.allows(&ModelKey::from_raw("egal")));
        assert!(!selection.is_chosen());
    }

    #[test]
    fn a_choice_keeps_out_what_was_not_ticked() {
        let wanted = ModelKey::usb("razer", 0x1532, 0x006C);
        let other = ModelKey::usb("trust", 0x145F, 0x030F);
        let selection = ModelSelection::only([wanted.clone()]);

        assert!(selection.allows(&wanted));
        assert!(!selection.allows(&other));
        assert!(selection.is_chosen());
    }

    #[test]
    fn an_empty_choice_means_no_device_at_all() {
        let selection = ModelSelection::only([]);
        assert!(!selection.allows(&ModelKey::from_raw("egal")));
        assert!(selection.is_chosen());
    }
}
