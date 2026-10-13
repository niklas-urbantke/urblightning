//! Das Steuerprotokoll der Sharkoon SKILLER SGM50W.
//!
//! Die Maus sitzt auf einem Funkbaustein von Compx (CX52850). Sharkoon
//! liefert keine Konfigurationssoftware, wohl aber ein Werkzeug fuer
//! Firmware-Aktualisierungen. Es ist eine .NET-Anwendung und laesst sich
//! vollstaendig in lesbaren Quelltext zurueckuebersetzen. Daraus stammen
//! Rahmen, Pruefsumme und die beiden Kommandos, die in die Firmware fuehren.
//!
//! Die uebrigen Kommandos sind die der Compx-Referenzfirmware. Sie decken
//! sich in drei unabhaengig voneinander entschluesselten Werkzeugen fuer
//! andere Marken auf demselben Baustein (ARDOR, Pulsar, VGN), und der
//! HID-Deskriptor der SGM50W weist genau die dort beschriebenen Berichte aus.
//!
//! # Rahmen
//!
//! Anfrage als Feature-Report `0x08`, Antwort als Eingabebericht `0x09` auf
//! demselben Interface, beide 17 Byte einschliesslich Kennung:
//!
//! ```text
//! [0] Kennung  [1] Kommando  [2] Status  [3] Adresse hoch  [4] Adresse niedrig
//! [5] Laenge   [6..16] bis zu zehn Datenbytes  [16] Pruefsumme
//! ```
//!
//! Die Pruefsumme ist `0x55` minus die Summe aller Bytes davor. In der Anfrage
//! ist der Status null, in der Antwort bedeutet null Erfolg.
//!
//! # Sicherheit
//!
//! Derselbe Bericht fuehrt auch in das Ladeprogramm der Firmware. Dieses Modul
//! baut Pakete deshalb nur aus [`Command`], einer abgeschlossenen Liste
//! bekannter Kommandos. Was in die Firmware fuehrt, steht zusaetzlich in
//! [`forbidden`] und wird bei jedem Paketaufbau geprueft.

/// Report-Kennung der Anfrage.
pub const REPORT_ID: u8 = 0x08;

/// Report-Kennung der Antwort.
pub const RESPONSE_ID: u8 = 0x09;

/// Gesamtlaenge eines Pakets einschliesslich Kennung.
pub const PACKET_LEN: usize = 17;

/// So viele Datenbytes passen in ein Paket.
pub const MAX_DATA: usize = 10;

/// Ausgangswert der Pruefsumme, im Werkzeug des Herstellers als `85` notiert.
const CHECKSUM_BASE: u8 = 0x55;

/// Die Kommandos, die urblightning sendet.
///
/// Bewusst abgeschlossen: ein Paket laesst sich nur mit einem dieser Werte
/// bauen, eine freie Zahl nimmt [`Request`] nicht an.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Ob die Maus mit dem Empfaenger verbunden ist.
    LinkStatus = 0x03,
    /// Ladestand in Prozent und ob gerade geladen wird.
    Battery = 0x04,
    /// Bis zu zehn Byte in den Einstellungsspeicher schreiben.
    WriteFlash = 0x07,
    /// Bis zu zehn Byte aus dem Einstellungsspeicher lesen.
    ReadFlash = 0x08,
}

/// Kommandos, die niemals gesendet werden duerfen.
///
/// Beide stehen so im Aktualisierungswerkzeug von Sharkoon beziehungsweise in
/// der Compx-Referenz. Die Liste ist doppelt abgesichert: [`Command`] kennt
/// diese Werte gar nicht erst, und [`assert_command_is_safe`] prueft trotzdem.
pub mod forbidden {
    /// Startet die Maus im Ladeprogramm neu. Im Werkzeug des Herstellers
    /// `HidResetToEnterUpdateMode`, der erste Schritt jeder Aktualisierung.
    pub const ENTER_BOOTLOADER: u8 = 0x0D;
    /// Setzt den Einstellungsspeicher auf den Auslieferungszustand.
    pub const FACTORY_RESET: u8 = 0x09;

    pub const ALL: [u8; 2] = [ENTER_BOOTLOADER, FACTORY_RESET];
}

