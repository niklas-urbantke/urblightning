//! Die Berichte, die Razer-Geraete annehmen.
//!
//! Alles hier fasst nur Bytes an und ist ohne Hardware pruefbar. Ein Bericht
//! ist immer neunzig Byte lang und geht als Feature-Report mit der Kennung
//! `0x00` hinaus, der Puffer ist deshalb einundneunzig Byte lang.
//!
//! ```text
//! [0]      Report-Kennung, immer 0x00
//! [1]      Status: 0x00 in der Anfrage, in der Antwort 0x02 bei Erfolg
//! [2]      Transaktionskennung, je Modell verschieden, Mamba Elite 0x1F
//! [3..5]   verbleibende Pakete, immer 0
//! [5]      Protokollart, immer 0
//! [6]      Laenge der Nutzdaten, hoechstens 80
//! [7]      Kommandoklasse
//! [8]      Kommando, mit gesetztem obersten Bit eine Leseanfrage
//! [9..89]  Argumente
//! [89]     Pruefsumme, XOR ueber [3..89]
//! [90]     reserviert, immer 0
//! ```
//!
//! Gebaut werden koennen ausschliesslich die Berichte, die [`Command`]
//! auffuehrt. Alles andere laesst sich mit diesem Modul gar nicht erst
//! zusammensetzen. Das ist dieselbe Absicherung wie beim Sharkoon-Treiber und
//! bei einem Hersteller ohne oeffentliche Spezifikation die einzige.
//!
//! **Niemals zu senden**, deshalb hier nicht baubar:
//!
//! - Klasse `0x00`, Kommando `0x04` mit Argument `0x02` schaltet in einen
//!   Werkspruefmodus, in dem Tasten andere Zeichen senden. OpenRazer sperrt
//!   ihn ausdruecklich.
//! - Alles, was Tastenbelegung, DPI-Stufen oder Profile schreibt. Der Treiber
//!   fasst die Beleuchtung an und sonst nichts, damit die Einstellungen aus
//!   Synapse unangetastet bleiben.

use urb_core::Rgb;

/// Laenge des Berichts ohne die Report-Kennung.
pub const REPORT_LEN: usize = 90;

/// Laenge des Puffers, den hidapi bekommt: Bericht plus Kennung.
pub const BUFFER_LEN: usize = REPORT_LEN + 1;

/// Report-Kennung. Razer nummeriert seine Feature-Reports nicht.
pub const REPORT_ID: u8 = 0x00;

/// Groesster Platz fuer Argumente.
pub const MAX_ARGUMENTS: usize = 80;

/// Lage der Felder im Puffer, einschliesslich Report-Kennung.
mod offset {
    pub const STATUS: usize = 1;
    pub const TRANSACTION: usize = 2;
    pub const DATA_SIZE: usize = 6;
    pub const COMMAND_CLASS: usize = 7;
    pub const COMMAND_ID: usize = 8;
    pub const ARGUMENTS: usize = 9;
    pub const CRC: usize = 89;
}

/// Status, den das Geraet in seiner Antwort meldet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    Busy,
    Successful,
    Failure,
    Timeout,
    NotSupported,
    Unknown(u8),
}

impl Status {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0x00 => Status::New,
            0x01 => Status::Busy,
            0x02 => Status::Successful,
            0x03 => Status::Failure,
            0x04 => Status::Timeout,
            0x05 => Status::NotSupported,
            other => Status::Unknown(other),
        }
    }

    /// Ob das Geraet noch arbeitet und erneut gefragt werden sollte.
    pub fn is_pending(self) -> bool {
        matches!(self, Status::New | Status::Busy)
    }

    pub fn is_ok(self) -> bool {
        self == Status::Successful
    }

    pub fn label(self) -> &'static str {
        match self {
            Status::New => "nicht bearbeitet",
            Status::Busy => "beschäftigt",
            Status::Successful => "angenommen",
            Status::Failure => "abgelehnt",
            Status::Timeout => "keine Antwort",
            Status::NotSupported => "unbekanntes Kommando",
            Status::Unknown(_) => "unbekannter Status",
        }
    }
}

/// Die abgeschlossene Liste der Kommandos, die dieser Treiber kennt.
///
/// Klasse und Kommando stehen zusammen, damit kein Aufrufer sie frei waehlen
/// kann. Jeder Eintrag ist in OpenRazer und in OpenRGB belegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Firmware-Version lesen. Die einzige Leseanfrage, die jedes Modell kann,
    /// und damit die Probe darauf, dass der Kanal ueberhaupt antwortet.
    GetFirmwareVersion,
    /// Einen Effekt der Firmware setzen.
    SetEffect,
    /// Eine Zeile fertiger Farbwerte schreiben.
    SetFrame,
    /// Helligkeit setzen.
    SetBrightness,
    /// Helligkeit lesen.
    GetBrightness,
}

