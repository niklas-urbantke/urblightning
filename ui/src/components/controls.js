/**
 * Wiederverwendbare Bedienelemente: Schieberegler, Farbfeld, Umschalter.
 */

import { element } from "../util/dom.js";
import { fromHex, toHex } from "../util/color.js";

/**
 * Schieberegler mit Beschriftung und Wertanzeige.
 *
 * Meldet waehrend des Ziehens fortlaufend. Das ist beabsichtigt: Helligkeit und
 * Geschwindigkeit will man beim Einstellen sehen, nicht erst nach dem
 * Loslassen. Die Warteschlange zur Hardware ist kurz gehalten und bremst die
 * Oberflaeche aus, wenn die Hardware nicht hinterherkommt.
 *
 * @param {object} options - label, value (0..1), disabled, onChange
 */
export function createSlider({ label, value, disabled = false, onChange }) {
  const percent = Math.round(value * 100);
  const readout = element("span", { className: "slider__value", text: `${percent} %` });

  const input = element("input", {
    className: "slider__input",
    attrs: {
      type: "range",
      min: "0",
      max: "100",
      step: "1",
      value: String(percent),
      disabled: disabled || null,
    },
    on: {
      input: (event) => {
        const next = Number(event.target.value);
        readout.textContent = `${next} %`;
        onChange(next / 100);
      },
    },
  });

  return element("label", {
    className: disabled ? "slider slider--disabled" : "slider",
    children: [
      element("span", { className: "slider__label", text: label }),
      input,
      readout,
    ],
  });
}

/**
 * Zahlenfeld fuer ganze Zahlen mit Grenzen.
 *
 * @param {object} options - label, value, min, max, onChange
 */
export function createNumberField({ label, value, min, max, onChange }) {
  const input = element("input", {
    className: "number-field__input",
    attrs: {
      type: "number",
      min: String(min),
      max: String(max),
      value: String(value),
    },
    on: {
      // Erst beim Verlassen melden, sonst wuerde jede Zwischenziffer gesendet
      change: (event) => {
        const next = Number.parseInt(event.target.value, 10);
        if (Number.isFinite(next)) {
          const clamped = Math.min(max, Math.max(min, next));
          event.target.value = String(clamped);
          onChange(clamped);
        }
      },
    },
  });

  return element("label", {
    className: "number-field",
    children: [
      element("span", { className: "number-field__label", text: label }),
      input,
      element("span", { className: "number-field__unit", text: `max. ${max}` }),
    ],
  });
}

/**
 * Farbfeld mit Beschriftung.
 *
 * @param {object} options - label, color, onChange
 */
export function createColorField({ label, color, onChange }) {
  const input = element("input", {
    className: "color-field__input",
    attrs: { type: "color", value: toHex(color) },
    on: { input: (event) => onChange(fromHex(event.target.value)) },
  });

  return element("label", {
    className: "color-field",
    children: [
      element("span", { className: "color-field__label", text: label }),
      input,
      element("span", { className: "color-field__value", text: toHex(color) }),
    ],
  });
}

/**
 * Feste Farbauswahl fuer Geraete, deren Firmware nur eine Liste kennt.
 *
 * Statt ein freies Farbfeld anzubieten und die Wahl anschliessend still auf den
 * naechsten Eintrag zu runden, werden die tatsaechlich moeglichen Farben
 * gezeigt. Das erspart die Verwunderung, warum ein gewaehltes Tuerkis als Blau
 * herauskommt.
 *
 * @param {object} options - label, palette, color, onChange
 */
export function createPaletteField({ label, palette, color, onChange }) {
  const selected = nearestIndex(palette, color);

  const swatches = palette.map((entry, index) => {
    const hex = toHex(entry);
    const swatch = element("button", {
      className: index === selected ? "swatch swatch--selected" : "swatch",
      attrs: {
        type: "button",
        title: hex,
        "aria-label": hex,
        "aria-pressed": index === selected ? "true" : "false",
      },
      on: { click: () => onChange(entry) },
    });

    // Die Palette kommt vom Geraet und ist deshalb nicht im Voraus als
    // Stilregel formulierbar. Uebergeben wird nur der reine Farbwert als
    // Variable; wie daraus ein Feld wird, steht vollstaendig im Stylesheet.
    swatch.style.setProperty("--swatch-color", hex);
    return swatch;
  });

  return element("div", {
    className: "palette",
    children: [
      element("span", { className: "palette__label", text: label }),
      element("div", { className: "palette__swatches", children: swatches }),
    ],
  });
}

/** Der Eintrag der Palette, der einer Farbe am naechsten kommt. */
function nearestIndex(palette, color) {
  if (!color) {
    return 0;
  }

  let best = 0;
  let bestDistance = Number.POSITIVE_INFINITY;

  palette.forEach((entry, index) => {
    const distance =
      (entry.r - color.r) ** 2 + (entry.g - color.g) ** 2 + (entry.b - color.b) ** 2;
    if (distance < bestDistance) {
      bestDistance = distance;
      best = index;
    }
  });

  return best;
}

/**
 * Umschalter fuer die Laufrichtung.
 *
 * @param {object} options - value, disabled, onChange
 */
export function createDirectionToggle({ value, disabled = false, onChange }) {
  const options = [
    { value: "forward", label: "Vorwaerts" },
    { value: "backward", label: "Rueckwaerts" },
  ];

  return element("div", {
    className: disabled ? "segmented segmented--disabled" : "segmented",
    children: [
      element("span", { className: "segmented__label", text: "Richtung" }),
      element("div", {
        className: "segmented__options",
        children: options.map((option) =>
          element("button", {
            className:
              option.value === value ? "segmented__option segmented__option--active" : "segmented__option",
            text: option.label,
            attrs: { type: "button", disabled: disabled || null },
            on: { click: () => onChange(option.value) },
          }),
        ),
      }),
    ],
  });
}
