//! Effekte, die einzelne LEDs unterschiedlich einfaerben.
//!
//! Sie schreiben direkt in den Zonenpuffer, weil sie die Position jeder LED
//! kennen muessen. Auf einer Zone mit nur einer LED liefern sie ein sinnvolles,
//! wenn auch langweiliges Ergebnis, deshalb braucht der Aufrufer keine
//! Sonderbehandlung.

use urb_core::{EffectSettings, Hsv, ZoneFrame};

use crate::timing::{deterministic_noise, RenderContext};

/// Farbkreis ueber die Zone verteilt, wandert mit der Zeit.
pub fn rainbow(effect: &EffectSettings, context: &RenderContext, frame: &mut ZoneFrame) {
    let offset = context.phase(effect);

    for (index, led) in frame.leds.iter_mut().enumerate() {
        *led = Hsv::from_hue((context.position(index) + offset) * 360.0)
            .to_rgb()
            .scaled(effect.brightness);
    }
}

/// Derselbe Farbkreis, aber stehend.
///
/// Gerechnet wird er nur ein einziges Mal, weil sich nichts aendert: der Plan
/// meldet ihn als unbewegt, und die Effektmaschine schreibt dann genau ein
/// Bild. Jede Zone zeigt einen vollen Farbkreis, auf der Razer-Maus also
/// beide Flanken je einen.
///
/// Die Laufrichtung dreht ihn um. Das ist die einzige Wirkung, die sie hier
/// noch haben kann, und sie entscheidet, an welchem Ende Rot liegt. Damit
/// lassen sich zwei gegenueberliegende Streifen spiegeln.
pub fn rainbow_still(effect: &EffectSettings, context: &RenderContext, frame: &mut ZoneFrame) {
    for (index, led) in frame.leds.iter_mut().enumerate() {
        let position = match effect.direction {
            urb_core::Direction::Forward => context.position(index),
            urb_core::Direction::Backward => 1.0 - context.position(index),
        };
        *led = Hsv::from_hue(position * 360.0).to_rgb().scaled(effect.brightness);
    }
}

/// Verlauf zwischen zwei Farben, der durch die Zone laeuft.
///
/// Der Verlauf ist gespiegelt aufgebaut, laeuft also von der ersten Farbe zur
/// zweiten und wieder zurueck. Ohne die Spiegelung gaebe es an der Nahtstelle
/// zwischen Ende und Anfang einen harten Sprung.
pub fn wave(effect: &EffectSettings, context: &RenderContext, frame: &mut ZoneFrame) {
    let offset = context.phase(effect);
    let from = effect.color(0);
    let to = effect.color(1);

    for (index, led) in frame.leds.iter_mut().enumerate() {
        let position = (context.position(index) + offset).rem_euclid(1.0);
        let mixed = if position < 0.5 {
            position * 2.0
        } else {
            (1.0 - position) * 2.0
        };
        *led = from.lerp(to, mixed).scaled(effect.brightness);
    }
}

