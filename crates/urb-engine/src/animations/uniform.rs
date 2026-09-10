//! Effekte, die die ganze Zone zu jedem Zeitpunkt gleich einfaerben.
//!
//! Sie brauchen die Geometrie der Zone nicht zu kennen und sehen auf einem
//! einzelnen Leuchtpunkt genauso aus wie auf einem langen Streifen.

use urb_core::{EffectSettings, Hsv, Rgb};

use crate::timing::{breathing_envelope, RenderContext};

/// Beleuchtung aus.
pub fn off() -> Rgb {
    Rgb::BLACK
}

/// Eine feste Farbe.
pub fn solid(effect: &EffectSettings) -> Rgb {
    effect.color(0).scaled(effect.brightness)
}

/// Gleichmaessiges Auf- und Abblenden einer Farbe.
pub fn breathing(effect: &EffectSettings, context: &RenderContext) -> Rgb {
    let envelope = breathing_envelope(context.phase(effect));
    effect.color(0).scaled(effect.brightness * envelope)
}

/// Durchlauf durch den kompletten Farbkreis.
pub fn color_cycle(effect: &EffectSettings, context: &RenderContext) -> Rgb {
    let hue = context.phase(effect) * 360.0;
    Hsv::from_hue(hue).to_rgb().scaled(effect.brightness)
}

/// Kurze, harte Blitze.
///
/// Der Anteil der Leuchtdauer ist bewusst klein. Ein Blitz, der laenger an als
/// aus ist, wirkt nicht mehr wie ein Blitz, sondern wie ein zaeher Blinker.
pub fn flash(effect: &EffectSettings, context: &RenderContext) -> Rgb {
    const DUTY_CYCLE: f32 = 0.15;

    if context.phase(effect) < DUTY_CYCLE {
        effect.color(0).scaled(effect.brightness)
    } else {
        Rgb::BLACK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::EffectKind;

    fn red() -> EffectSettings {
        EffectSettings {
            kind: EffectKind::Static,
            colors: vec![Rgb::new(255, 0, 0)],
            speed: 1.0,
            brightness: 1.0,
            direction: Default::default(),
        }
    }

    #[test]
    fn brightness_scales_the_solid_colour() {
        let effect = EffectSettings { brightness: 0.5, ..red() };
        assert_eq!(solid(&effect), Rgb::new(128, 0, 0));
    }

    #[test]
    fn breathing_is_dark_at_the_start_of_the_cycle() {
        let effect = red();
        assert_eq!(breathing(&effect, &RenderContext::new(0.0, 1)), Rgb::BLACK);
    }

    #[test]
    fn breathing_never_exceeds_the_chosen_colour() {
        let effect = red();
        for step in 0..100 {
            let context = RenderContext::new(step as f32 * 0.05, 1);
            assert!(breathing(&effect, &context).r <= 255);
            assert_eq!(breathing(&effect, &context).g, 0);
        }
    }

    #[test]
    fn colour_cycle_starts_at_red_and_passes_through_green() {
        let effect = red();
        assert_eq!(color_cycle(&effect, &RenderContext::new(0.0, 1)), Rgb::new(255, 0, 0));

        // Ein Drittel eines Durchlaufs entspricht 120 Grad im Farbkreis
        let third = 1.0 / crate::timing::frequency(1.0) / 3.0;
        assert_eq!(color_cycle(&effect, &RenderContext::new(third, 1)), Rgb::new(0, 255, 0));
    }

    #[test]
    fn flash_is_dark_most_of_the_time() {
        let effect = red();
        let period = 1.0 / crate::timing::frequency(1.0);
        let lit = (0..100)
            .filter(|step| {
                let context = RenderContext::new(*step as f32 * period / 100.0, 1);
                flash(&effect, &context) != Rgb::BLACK
            })
            .count();

        assert!(lit > 0 && lit < 30, "Leuchtanteil war {lit} von 100");
    }
}