impl Command {
    fn class(self) -> u8 {
        match self {
            Command::GetFirmwareVersion => 0x00,
            Command::SetEffect | Command::SetFrame | Command::SetBrightness | Command::GetBrightness => 0x0F,
        }
    }

    fn id(self) -> u8 {
        match self {
            Command::GetFirmwareVersion => 0x81,
            Command::SetEffect => 0x02,
            Command::SetFrame => 0x03,
            Command::SetBrightness => 0x04,
            Command::GetBrightness => 0x84,
        }
    }
}

/// Die Effekte, die die Firmware der erweiterten Matrix kennt.
///
/// Die Nummern stehen gleichlautend in OpenRazer (`razer_matrix_effect_id` und
/// die Aufrufe der erweiterten Matrix) und in OpenRGB (`RAZER_EFFECT_ID_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareEffect {
    Off = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    SpectrumCycle = 0x03,
    Wave = 0x04,
    Starlight = 0x07,
    CustomFrame = 0x08,
}

/// Wohin das Geraet eine Einstellung legt.
///
/// Der Alltagsbetrieb schreibt ausschliesslich fluechtig. Dauerhaft wird nur
/// abgelegt, wenn der Nutzer es ausdruecklich verlangt, denn der Flash-Speicher
/// vertraegt nur begrenzt viele Schreibvorgaenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Volatile = 0x00,
    Persistent = 0x01,
}

/// Ein fertiger Bericht samt Report-Kennung und Pruefsumme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    bytes: [u8; BUFFER_LEN],
}

impl Report {
    /// Legt einen Bericht an und traegt Kopf und Pruefsumme ein.
    fn new(transaction_id: u8, command: Command, data_size: u8, arguments: &[u8]) -> Self {
        debug_assert!(arguments.len() <= MAX_ARGUMENTS, "Argumente passen nicht in den Bericht");
        debug_assert!(data_size as usize <= MAX_ARGUMENTS, "Nutzdatenlänge über dem Höchstwert");

        let mut bytes = [0_u8; BUFFER_LEN];
        bytes[0] = REPORT_ID;
        bytes[offset::TRANSACTION] = transaction_id;
        bytes[offset::DATA_SIZE] = data_size;
        bytes[offset::COMMAND_CLASS] = command.class();
        bytes[offset::COMMAND_ID] = command.id();
        bytes[offset::ARGUMENTS..offset::ARGUMENTS + arguments.len()].copy_from_slice(arguments);

        let mut report = Self { bytes };
        report.bytes[offset::CRC] = report.checksum();
        report
    }

    /// XOR ueber alle Bytes zwischen Transaktionskennung und Pruefsumme.
    fn checksum(&self) -> u8 {
        self.bytes[offset::TRANSACTION + 1..offset::CRC]
            .iter()
            .fold(0, |crc, byte| crc ^ byte)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Ein leerer Puffer, in den eine Antwort gelesen wird.
    pub fn empty_response() -> [u8; BUFFER_LEN] {
        let mut buffer = [0_u8; BUFFER_LEN];
        buffer[0] = REPORT_ID;
        buffer
    }

    pub fn command_class(&self) -> u8 {
        self.bytes[offset::COMMAND_CLASS]
    }

    pub fn command_id(&self) -> u8 {
        self.bytes[offset::COMMAND_ID]
    }

    pub fn transaction_id(&self) -> u8 {
        self.bytes[offset::TRANSACTION]
    }
}

/// Eine gelesene Antwort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    bytes: [u8; BUFFER_LEN],
}

impl Response {
    /// Nimmt einen gelesenen Puffer an, sofern er lang genug ist.
    ///
    /// Die Pruefsumme der Antwort wird geprueft: ein Geraet, das auf einem
    /// gemeinsam genutzten Kanal antwortet, liefert sonst gelegentlich
    /// Bruchstuecke, die wie eine gueltige Antwort aussehen.
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < BUFFER_LEN {
            return None;
        }
        let mut bytes = [0_u8; BUFFER_LEN];
        bytes.copy_from_slice(&buffer[..BUFFER_LEN]);
        let response = Self { bytes };

