//! SMBus-Zugriff ueber `/dev/i2c-*` und die Registerbefehle des ENE-Bausteins.
//!
//! Der Kernel bietet dafuer den Aufruf `I2C_SMBUS` an. Vor jedem Zugriff wird
//! mit `I2C_SLAVE` die Adresse des Riegels gewaehlt. Ist an einer Adresse ein
//! Kerneltreiber gebunden, lehnt der Kernel das ab, das schuetzt zum Beispiel
//! die SPD-Bausteine, an denen `spd5118` haengt.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use urb_core::{Error, Result};

use crate::ene::protocol::{
    address_word, assert_write_is_safe, COMMAND_ADDRESS, COMMAND_READ_BYTE, COMMAND_WRITE_BLOCK,
    COMMAND_WRITE_BYTE, MAX_BLOCK,
};

// Aus linux/i2c-dev.h und linux/i2c.h
const I2C_SLAVE: libc::c_ulong = 0x0703;
const I2C_SMBUS: libc::c_ulong = 0x0720;
const I2C_SMBUS_READ: u8 = 1;
const I2C_SMBUS_WRITE: u8 = 0;
const I2C_SMBUS_BYTE: u32 = 1;
const I2C_SMBUS_BYTE_DATA: u32 = 2;
const I2C_SMBUS_WORD_DATA: u32 = 3;
const I2C_SMBUS_BLOCK_DATA: u32 = 5;
const I2C_SMBUS_BLOCK_MAX: usize = 32;

#[repr(C)]
struct SmbusData {
    // Die Union des Kernels: Byte, Wort oder Block mit Laenge davor
    block: [u8; I2C_SMBUS_BLOCK_MAX + 2],
}

#[repr(C)]
struct SmbusIoctl {
    read_write: u8,
    command: u8,
    size: u32,
    data: *mut SmbusData,
}

/// Namen der Busse, an denen die Speicherriegel haengen. Bei AMD ist das der
/// erste Anschluss des PIIX4-Bausteins, bei Intel der I801.
const DRAM_BUS_NAMES: [&str; 2] = ["SMBus PIIX4 adapter port 0 ", "SMBus I801 adapter"];

/// Ein geoeffneter SMBus.
pub struct SmbusLink {
    file: File,
    path: PathBuf,
    selected: Option<u16>,
}

