//! Liest die RGB-Speicherriegel aus: Adresse, LED-Zahl und eingebauten Effekt.
//!
//! Schreibt nur die Registeradressen, die zum Lesen noetig sind. Sitzen
//! Riegel noch an der Einschaltadresse, werden sie wie bei OpenRGB verteilt.
//!
//! `cargo run -p urb-drivers --example ene-inspect`

use std::time::Instant;

use urb_drivers::ene::DramSet;

fn main() {
    tracing_subscriber::fmt().with_env_filter("debug").init();

    let started = Instant::now();
    let Some(mut dram) = DramSet::discover() else {
        println!("Keine Speicherriegel gefunden");
        return;
    };
    println!("Erkennung: {:?}", started.elapsed());

    for (index, module) in dram.modules().to_vec().iter().enumerate() {
        let started = Instant::now();
        let effect = dram.read_effect(index);
        println!(
            "RAM {}: Adresse 0x{:02x}, {} LEDs, Effekt {:?} (gelesen in {:?})",
            index + 1,
            module.address,
            module.led_count,
            effect,
            started.elapsed()
        );
    }
}