        (response.checksum_matches()).then_some(response)
    }

    fn checksum_matches(&self) -> bool {
        let computed = self.bytes[offset::TRANSACTION + 1..offset::CRC]
            .iter()
            .fold(0, |crc: u8, byte| crc ^ byte);
        computed == self.bytes[offset::CRC]
    }

    pub fn status(&self) -> Status {
        Status::from_byte(self.bytes[offset::STATUS])
    }

    /// Ob die Antwort zu dieser Anfrage gehoert.
    pub fn answers(&self, request: &Report) -> bool {
        self.bytes[offset::TRANSACTION] == request.transaction_id()
            && self.bytes[offset::COMMAND_CLASS] == request.command_class()
            && self.bytes[offset::COMMAND_ID] == request.command_id()
    }

    pub fn arguments(&self) -> &[u8] {
        let length = usize::from(self.bytes[offset::DATA_SIZE]).min(MAX_ARGUMENTS);
        &self.bytes[offset::ARGUMENTS..offset::ARGUMENTS + length]
    }
}

/// Firmware-Version lesen.
pub fn firmware_version(transaction_id: u8) -> Report {
    Report::new(transaction_id, Command::GetFirmwareVersion, 0x02, &[])
}

/// Helligkeit setzen, 0 bis 255.
pub fn brightness(transaction_id: u8, storage: Storage, led_id: u8, level: u8) -> Report {
    Report::new(
        transaction_id,
        Command::SetBrightness,
        0x03,
        &[storage as u8, led_id, level],
    )
}

/// Helligkeit lesen.
pub fn get_brightness(transaction_id: u8, storage: Storage, led_id: u8) -> Report {
    Report::new(transaction_id, Command::GetBrightness, 0x03, &[storage as u8, led_id])
}

/// Einen Effekt der Firmware setzen.
///
/// `flags` traegt je nach Effekt die Laufrichtung oder eine Unterart, `rate`
/// das Tempo. Bei den Effekten, die beides nicht kennen, bleiben beide null,
/// genau wie es die Mitschnitte in beiden Quellen zeigen.
pub fn effect(
    transaction_id: u8,
    storage: Storage,
    led_id: u8,
    effect: FirmwareEffect,
    flags: u8,
    rate: u8,
    colors: &[Rgb],
) -> Report {
    let mut arguments = Vec::with_capacity(6 + colors.len() * 3);
    arguments.extend_from_slice(&[storage as u8, led_id, effect as u8, flags, rate, colors.len() as u8]);
    for color in colors {
        arguments.extend_from_slice(&[color.r, color.g, color.b]);
    }

    let data_size = 0x06 + (colors.len() as u8) * 3;
    Report::new(transaction_id, Command::SetEffect, data_size, &arguments)
}

/// Das Geraet auf das selbst gerechnete Bild umstellen.
///
/// Anders als die uebrigen Effekte nimmt dieser Bericht keine Zone und keine
/// Farbe entgegen, und seine Laenge ist in beiden Quellen fest mit zwoelf
/// angegeben, obwohl keine Farben folgen.
pub fn custom_frame_mode(transaction_id: u8) -> Report {
    Report::new(
        transaction_id,
        Command::SetEffect,
        0x0C,
        &[0x00, 0x00, FirmwareEffect::CustomFrame as u8],
    )
}

