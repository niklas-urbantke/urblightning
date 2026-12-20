//! Liest aus, was eine Razer-Maus ueber sich verraet. Schreibt nichts.
//!
//! Aufruf:
//!
//! ```text
//! cargo run -p urb-drivers --example razer-inspect
//! ```
//!
//! Zeigt alle HID-Sammlungen des Geraets, damit sich der Steuerkanal
//! nachpruefen laesst, und fragt dann Firmware-Version und Helligkeit je Zone
//! ab. Antwortet das Geraet darauf, stimmen Transaktionskennung und
//! Pruefsummen.

use urb_drivers::razer::link::exchange;
use urb_drivers::razer::model::MODELS;
use urb_drivers::razer::protocol::{self, Storage};
use urb_drivers::razer::{CONTROL_INTERFACE, CONTROL_USAGE, CONTROL_USAGE_PAGE, VENDOR_ID};
use urb_drivers::transport::hid::{HidTransport, InterfaceFilter};
use urb_drivers::ProbeContext;

fn main() {
    let context = ProbeContext::new().expect("hidapi");

    println!("HID-Sammlungen mit der Herstellerkennung {VENDOR_ID:04x}:");
    for entry in context.hid.device_list().filter(|entry| entry.vendor_id() == VENDOR_ID) {
        println!(
            "  {:04x}:{:04x} Interface {} Usage Page {:04x} Usage {:04x}  {}",
            entry.vendor_id(),
            entry.product_id(),
            entry.interface_number(),
            entry.usage_page(),
            entry.usage(),
            entry.path().to_string_lossy()
        );
    }

    for model in MODELS {
        let filter = InterfaceFilter::new(VENDOR_ID, model.product_id)
            .with_usage(CONTROL_USAGE_PAGE, CONTROL_USAGE)
            .with_interface(CONTROL_INTERFACE);

        for opened in HidTransport::open_all(&context.hid, &filter) {
            let transport = match opened {
                Ok(transport) => transport,
                Err(err) => {
                    eprintln!("{}: {err}", model.name);
                    continue;
                }
            };

            println!("\n{} an {}", model.name, transport.path());

            match exchange(&transport, &protocol::firmware_version(model.transaction_id)) {
                Ok(response) => {
                    let data = response.arguments();
                    println!(
                        "  Firmware {}.{}",
                        data.first().copied().unwrap_or(0),
                        data.get(1).copied().unwrap_or(0)
                    );
                }
                Err(err) => println!("  Firmware-Version: {err}"),
            }

            for zone in model.zones {
                let request =
                    protocol::get_brightness(model.transaction_id, Storage::Volatile, zone.led_id);
                match exchange(&transport, &request) {
                    Ok(response) => println!(
                        "  {:<14} Kennung 0x{:02x}, Spalten {}..{}, Helligkeit {}",
                        zone.name,
                        zone.led_id,
                        zone.first_column,
                        zone.first_column + zone.led_count - 1,
                        response.arguments().get(2).copied().unwrap_or(0)
                    ),
                    Err(err) => println!("  {:<14} {err}", zone.name),
                }
            }
        }
    }
}