/// Bricht ab, wenn ein Kommando in die Firmware fuehren wuerde.
pub fn assert_command_is_safe(command: u8) {
    assert!(
        !forbidden::ALL.contains(&command),
        "Kommando 0x{command:02x} führt in die Firmware und darf nicht gesendet werden"
    );
}

/// Pruefsumme ueber die angegebenen Bytes.
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(CHECKSUM_BASE, |sum, byte| sum.wrapping_sub(*byte))
}

/// Eine fertige Anfrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request([u8; PACKET_LEN]);

impl Request {
    fn build(command: Command, address: u16, length: u8, data: &[u8]) -> Self {
        assert_command_is_safe(command as u8);
        assert!(data.len() <= MAX_DATA, "höchstens {MAX_DATA} Datenbytes je Paket");
        assert!(length as usize <= MAX_DATA, "höchstens {MAX_DATA} Byte je Lesevorgang");

        let mut packet = [0_u8; PACKET_LEN];
        packet[0] = REPORT_ID;
        packet[1] = command as u8;
        packet[3..5].copy_from_slice(&address.to_be_bytes());
        packet[5] = length;
        packet[6..6 + data.len()].copy_from_slice(data);
        packet[PACKET_LEN - 1] = checksum(&packet[..PACKET_LEN - 1]);
        Self(packet)
    }

    /// Kommando ohne Adresse und Daten, etwa die Abfrage des Ladestands.
    pub fn simple(command: Command) -> Self {
        Self::build(command, 0, 0, &[])
    }

    /// Liest `length` Byte ab `address` aus dem Einstellungsspeicher.
    pub fn read_flash(address: u16, length: u8) -> Self {
        Self::build(Command::ReadFlash, address, length, &[])
    }

    /// Schreibt `data` ab `address` in den Einstellungsspeicher.
    pub fn write_flash(address: u16, data: &[u8]) -> Self {
        Self::build(Command::WriteFlash, address, data.len() as u8, data)
    }

    pub fn as_bytes(&self) -> &[u8; PACKET_LEN] {
        &self.0
    }

    pub fn command(&self) -> u8 {
        self.0[1]
    }

    pub fn address(&self) -> u16 {
        u16::from_be_bytes([self.0[3], self.0[4]])
    }
}

/// Eine entschluesselte Antwort der Maus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Response {
    pub command: u8,
    /// Null bei Erfolg.
    pub status: u8,
    pub address: u16,
    pub length: u8,
    pub data: [u8; MAX_DATA],
}

impl Response {
    /// Entschluesselt einen Eingabebericht.
    ///
    /// Auf demselben Interface kommen auch die Berichte der Medientasten und
    /// der Tastaturemulation an. Alles, was nicht die Kennung der Antwort traegt
    /// oder eine falsche Pruefsumme hat, ergibt `None` und wird uebergangen.
    pub fn parse(report: &[u8]) -> Option<Self> {
        if report.len() < PACKET_LEN || report[0] != RESPONSE_ID {
            return None;
        }
        if report[PACKET_LEN - 1] != checksum(&report[..PACKET_LEN - 1]) {
            return None;
        }

        let mut data = [0_u8; MAX_DATA];
        data.copy_from_slice(&report[6..6 + MAX_DATA]);
        Some(Self {
            command: report[1],
            status: report[2],
            address: u16::from_be_bytes([report[3], report[4]]),
            length: report[5],
            data,
        })
    }

    /// Ob diese Antwort zu einer Anfrage gehoert.
    ///
    /// Bei Lesevorgaengen wird zusaetzlich die Adresse verglichen, damit eine
    /// verspaetete Antwort auf einen frueheren Versuch nicht faelschlich als
    /// Inhalt einer anderen Stelle durchgeht.
    pub fn answers(&self, request: &Request) -> bool {
        if self.command != request.command() {
            return false;
        }
        if request.command() == Command::ReadFlash as u8 {
            return self.address == request.address();
        }
        true
    }

    pub fn is_ok(&self) -> bool {
        self.status == 0
    }