/// Eine Zeile fertiger Farbwerte schreiben.
///
/// `start` und `stop` sind beide eingeschlossen. Die Laenge der Nutzdaten ist
/// bei dieser Maus die Laenge der Farbwerte plus fuenf; andere Modelle
/// verlangen stattdessen eine feste Laenge, deshalb steht es hier ausdruecklich.
pub fn frame_row(transaction_id: u8, row: u8, start: u8, stop: u8, colors: &[Rgb]) -> Report {
    debug_assert_eq!(colors.len(), usize::from(stop.saturating_sub(start)) + 1);

    let mut arguments = vec![0x00, 0x00, row, start, stop];
    for color in colors {
        arguments.extend_from_slice(&[color.r, color.g, color.b]);
    }

    let data_size = (colors.len() as u8) * 3 + 5;
    Report::new(transaction_id, Command::SetFrame, data_size, &arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Transaktionskennung der Mamba Elite.
    const TX: u8 = 0x1F;

    /// Nimmt den Bericht ohne Report-Kennung, so wie ihn die Mitschnitte in
    /// OpenRazer notieren.
    fn wire(report: &Report) -> &[u8] {
        &report.as_bytes()[1..]
    }

    #[test]
    fn the_header_sits_where_the_specification_says() {
        let report = effect(TX, Storage::Volatile, 0x05, FirmwareEffect::Off, 0, 0, &[]);
        let bytes = wire(&report);

        // Aus OpenRazer: 00 3f 0000 00 06 0f 02 010500000000
        // Hier mit der Kennung dieser Maus und fluechtigem Speicher.
        assert_eq!(bytes[0], 0x00, "Status in der Anfrage");
        assert_eq!(bytes[1], TX);
        assert_eq!(&bytes[2..4], &[0x00, 0x00], "verbleibende Pakete");
        assert_eq!(bytes[4], 0x00, "Protokollart");
        assert_eq!(bytes[5], 0x06, "Länge der Nutzdaten");
        assert_eq!(bytes[6], 0x0F, "Kommandoklasse");
        assert_eq!(bytes[7], 0x02, "Kommando");
        assert_eq!(&bytes[8..14], &[0x00, 0x05, 0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn static_colour_matches_the_recorded_packet() {
        // Aus OpenRazer: 010501000001ff0000, also Speicher, Zone, Effekt,
        // zweimal null, eine Farbe, dann Rot.
        let report = effect(TX, Storage::Persistent, 0x05, FirmwareEffect::Static, 0, 0, &[Rgb::new(255, 0, 0)]);
        let bytes = wire(&report);

        assert_eq!(bytes[5], 0x09, "sechs plus drei Byte Farbe");
        assert_eq!(&bytes[8..17], &[0x01, 0x05, 0x01, 0x00, 0x00, 0x01, 0xFF, 0x00, 0x00]);
    }

    #[test]
    fn the_wave_carries_direction_and_rate() {
        let report = effect(TX, Storage::Volatile, 0x00, FirmwareEffect::Wave, 0x01, 0x28, &[]);
        let bytes = wire(&report);

        assert_eq!(bytes[5], 0x06);
        assert_eq!(&bytes[8..14], &[0x00, 0x00, 0x04, 0x01, 0x28, 0x00]);
    }

    #[test]
    fn the_custom_frame_mode_keeps_its_fixed_length() {
        let report = custom_frame_mode(TX);
        let bytes = wire(&report);

        assert_eq!(bytes[5], 0x0C, "feste Länge, obwohl keine Farben folgen");
        assert_eq!(&bytes[8..11], &[0x00, 0x00, 0x08]);
    }

    #[test]
    fn a_frame_row_is_as_long_as_its_colours_plus_five() {
        let colors = [Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)];
        let report = frame_row(TX, 0, 0, 1, &colors);
        let bytes = wire(&report);

        assert_eq!(bytes[5], 11, "zwei Farben zu drei Byte plus fünf");
        assert_eq!(bytes[6], 0x0F);
        assert_eq!(bytes[7], 0x03);
        assert_eq!(&bytes[8..13], &[0x00, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(&bytes[13..19], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_checksum_covers_everything_between_transaction_and_itself() {
        let report = effect(TX, Storage::Volatile, 0x00, FirmwareEffect::Static, 0, 0, &[Rgb::new(9, 9, 9)]);
        let bytes = report.as_bytes();

        let expected = bytes[3..89].iter().fold(0_u8, |crc, byte| crc ^ byte);
        assert_eq!(bytes[89], expected);
        assert_eq!(bytes[90], 0x00, "reserviert");
    }

    #[test]
    fn a_response_must_match_its_request() {
        let request = brightness(TX, Storage::Volatile, 0x00, 128);

        // Antwort nachbauen: gleicher Kopf, Status angenommen, Pruefsumme neu
        let mut raw = [0_u8; BUFFER_LEN];
        raw.copy_from_slice(request.as_bytes());
        raw[offset::STATUS] = 0x02;
        raw[offset::CRC] = raw[3..89].iter().fold(0_u8, |crc, byte| crc ^ byte);

        let response = Response::parse(&raw).expect("Prüfsumme stimmt");
        assert!(response.answers(&request));
        assert!(response.status().is_ok());
        assert_eq!(response.arguments(), &[0x00, 0x00, 128]);
    }

    #[test]
    fn a_damaged_response_is_refused() {
        let request = brightness(TX, Storage::Volatile, 0x00, 128);
        let mut raw = [0_u8; BUFFER_LEN];
        raw.copy_from_slice(request.as_bytes());
        raw[20] ^= 0xFF;

        assert_eq!(Response::parse(&raw), None);
    }

    #[test]
    fn a_short_response_is_refused() {
        assert_eq!(Response::parse(&[0_u8; 40]), None);
    }
}
