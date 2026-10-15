//! Das Protokoll von VIA auf QMK-Tastaturen, beschraenkt auf die Beleuchtung.
//!
//! QMK ist eine offene Firmware fuer Tastaturen, VIA ihre Schnittstelle zum
//! Einstellen im laufenden Betrieb. Beides ist quelloffen, die Angaben hier
//! stammen aus `quantum/via.h` des QMK-Repositorys.
//!
//! # Rahmen
//!
//! Der Rohkanal von QMK hat Usage Page `0xFF60`, Usage `0x61` und 32 Byte je
//! Bericht in beide Richtungen, ohne Report-Kennung. Die Tastatur antwortet
//! auf jede Anfrage mit einem Bericht, der mit demselben Kommando beginnt. Ein
//! Kommando, das die Firmware nicht kennt, beantwortet sie mit `0xFF` an der
//! ersten Stelle.
//!
//! Fuer die Beleuchtung gibt es vier Werte im Kanal der RGB-Matrix:
//! Helligkeit, Effekt, Tempo und Farbe als Farbton und Saettigung.
//! `0x07` setzt einen Wert nur im Arbeitsspeicher, `0x09` legt die Werte des
//! Kanals dauerhaft ab.
//!
//! # Sicherheit
//!
//! Derselbe Kanal fuehrt auch in das Ladeprogramm, setzt den Speicher zurueck
//! und veraendert die Tastenbelegung. Pakete lassen sich deshalb nur aus
//! [`Command`] bauen, und nur fuer den Kanal der RGB-Matrix. Was gefaehrlich
//! ist, steht zusaetzlich in [`forbidden`].

/// Laenge eines Berichts ohne Report-Kennung.
pub const PACKET_LEN: usize = 32;

/// Antwort der Firmware auf ein unbekanntes Kommando.
pub const UNHANDLED: u8 = 0xFF;

/// Die Kommandos, die urblightning sendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Version des VIA-Protokolls, zwei Byte, hoeherwertig zuerst.
    GetProtocolVersion = 0x01,
    /// Einen Wert setzen, nur im Arbeitsspeicher.
    SetValue = 0x07,
    /// Einen Wert lesen.
    GetValue = 0x08,
    /// Die Werte eines Kanals dauerhaft ablegen.
    SaveChannel = 0x09,
}

/// Kommandos, die niemals gesendet werden duerfen.
pub mod forbidden {
    /// Setzt die Tastenbelegung auf den Auslieferungszustand.
    pub const DYNAMIC_KEYMAP_RESET: u8 = 0x06;
    /// Loescht den gesamten Einstellungsspeicher.
    pub const EEPROM_RESET: u8 = 0x0A;
    /// Startet das Ladeprogramm der Firmware.
    pub const BOOTLOADER_JUMP: u8 = 0x0B;

    pub const ALL: [u8; 3] = [DYNAMIC_KEYMAP_RESET, EEPROM_RESET, BOOTLOADER_JUMP];
}

/// Bricht ab, wenn ein Kommando Firmware, Speicher oder Belegung angreift.
pub fn assert_command_is_safe(command: u8) {
    assert!(
        !forbidden::ALL.contains(&command),
        "VIA-Kommando 0x{command:02x} ist gesperrt und darf nicht gesendet werden"
    );
}

/// Kanal der RGB-Matrix. Andere Kanaele fasst urblightning nicht an.
pub const RGB_MATRIX_CHANNEL: u8 = 3;

/// Die Werte im Kanal der RGB-Matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Value {
    /// Ein Byte, 0 bis 255. Die Firmware skaliert auf ihre Hoechsthelligkeit.
    Brightness = 1,
    /// Ein Byte, Nummer des Effekts. Null schaltet die Beleuchtung ab.
    Effect = 2,
    /// Ein Byte, 0 bis 255.
    Speed = 3,
    /// Zwei Byte, Farbton und Saettigung, je 0 bis 255.
    Color = 4,
}

/// Eine fertige Anfrage, 32 Byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request([u8; PACKET_LEN]);

impl Request {
    fn build(command: Command, arguments: &[u8]) -> Self {
        assert_command_is_safe(command as u8);
        assert!(arguments.len() < PACKET_LEN, "zu viele Argumente");

        let mut packet = [0_u8; PACKET_LEN];
        packet[0] = command as u8;
        packet[1..=arguments.len()].copy_from_slice(arguments);
        Self(packet)
    }

    pub fn protocol_version() -> Self {
        Self::build(Command::GetProtocolVersion, &[])
    }

    pub fn get(value: Value) -> Self {
        Self::build(Command::GetValue, &[RGB_MATRIX_CHANNEL, value as u8])
    }

    pub fn set(value: Value, data: &[u8]) -> Self {
        let mut arguments = vec![RGB_MATRIX_CHANNEL, value as u8];
        arguments.extend_from_slice(data);
        Self::build(Command::SetValue, &arguments)
    }

    pub fn save() -> Self {
        Self::build(Command::SaveChannel, &[RGB_MATRIX_CHANNEL])
    }

    pub fn as_bytes(&self) -> &[u8; PACKET_LEN] {
        &self.0
    }

    pub fn command(&self) -> u8 {
        self.0[0]
    }

    /// Ob ein empfangener Bericht die Antwort auf diese Anfrage ist.
    ///
    /// Bei Werten muessen auch Kanal und Wertnummer stimmen, damit eine
    /// verspaetete Antwort auf eine fruehere Anfrage nicht verwechselt wird.
    pub fn is_answered_by(&self, report: &[u8]) -> bool {
        if report.len() < 3 || report[0] != self.0[0] {
            return false;
        }
        match self.0[0] {
            command if command == Command::GetValue as u8 || command == Command::SetValue as u8 => {
                report[1] == self.0[1] && report[2] == self.0[2]
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_request_layout() {
        let request = Request::get(Value::Effect);
        assert_eq!(&request.as_bytes()[..4], &[0x08, 0x03, 0x02, 0x00]);
        assert!(request.as_bytes()[3..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn set_request_carries_its_data() {
        let request = Request::set(Value::Color, &[170, 255]);
        assert_eq!(&request.as_bytes()[..5], &[0x07, 0x03, 0x04, 170, 255]);
    }

    #[test]
    fn save_targets_the_rgb_matrix_channel() {
        assert_eq!(&Request::save().as_bytes()[..2], &[0x09, 0x03]);
    }

    #[test]
    fn answers_are_matched_by_command_channel_and_value() {
        let request = Request::get(Value::Speed);
        let mut answer = [0_u8; PACKET_LEN];
        answer[..4].copy_from_slice(&[0x08, 0x03, 0x03, 128]);
        assert!(request.is_answered_by(&answer));

        answer[2] = 0x01;
        assert!(!request.is_answered_by(&answer));

        let unhandled = [UNHANDLED; PACKET_LEN];
        assert!(!request.is_answered_by(&unhandled));
    }

    #[test]
    fn forbidden_commands_are_not_constructible() {
        for command in [Command::GetProtocolVersion, Command::SetValue, Command::GetValue, Command::SaveChannel] {
            assert!(!forbidden::ALL.contains(&(command as u8)));
        }
    }

    #[test]
    #[should_panic(expected = "gesperrt")]
    fn bootloader_jump_is_refused() {
        assert_command_is_safe(forbidden::BOOTLOADER_JUMP);
    }
}
