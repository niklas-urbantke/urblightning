//! Prueft den Direktmodus eines Geraets an der Hardware.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-engine --example direct-check -- <geraetekennung> <zone> [sekunden]
//! ```
//!
//! Setzt auf der Zone einen Effekt, den die Anwendung selbst rechnet
//! (Farbatmen), laesst die Maschine einige Sekunden laufen und gibt aus, was
//! die Maschine dabei meldet. Fuer die Fehlersuche, wenn ein Geraet im
//! Direktmodus dunkel bleibt. Die Anwendung darf dabei nicht laufen.

use std::time::{Duration, Instant};

use urb_core::{DeviceId, EffectKind, EffectSettings, Profile, Rgb};
use urb_drivers::DeviceRegistry;
use urb_engine::LightingEngine;

fn main() {
    tracing_subscriber::fmt().with_env_filter("debug").init();

    let mut args = std::env::args().skip(1);
    let device = DeviceId::from_raw(args.next().expect("Geraetekennung"));
    let zone: usize = args.next().and_then(|arg| arg.parse().ok()).expect("Zone");
    let seconds: u64 = args.next().and_then(|arg| arg.parse().ok()).unwrap_or(3);

    let registry = DeviceRegistry::probe().expect("Geraete");
    let mut engine = LightingEngine::new(registry);

    let mut profile = Profile::new("Pruefung");
    profile.set_effect(
        device.clone(),
        zone,
        EffectSettings { kind: EffectKind::ColorBreathing, colors: vec![Rgb::WHITE], ..EffectSettings::default() },
    );
    let failures = engine.apply_profile(&profile);
    println!("Anwenden: {} Fehler {:?}", failures.len(), failures.iter().map(|f| &f.message).collect::<Vec<_>>());

    let start = Instant::now();
    let mut frames = 0;
    while start.elapsed() < Duration::from_secs(seconds) {
        let failures = engine.tick();
        if !failures.is_empty() {
            println!("Bild {frames}: {:?}", failures.iter().map(|f| &f.message).collect::<Vec<_>>());
        }
        frames += 1;
        std::thread::sleep(Duration::from_millis(33));
    }
    println!("{frames} Bilder gerechnet, Maschine braucht Takt: {}", engine.needs_ticking());
    engine.shutdown();
}