/// Einzelne LEDs glimmen zufaellig auf und wieder ab.
///
/// Jede LED bekommt einen festen Versatz im Durchlauf, sodass sie zu einem
/// eigenen Zeitpunkt aufleuchtet. Der Versatz stammt aus einem Streuwert und
/// nicht aus einem Zufallsgenerator, damit das Muster nach einem Neustart
/// dasselbe ist und sich testen laesst.
pub fn twinkle(effect: &EffectSettings, context: &RenderContext, frame: &mut ZoneFrame) {
    /// Anteil eines Durchlaufs, den eine einzelne LED zum Aufglimmen braucht.
    const SPARKLE_WIDTH: f32 = 0.25;
    /// Grundhelligkeit, damit die Zone zwischen den Funken nicht ganz dunkel wird.
    const FLOOR: f32 = 0.08;

    let phase = context.phase(effect);
    let color = effect.color(0);

    for (index, led) in frame.leds.iter_mut().enumerate() {
        let stagger = deterministic_noise(0x5EED, index as u32);
        let local = (phase + stagger).rem_euclid(1.0);

        let intensity = if local < SPARKLE_WIDTH {
            // Dreieck: schnell hell werden, langsamer wieder abklingen
            let progress = local / SPARKLE_WIDTH;
            1.0 - (progress * 2.0 - 1.0).abs()
        } else {
            0.0
        };

        *led = color.scaled(effect.brightness * (FLOOR + intensity * (1.0 - FLOOR)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::{EffectKind, Rgb};

    fn effect(kind: EffectKind, colors: Vec<Rgb>) -> EffectSettings {
        EffectSettings {
            kind,
            colors,
            speed: 1.0,
            brightness: 1.0,
            direction: Default::default(),
            device_effect: None,
        }
    }

    #[test]
    fn rainbow_spreads_different_hues_across_the_strip() {
        let settings = effect(EffectKind::Rainbow, vec![]);
        let mut frame = ZoneFrame::new(0, 12);
        rainbow(&settings, &RenderContext::new(0.0, 12), &mut frame);

        assert_eq!(frame.leds[0], Rgb::new(255, 0, 0));
        // Ein Drittel des Streifens entspricht 120 Grad im Farbkreis
        assert_eq!(frame.leds[4], Rgb::new(0, 255, 0));
        assert_eq!(frame.leds[8], Rgb::new(0, 0, 255));
    }

    #[test]
    fn rainbow_on_a_single_led_still_produces_a_colour() {
        let settings = effect(EffectKind::Rainbow, vec![]);
        let mut frame = ZoneFrame::new(0, 1);
        rainbow(&settings, &RenderContext::new(0.0, 1), &mut frame);

        assert_ne!(frame.leds[0], Rgb::BLACK);
    }

    #[test]
    fn wave_has_no_hard_seam_between_the_ends() {
        let settings = effect(EffectKind::Wave, vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)]);
        let mut frame = ZoneFrame::new(0, 20);
        wave(&settings, &RenderContext::new(0.0, 20), &mut frame);

        let first = frame.leds[0];
        let last = frame.leds[19];
        let gap = (first.r as i32 - last.r as i32).abs() + (first.b as i32 - last.b as i32).abs();
        // Ein Sprung von einer Farbe zur anderen waere rund 510
        assert!(gap < 80, "Sprung an der Nahtstelle war {gap}");
    }

    #[test]
    fn wave_reaches_both_chosen_colours() {
        let settings = effect(EffectKind::Wave, vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)]);
        let mut frame = ZoneFrame::new(0, 40);
        wave(&settings, &RenderContext::new(0.0, 40), &mut frame);

        assert!(frame.leds.iter().any(|led| led.r > 240));
        assert!(frame.leds.iter().any(|led| led.b > 240));
    }

    #[test]
    fn twinkle_lights_some_leds_but_not_all() {
        let settings = effect(EffectKind::Twinkle, vec![Rgb::WHITE]);
        let mut frame = ZoneFrame::new(0, 40);
        twinkle(&settings, &RenderContext::new(0.0, 40), &mut frame);

        let bright = frame.leds.iter().filter(|led| led.r > 200).count();
        assert!(bright > 0, "keine LED hat geleuchtet");
        assert!(bright < 40, "alle LEDs haben gleichzeitig geleuchtet");
    }

    #[test]
    fn twinkle_repeats_itself_across_restarts() {
        let settings = effect(EffectKind::Twinkle, vec![Rgb::WHITE]);
        let mut first = ZoneFrame::new(0, 30);
        let mut second = ZoneFrame::new(0, 30);

        twinkle(&settings, &RenderContext::new(1.5, 30), &mut first);
        twinkle(&settings, &RenderContext::new(1.5, 30), &mut second);

        assert_eq!(first, second);
    }
    #[test]
    fn the_still_rainbow_looks_the_same_at_any_time() {
        let settings = effect(EffectKind::RainbowStill, vec![]);
        let mut early = ZoneFrame::new(0, 20);
        let mut late = ZoneFrame::new(0, 20);

        rainbow_still(&settings, &RenderContext::new(0.0, 20), &mut early);
        rainbow_still(&settings, &RenderContext::new(9999.0, 20), &mut late);

        assert_eq!(early, late);
    }

    #[test]
    fn the_still_rainbow_spreads_the_whole_circle() {
        let settings = effect(EffectKind::RainbowStill, vec![]);
        let mut frame = ZoneFrame::new(0, 20);
        rainbow_still(&settings, &RenderContext::new(0.0, 20), &mut frame);

        // Erste LD rot, in der Mitte Cyan: der Kreis ist einmal durchlaufen
        assert!(frame.leds[0].r > 240 && frame.leds[0].g < 20);
        let middle = frame.leds[10];
        assert!(middle.g > 200 && middle.b > 200 && middle.r < 40, "Mitte war {middle:?}");
    }

    #[test]
    fn every_zone_shows_the_whole_circle_on_its_own() {
        let settings = effect(EffectKind::RainbowStill, vec![]);

        // Eine Flanke der Razer-Maus hat neun Punkte und zeigt trotzdem den
        // ganzen Kreis, nicht einen Ausschnitt
        let mut flank = ZoneFrame::new(2, 9);
        rainbow_still(&settings, &RenderContext::new(0.0, 9), &mut flank);

        assert!(flank.leds[0].r > 240, "die Flanke beginnt bei Rot");
        assert!(flank.leds.iter().any(|led| led.g > 200), "Grün fehlt");
        assert!(flank.leds.iter().any(|led| led.b > 200), "Blau fehlt");
    }

    #[test]
    fn two_flanks_can_be_mirrored_with_the_direction() {
        let forward = EffectSettings { direction: urb_core::Direction::Forward, ..effect(EffectKind::RainbowStill, vec![]) };
        let backward = EffectSettings { direction: urb_core::Direction::Backward, ..effect(EffectKind::RainbowStill, vec![]) };

        let mut left = ZoneFrame::new(2, 9);
        let mut right = ZoneFrame::new(3, 9);
        rainbow_still(&forward, &RenderContext::new(0.0, 9), &mut left);
        rainbow_still(&backward, &RenderContext::new(0.0, 9), &mut right);

        // Beide beginnen bei Rot, laufen aber in verschiedene Richtungen
        assert!(left.leds[0].r > 240 && right.leds[0].r > 240);
        assert_ne!(left.leds[1], right.leds[1]);
    }
}
