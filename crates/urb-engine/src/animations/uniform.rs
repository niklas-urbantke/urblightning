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

/// Atmen, mit jedem Atemzug eine andere Farbe.
///
/// Die Farbe springt im dunklen Moment zwischen zwei Atemzuegen weiter, um ein
/// Sechstel des Farbkreises. Damit kommen die Grundfarben und ihre Mischungen
/// der Reihe nach dran, wie bei der Firmware der Sharkoon-Maus.
pub fn color_breathing(effect: &EffectSettings, context: &RenderContext) -> Rgb {
    const HUE_STEP: f32 = 60.0;

    let envelope = breathing_envelope(context.phase(effect));
    let breaths = (context.elapsed_seconds * crate::timing::frequency(effect.speed)).floor();
    let hue = (breaths * HUE_STEP).rem_euclid(360.0);
    Hsv::from_hue(hue).to_rgb().scaled(effect.brightness * envelope)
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
            device_effect: None,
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
    fn breathing_only_dims_the_chosen_colour() {
        let effect = red();
        let mut brightest = 0;

        for step in 0..100 {
            let context = RenderContext::new(step as f32 * 0.05, 1);
            let color = breathing(&effect, &context);
            // Der Farbton darf sich nicht veraendern, nur die Helligkeit
            assert_eq!((color.g, color.b), (0, 0));
            brightest = brightest.max(color.r);
        }

        assert_eq!(brightest, 255, "die volle Helligkeit wurde nie erreicht");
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
    fn colour_breathing_changes_colour_between_breaths() {
        let effect = red();
        let period = 1.0 / crate::timing::frequency(1.0);
        // Mitten im ersten und mitten im zweiten Atemzug
        let first = color_breathing(&effect, &RenderContext::new(period * 0.5, 1));
        let second = color_breathing(&effect, &RenderContext::new(period * 1.5, 1));

        assert_ne!(first, Rgb::BLACK);
        assert_ne!(second, Rgb::BLACK);
        assert_ne!(first, second);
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