impl SmbusLink {
    /// Sucht den Bus der Speicherriegel und oeffnet ihn.
    pub fn open_dram_bus() -> Result<Self> {
        let path = find_dram_bus()
            .ok_or_else(|| Error::transport("Kein SMBus für Speicherriegel gefunden"))?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                Error::PermissionDenied { path: path.display().to_string() }
            } else {
                Error::transport(format!("{}: {err}", path.display()))
            }
        })?;
        Ok(Self { file, path: path.to_path_buf(), selected: None })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn select(&mut self, address: u16) -> Result<()> {
        if self.selected == Some(address) {
            return Ok(());
        }
        // SAFETY: I2C_SLAVE erwartet die Adresse als Zahl, kein Zeiger
        let result = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SLAVE, libc::c_ulong::from(address)) };
        if result < 0 {
            self.selected = None;
            return Err(self.last_error(address, "Adresse wählen"));
        }
        self.selected = Some(address);
        Ok(())
    }

    fn transfer(&mut self, address: u16, read_write: u8, command: u8, size: u32, data: &mut SmbusData) -> Result<()> {
        self.select(address)?;
        let mut request = SmbusIoctl { read_write, command, size, data };
        // SAFETY: Zeiger auf eine gueltige, ausreichend grosse Struktur, die
        // waehrend des Aufrufs lebt
        let result = unsafe { libc::ioctl(self.file.as_raw_fd(), I2C_SMBUS, &mut request as *mut SmbusIoctl) };
        if result < 0 {
            return Err(self.last_error(address, "Übertragung"));
        }
        Ok(())
    }

    fn last_error(&self, address: u16, step: &str) -> Error {
        let err = std::io::Error::last_os_error();
        Error::transport(format!("{} 0x{address:02x}, {step}: {err}", self.path.display()))
    }

    /// Liest ein Byte ohne Befehl. Antwortet niemand, ist die Adresse frei.
    pub fn read_byte(&mut self, address: u16) -> Result<u8> {
        let mut data = SmbusData { block: [0; I2C_SMBUS_BLOCK_MAX + 2] };
        self.transfer(address, I2C_SMBUS_READ, 0, I2C_SMBUS_BYTE, &mut data)?;
        Ok(data.block[0])
    }

    pub fn read_byte_data(&mut self, address: u16, command: u8) -> Result<u8> {
        let mut data = SmbusData { block: [0; I2C_SMBUS_BLOCK_MAX + 2] };
        self.transfer(address, I2C_SMBUS_READ, command, I2C_SMBUS_BYTE_DATA, &mut data)?;
        Ok(data.block[0])
    }

    fn write_byte_data(&mut self, address: u16, command: u8, value: u8) -> Result<()> {
        let mut data = SmbusData { block: [0; I2C_SMBUS_BLOCK_MAX + 2] };
        data.block[0] = value;
        self.transfer(address, I2C_SMBUS_WRITE, command, I2C_SMBUS_BYTE_DATA, &mut data)
    }

    fn write_word_data(&mut self, address: u16, command: u8, value: u16) -> Result<()> {
        let mut data = SmbusData { block: [0; I2C_SMBUS_BLOCK_MAX + 2] };
        data.block[..2].copy_from_slice(&value.to_le_bytes());
        self.transfer(address, I2C_SMBUS_WRITE, command, I2C_SMBUS_WORD_DATA, &mut data)
    }

    fn write_block_data(&mut self, address: u16, command: u8, bytes: &[u8]) -> Result<()> {
        let mut data = SmbusData { block: [0; I2C_SMBUS_BLOCK_MAX + 2] };
        data.block[0] = bytes.len() as u8;
        data.block[1..=bytes.len()].copy_from_slice(bytes);
        self.transfer(address, I2C_SMBUS_WRITE, command, I2C_SMBUS_BLOCK_DATA, &mut data)
    }

    /// Liest ein Register des ENE-Bausteins.
    pub fn ene_read(&mut self, address: u16, register: u16) -> Result<u8> {
        self.write_word_data(address, COMMAND_ADDRESS, address_word(register))?;
        self.read_byte_data(address, COMMAND_READ_BYTE)
    }

    /// Schreibt ein Register des ENE-Bausteins.
    pub fn ene_write(&mut self, address: u16, register: u16, value: u8) -> Result<()> {
        assert_write_is_safe(register, value);
        self.write_word_data(address, COMMAND_ADDRESS, address_word(register))?;
        self.write_byte_data(address, COMMAND_WRITE_BYTE, value)
    }

    /// Schreibt mehrere Register ab `register`, in Bloecken zu drei Byte.
    ///
    /// Nimmt der Bus keine Bloecke an, geht es wie bei OpenRGB Byte fuer Byte
    /// weiter. Der Baustein zaehlt die Adresse dabei selbst hoch.
    pub fn ene_write_block(&mut self, address: u16, register: u16, bytes: &[u8]) -> Result<()> {
        for (index, chunk) in bytes.chunks(MAX_BLOCK).enumerate() {
            let start = register + (index * MAX_BLOCK) as u16;
            self.write_word_data(address, COMMAND_ADDRESS, address_word(start))?;
            if self.write_block_data(address, COMMAND_WRITE_BLOCK, chunk).is_err() {
                for byte in chunk {
                    self.write_byte_data(address, COMMAND_WRITE_BYTE, *byte)?;
                }
            }
        }
        Ok(())
    }
}

/// Der erste Bus, dessen Name zu einem bekannten Speicherbus passt.
fn find_dram_bus() -> Option<PathBuf> {
    let mut entries: Vec<_> = std::fs::read_dir("/sys/class/i2c-dev").ok()?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    entries.into_iter().find_map(|entry| {
        let name = std::fs::read_to_string(entry.path().join("name")).ok()?;
        DRAM_BUS_NAMES
            .iter()
            .any(|known| name.starts_with(known))
            .then(|| Path::new("/dev").join(entry.file_name()))
    })
}
