//! Diagnosewerkzeug: zeigt, was urblightning auf diesem Rechner findet.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example probe
//! ```
//!
//! Gibt zuerst alle HID-Schnittstellen der bekannten Hersteller aus, danach die
//! Geraete, die sich tatsaechlich oeffnen liessen. Weichen beide voneinander
//! ab, fehlen in aller Regel die udev-Regeln.

use urb_drivers::transport::hid::InterfaceFilter;
use urb_drivers::{DeviceRegistry, ProbeContext};

/// Hersteller, deren Geraete ueberhaupt Beleuchtung haben koennten.
const KNOWN_VENDORS: &[(u16, &str)] = &[(0x1462, "MSI"), (0x145F, "Trust"), (0x260D, "Sharkoon"), (0x3555, "Sharkoon")];

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    println!("HID-Schnittstellen bekannter Hersteller");
    println!("{}", "=".repeat(70));
    list_interfaces();

    println!();
    println!("Geräte, die urblightning öffnen konnte");
    println!("{}", "=".repeat(70));
    list_devices();
}

fn list_interfaces() {
    let context = match ProbeContext::new() {
        Ok(context) => context,
        Err(err) => {
            println!("hidapi ließ sich nicht starten: {err}");
            return;
        }
    };

    let mut found = 0;
    for candidate in context.hid.device_list() {
        let Some((_, vendor)) = KNOWN_VENDORS
            .iter()
            .find(|(id, _)| *id == candidate.vendor_id())
        else {
            continue;
        };

        found += 1;
        println!(
            "{vendor} {:04x}:{:04x}  Interface {}  Usage {:04x}:{:04x}",
            candidate.vendor_id(),
            candidate.product_id(),
            candidate.interface_number(),
            candidate.usage_page(),
            candidate.usage(),
        );
        println!("    Pfad     {}", candidate.path().to_string_lossy());
        println!(
            "    Produkt  {}",
            candidate.product_string().unwrap_or("ohne Bezeichnung")
        );

        // Der Oeffnungsversuch trennt fehlende Rechte von fehlender Unterstuetzung
        let filter = InterfaceFilter::new(candidate.vendor_id(), candidate.product_id())
            .with_interface(candidate.interface_number());
        let openable = urb_drivers::transport::hid::HidTransport::open_all(&context.hid, &filter)
            .into_iter()
            .any(|result| result.is_ok());
        println!("    Zugriff  {}", if openable { "möglich" } else { "verweigert" });
    }

    if found == 0 {
        println!("Keine Schnittstelle eines bekannten Herstellers gefunden.");
    }
}

fn list_devices() {
    let registry = match DeviceRegistry::probe() {
        Ok(registry) => registry,
        Err(err) => {
            println!("Suche fehlgeschlagen: {err}");
            return;
        }
    };

    if registry.is_empty() {
        println!("Kein Gerät geöffnet.");
        println!();
        println!("Fehlen die Geräteberechtigungen, hilft:");
        println!("    sudo packaging/udev/install.sh");
        return;
    }

    for info in registry.infos() {
        println!();
        println!("{} ({})", info.name, info.vendor);
        println!("    Kennung      {}", info.id);
        println!("    Treiber      {}", info.driver);
        println!("    Direktmodus  {}", ja_nein(info.capabilities.direct_mode));
        println!("    Flash        {}", ja_nein(info.capabilities.persistent));
        println!(
            "    Effekte      {}",
            info.capabilities
                .hardware_effects
                .iter()
                .map(|effect| effect.label())
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!("    Zonen:");
        for zone in &info.zones {
            println!(
                "        [{}] {:<12} {:>4} LED{}",
                zone.index,
                zone.name,
                zone.led_count,
                if zone.resizable { ", Länge einstellbar" } else { "" }
            );
        }
    }
}

fn ja_nein(value: bool) -> &'static str {
    if value {
        "ja"
    } else {
        "nein"
    }
}