    /// Die gueltigen Datenbytes.
    pub fn payload(&self) -> &[u8] {
        &self.data[..(self.length as usize).min(MAX_DATA)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_the_vendor_tool() {
        // Aus dem Aktualisierungswerkzeug: GetDeviceType im Normalbetrieb ist
        // 08 B2 und vierzehn Nullen, die Pruefsumme rechnet es als 85 minus Summe
        let mut packet = [0_u8; PACKET_LEN];
        packet[0] = 0x08;
        packet[1] = 0xB2;
        assert_eq!(checksum(&packet[..PACKET_LEN - 1]), 0x55_u8.wrapping_sub(0x08 + 0xB2));
    }

    #[test]
    fn read_request_layout() {
        let request = Request::read_flash(0x00A0, 10);
        let bytes = request.as_bytes();

        assert_eq!(&bytes[..6], &[0x08, 0x08, 0x00, 0x00, 0xA0, 0x0A]);
        assert!(bytes[6..16].iter().all(|byte| *byte == 0));
        assert_eq!(bytes[16], checksum(&bytes[..16]));
    }

    #[test]
    fn write_request_carries_its_data() {
        let request = Request::write_flash(0x0004, &[0x01, 0x54]);
        let bytes = request.as_bytes();

        assert_eq!(&bytes[..8], &[0x08, 0x07, 0x00, 0x00, 0x04, 0x02, 0x01, 0x54]);
        assert_eq!(bytes[16], checksum(&bytes[..16]));
    }

    #[test]
    fn whole_packet_sums_to_the_base() {
        let request = Request::write_flash(0x0123, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        let sum = request.as_bytes().iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
        assert_eq!(sum, 0x55);
    }

    #[test]
    fn forbidden_commands_are_not_constructible() {
        let allowed = [
            Command::LinkStatus,
            Command::Battery,
            Command::WriteFlash,
            Command::ReadFlash,
        ];
        for command in allowed {
            assert!(!forbidden::ALL.contains(&(command as u8)));
        }
    }

    #[test]
    #[should_panic(expected = "führt in die Firmware")]
    fn bootloader_command_is_refused() {
        assert_command_is_safe(forbidden::ENTER_BOOTLOADER);
    }

    #[test]
    #[should_panic(expected = "höchstens")]
    fn oversized_write_is_refused() {
        Request::write_flash(0, &[0; 11]);
    }

    fn response(command: u8, status: u8, address: u16, data: &[u8]) -> [u8; PACKET_LEN] {
        let mut report = [0_u8; PACKET_LEN];
        report[0] = RESPONSE_ID;
        report[1] = command;
        report[2] = status;
        report[3..5].copy_from_slice(&address.to_be_bytes());
        report[5] = data.len() as u8;
        report[6..6 + data.len()].copy_from_slice(data);
        report[16] = checksum(&report[..16]);
        report
    }

    #[test]
    fn parses_a_read_response() {
        let raw = response(0x08, 0, 0x000C, &[0x07, 0x07, 0x00, 0x47]);
        let parsed = Response::parse(&raw).unwrap();

        assert!(parsed.is_ok());
        assert_eq!(parsed.address, 0x000C);
        assert_eq!(parsed.payload(), &[0x07, 0x07, 0x00, 0x47]);
        assert!(parsed.answers(&Request::read_flash(0x000C, 4)));
        assert!(!parsed.answers(&Request::read_flash(0x0010, 4)));
    }

    #[test]
    fn parses_the_button_event() {
        // Am Geraet mitgeschnitten nach einem Druck auf die Beleuchtungstaste
        let raw = [
            0x09, 0x0A, 0x00, 0x00, 0x00, 0x0A, 0x80, 0x01, 0x01, 0, 0, 0, 0, 0, 0, 0, 0xB6,
        ];
        let event = Response::parse(&raw).unwrap();

        assert_eq!(event.command, crate::sharkoon::link::BUTTON_EVENT);
        assert_eq!(&event.payload()[..3], &[0x80, 0x01, 0x01]);
    }

    #[test]
    fn ignores_foreign_reports_and_broken_checksums() {
        let mut raw = response(0x04, 0, 0, &[80, 0]);
        raw[16] ^= 1;
        assert!(Response::parse(&raw).is_none());

        // Bericht der Medientasten auf demselben Interface
        let consumer = [0x05_u8, 0xE9, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(Response::parse(&consumer).is_none());
    }
}
