//! Verteilt einen Effekt auf die passende Zeichenroutine.

use urb_core::{EffectKind, EffectSettings, ZoneFrame};

use crate::animations::{spatial, uniform};
use crate::timing::RenderContext;

/// Zeichnet ein Bild eines Effekts in den Zonenpuffer.
///
/// Der Puffer wird vollstaendig ueberschrieben. Der Aufrufer muss ihn also
/// nicht vorher leeren, kann ihn aber ueber mehrere Bilder wiederverwenden und
/// spart sich damit eine Speicheranforderung je Bild.
pub fn render(effect: &EffectSettings, context: &RenderContext, frame: &mut ZoneFrame) {
    match effect.kind {
        EffectKind::Off => frame.fill(uniform::off()),
        EffectKind::Static => frame.fill(uniform::solid(effect)),
        EffectKind::Breathing => frame.fill(uniform::breathing(effect, context)),
        EffectKind::ColorCycle => frame.fill(uniform::color_cycle(effect, context)),
        EffectKind::ColorBreathing => frame.fill(uniform::color_breathing(effect, context)),
        EffectKind::Flash => frame.fill(uniform::flash(effect, context)),
        EffectKind::Rainbow => spatial::rainbow(effect, context, frame),
        EffectKind::RainbowStill => spatial::rainbow_still(effect, context, frame),
        EffectKind::Wave => spatial::wave(effect, context, frame),
        EffectKind::Twinkle => spatial::twinkle(effect, context, frame),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::Rgb;

    fn settings(kind: EffectKind) -> EffectSettings {
        EffectSettings {
            kind,
            colors: vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)],
            speed: 0.5,
            brightness: 1.0,
            direction: Default::default(),
            device_effect: None,
        }
    }

    #[test]
    fn every_effect_fills_the_whole_buffer() {
        for kind in EffectKind::ALL {
            let mut frame = ZoneFrame::new(0, 16);
            // Vorbelegung mit einer Farbe, die kein Effekt erzeugt
            frame.fill(Rgb::new(1, 2, 3));
            render(&settings(kind), &RenderContext::new(0.4, 16), &mut frame);

            assert!(
                frame.leds.iter().all(|led| *led != Rgb::new(1, 2, 3)),
                "{:?} hat Reste im Puffer gelassen",
                kind
            );
        }
    }

    #[test]
    fn off_turns_everything_black() {
        let mut frame = ZoneFrame::new(0, 8);
        render(&settings(EffectKind::Off), &RenderContext::new(2.0, 8), &mut frame);
        assert!(frame.leds.iter().all(|led| *led == Rgb::BLACK));
    }

    #[test]
    fn zero_brightness_turns_every_effect_black() {
        for kind in EffectKind::ALL {
            let effect = EffectSettings { brightness: 0.0, ..settings(kind) };
            let mut frame = ZoneFrame::new(0, 8);
            render(&effect, &RenderContext::new(1.1, 8), &mut frame);

            assert!(
                frame.leds.iter().all(|led| *led == Rgb::BLACK),
                "{:?} leuchtet trotz Helligkeit null",
                kind
            );
        }
    }

    #[test]
    fn empty_zones_do_not_panic() {
        for kind in EffectKind::ALL {
            let mut frame = ZoneFrame::new(0, 0);
            render(&settings(kind), &RenderContext::new(0.7, 0), &mut frame);
            assert!(frame.is_empty());
        }
    }

    #[test]
    fn static_effect_looks_the_same_at_any_time() {
        let effect = settings(EffectKind::Static);
        let mut early = ZoneFrame::new(0, 4);
        let mut late = ZoneFrame::new(0, 4);

        render(&effect, &RenderContext::new(0.0, 4), &mut early);
        render(&effect, &RenderContext::new(9999.0, 4), &mut late);

        assert_eq!(early, late);
    }
}
