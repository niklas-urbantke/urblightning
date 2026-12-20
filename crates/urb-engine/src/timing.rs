//! Zeitbasis der Effektmaschine.
//!
//! Alle Effekte rechnen mit einer Phase zwischen 0.0 und 1.0 statt mit
//! Sekunden. Dadurch sehen sie unabhaengig von der eingestellten Bildrate
//! gleich aus, und ein Effekt laesst sich testen, ohne auf die Uhr zu warten.

use urb_core::EffectSettings;

/// Langsamste Wiederholrate in Durchlaeufen je Sekunde.
const SLOWEST_HZ: f32 = 0.12;
/// Schnellste Wiederholrate in Durchlaeufen je Sekunde.
///
/// Deutlich darueber wird aus einem Effekt ein Flackern, das bei manchen
/// Menschen Beschwerden ausloest. Die Grenze ist bewusst konservativ.
const FASTEST_HZ: f32 = 2.0;

/// Was ein Effekt zum Zeichnen eines einzelnen Bildes braucht.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderContext {
    /// Vergangene Zeit seit dem Start des Effekts, in Sekunden.
    pub elapsed_seconds: f32,
    /// Anzahl LEDs der Zone, fuer die gezeichnet wird.
    pub led_count: usize,
}

impl RenderContext {
    pub fn new(elapsed_seconds: f32, led_count: usize) -> Self {
        Self { elapsed_seconds, led_count }
    }

    /// Wo eine LED in ihrer Zone liegt, von 0.0 bis knapp unter 1.0.
    ///
    /// Jede Zone ist fuer sich ein voller Durchlauf. Ein Regenbogen auf einer
    /// Zone mit neun Punkten zeigt also den ganzen Farbkreis, nicht einen
    /// Ausschnitt davon.
    pub fn position(&self, index: usize) -> f32 {
        index as f32 / self.led_count.max(1) as f32
    }

    /// Position im Effektdurchlauf, 0.0 bis knapp unter 1.0.
    ///
    /// Die Laufrichtung dreht die Phase um, statt die Zeit rueckwaerts laufen zu
    /// lassen. Das haelt die Effekte selbst richtungsfrei.
    pub fn phase(&self, effect: &EffectSettings) -> f32 {
        let raw = self.elapsed_seconds * frequency(effect.speed);
        let forward = raw.rem_euclid(1.0);
        match effect.direction {
            urb_core::Direction::Forward => forward,
            urb_core::Direction::Backward => 1.0 - forward,
        }
    }
}

/// Uebersetzt den Geschwindigkeitsregler in Durchlaeufe je Sekunde.
pub fn frequency(speed: f32) -> f32 {
    SLOWEST_HZ + speed.clamp(0.0, 1.0) * (FASTEST_HZ - SLOWEST_HZ)
}

/// Weiche Auf- und Abblende ueber einen vollen Durchlauf.
///
/// Bewusst kein Sinus: eine Kosinuskurve verweilt an den Umkehrpunkten laenger,
/// was dem Auge als ruhiges Atmen erscheint, waehrend eine reine Dreieckskurve
/// an den Spitzen hart wirkt.
pub fn breathing_envelope(phase: f32) -> f32 {
    (1.0 - (phase * std::f32::consts::TAU).cos()) * 0.5
}

/// Deterministischer Zufallswert zwischen 0.0 und 1.0.
///
/// Effekte wie Funkeln brauchen Zufall, muessen aber bei gleicher Eingabe
/// dasselbe Bild liefern, sonst laesst sich nichts testen und ein Neustart der
/// Anwendung wuerde sichtbar springen. Deshalb ein Streuwert statt eines
/// Zufallszahlengenerators mit eigenem Zustand.
pub fn deterministic_noise(seed: u32, index: u32) -> f32 {
    // Ganzzahliger Streuschritt nach dem Muster von Thomas Wang, ausreichend
    // gleichmaessig fuer Beleuchtungseffekte und ohne Abhaengigkeiten.
    let mut value = seed.wrapping_mul(2_654_435_761).wrapping_add(index.wrapping_mul(40_503));
    value ^= value >> 15;
    value = value.wrapping_mul(2_246_822_519);
    value ^= value >> 13;
    value = value.wrapping_mul(3_266_489_917);
    value ^= value >> 16;
    value as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use urb_core::Direction;

    #[test]
    fn frequency_stays_within_the_limits() {
        assert_eq!(frequency(0.0), SLOWEST_HZ);
        assert_eq!(frequency(1.0), FASTEST_HZ);
        assert_eq!(frequency(5.0), FASTEST_HZ);
        assert_eq!(frequency(-5.0), SLOWEST_HZ);
    }

    #[test]
    fn phase_wraps_around_and_never_reaches_one() {
        let effect = EffectSettings { speed: 1.0, ..Default::default() };
        for step in 0..200 {
            let context = RenderContext::new(step as f32 * 0.37, 10);
            let phase = context.phase(&effect);
            assert!((0.0..1.0).contains(&phase), "Phase {phase} außerhalb des Bereichs");
        }
    }

    #[test]
    fn backward_direction_mirrors_the_phase() {
        let forward = EffectSettings { speed: 1.0, direction: Direction::Forward, ..Default::default() };
        let backward = EffectSettings { speed: 1.0, direction: Direction::Backward, ..Default::default() };
        let context = RenderContext::new(0.25, 10);

        let sum = context.phase(&forward) + context.phase(&backward);
        assert!((sum - 1.0).abs() < 1e-5, "Summe war {sum}");
    }

    #[test]
    fn breathing_starts_dark_and_peaks_in_the_middle() {
        assert!(breathing_envelope(0.0) < 1e-6);
        assert!((breathing_envelope(0.5) - 1.0).abs() < 1e-6);
        assert!(breathing_envelope(1.0) < 1e-6);
    }

    #[test]
    fn noise_is_stable_and_spread_out() {
        assert_eq!(deterministic_noise(7, 3), deterministic_noise(7, 3));
        assert_ne!(deterministic_noise(7, 3), deterministic_noise(7, 4));

        let samples: Vec<f32> = (0..500).map(|index| deterministic_noise(1, index)).collect();
        assert!(samples.iter().all(|value| (0.0..=1.0).contains(value)));

        // Grobe Gleichverteilung: der Mittelwert darf nicht am Rand kleben
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!((0.4..0.6).contains(&mean), "Mittelwert war {mean}");
    }
}
