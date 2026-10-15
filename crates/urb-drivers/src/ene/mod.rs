//! ENE-Steuerbausteine am SMBus, hier die der RGB-Speicherriegel.

pub mod dram;
pub mod link;
pub mod protocol;

pub use dram::DramSet;
