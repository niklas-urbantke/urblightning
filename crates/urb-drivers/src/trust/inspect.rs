//! Nur-Lese-Zugriff auf die Trust-Geraete.
//!
//! Fuer beide Trust-Geraete gibt es kein oeffentlich dokumentiertes
//! Beleuchtungsprotokoll. Geraten wird hier bewusst nichts: Fuer Tastaturen auf
//! Sinowealth-Bausteinen ist belegt, dass Pakete eines aehnlichen Modells
//! Geraete unbrauchbar gemacht haben, weil Hersteller dieselben USB-Kennungen
//! fuer unterschiedliche Firmware wiederverwenden.
//!
//! Dieses Modul liest deshalb ausschliesslich. Feature-Reports zu lesen ist
//! ungefaehrlich und zeigt den aktuellen Konfigurationsblock. Zusammen mit
//! zwei Mitschnitten der Herstellersoftware, zwischen denen genau eine
//! Einstellung veraendert wurde, laesst sich daraus die Byte-Belegung ableiten.
//!
//! Der Weg dorthin steht in `docs/protokolle/trust-peripherie.html`.

use urb_core::Result;

use crate::transport::hid::HidTransport;

/// Ein ausgelesener Konfigurationsblock.
#[derive(Debug, Clone)]
pub struct ReportDump {
    pub report_id: u8,
    pub bytes: Vec<u8>,
}

impl ReportDump {
    /// Stellt den Block als Hexdump mit Adressspalte dar.
    ///
    /// Das Format ist bewusst das uebliche, damit sich zwei Ausgaben mit
    /// gewoehnlichen Werkzeugen vergleichen lassen.
    pub fn to_hex_dump(&self) -> String {
        const BYTES_PER_LINE: usize = 16;
        let mut output = String::new();

        for (line, chunk) in self.bytes.chunks(BYTES_PER_LINE).enumerate() {
            let hex: Vec<String> = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
            output.push_str(&format!("{:04x}  {}\n", line * BYTES_PER_LINE, hex.join(" ")));
        }

        output
    }

    /// Positionen, an denen sich zwei Blocks unterscheiden.
    ///
    /// Genau das ist der Arbeitsschritt, der die Byte-Belegung aufdeckt: einmal
    /// lesen, in der Herstellersoftware eine einzige Einstellung aendern,
    /// erneut lesen, vergleichen.
    pub fn differences(&self, other: &ReportDump) -> Vec<(usize, u8, u8)> {
        self.bytes
            .iter()
            .zip(other.bytes.iter())
            .enumerate()
            .filter(|(_, (left, right))| left != right)
            .map(|(offset, (left, right))| (offset, *left, *right))
            .collect()
    }
}

/// Feature-Reports, die bei diesen Geraeten den Konfigurationsblock enthalten.
///
/// Die Kennungen und Laengen stammen aus den HID-Deskriptoren der tatsaechlich
/// angeschlossenen Geraete, nicht aus einer Vermutung.
pub mod reports {
    /// Sechs Byte Kommandoblock der Tastatur.
    pub const KEYBOARD_COMMAND: (u8, usize) = (0x05, 6);
    /// Grosser Konfigurationsblock der Tastatur.
    pub const KEYBOARD_CONFIG: (u8, usize) = (0x07, 520);
    /// Kleiner Block der Maus auf ihrem herstellereigenen Interface.
    pub const MOUSE_STATUS: (u8, usize) = (0x00, 8);
}

/// Liest einen Feature-Report aus.
///
/// Schreibt nichts. Antwortet das Geraet nicht, kommt ein Fehler zurueck und
/// kein halb gefuellter Puffer.
pub fn read_report(transport: &HidTransport, report_id: u8, length: usize) -> Result<ReportDump> {
    let mut buffer = vec![0_u8; length];
    buffer[0] = report_id;

    let read = transport.get_feature_report(&mut buffer)?;
    buffer.truncate(read);

    Ok(ReportDump { report_id, bytes: buffer })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(bytes: &[u8]) -> ReportDump {
        ReportDump { report_id: 0x07, bytes: bytes.to_vec() }
    }

    #[test]
    fn hex_dump_breaks_after_sixteen_bytes() {
        let rendered = dump(&(0..20).collect::<Vec<u8>>()).to_hex_dump();
        let lines: Vec<&str> = rendered.lines().collect();

        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("0000  00 01 02"));
        assert!(lines[1].starts_with("0010  10 11 12 13"));
    }

    #[test]
    fn differences_report_offset_and_both_values() {
        let before = dump(&[1, 2, 3, 4]);
        let after = dump(&[1, 9, 3, 8]);

        assert_eq!(before.differences(&after), vec![(1, 2, 9), (3, 4, 8)]);
    }

    #[test]
    fn identical_dumps_have_no_differences() {
        assert!(dump(&[1, 2, 3]).differences(&dump(&[1, 2, 3])).is_empty());
    }
}
