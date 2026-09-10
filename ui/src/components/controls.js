/**
 * Wiederverwendbare Bedienelemente.
 *
 * Die Gestaltung kommt vollstaendig aus dem Baukasten. Hier steht nur, welche
 * Klassen ein Element traegt und wie es meldet.
 */

import { element } from "../util/dom.js";
import { fromHex, toHex } from "../util/color.js";

/**
 * Eine Zeile aus Beschriftung, Bedienelement und Wertanzeige.
 *
 * Die gemeinsame Bauform haelt die Beschriftungen aller Zeilen buendig, was
 * bei untereinanderstehenden Reglern deutlich ruhiger wirkt als jede Zeile mit
 * eigener Breite.
 */
function controlRow({ label, control, readout = null, disabled = false, grouped = false }) {
  // Ein umschliessendes label leitet jeden Klick an sein erstes Bedienelement
  // weiter. Bei einer Gruppe aus mehreren Schaltflaechen waere damit immer die
  // erste gemeint, deshalb bekommen solche Zeilen eine neutrale Huelle.
  const tagName = grouped ? "div" : "label";

  return element(tagName, {
    className: disabled ? "control-row is-disabled" : "control-row",
    children: [
      element("span", { className: "control-row__label", text: label }),
      control,
      readout,
    ],
  });
}

/**
 * Schieberegler mit Wertanzeige.
 *
 * Meldet waehrend des Ziehens fortlaufend. Das ist beabsichtigt: Helligkeit
 * und Geschwindigkeit will man beim Einstellen sehen, nicht erst nach dem
 * Loslassen. Die Warteschlange zur Hardware ist kurz gehalten und bremst die
 * Oberflaeche aus, wenn die Hardware nicht hinterherkommt.
 *
 * @param {object} options - label, value (0 bis 1), disabled, onChange
 */
export function createSlider({ label, value, disabled = false, onChange }) {
  const percent = Math.round(value * 100);
  const readout = element("span", { className: "control-row__value", text: `${percent} %` });

  const input = element("input", {
    className: "range",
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

  return controlRow({ label, control: input, readout, disabled });
}

/**
 * Zahlenfeld fuer ganze Zahlen mit Grenzen.
 *
 * @param {object} options - label, value, min, max, onChange
 */
export function createNumberField({ label, value, min, max, onChange }) {
  const input = element("input", {
    className: "input",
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

  return controlRow({
    label,
    control: input,
    readout: element("span", { className: "control-row__value", text: `max ${max}` }),
  });
}

/**
 * Farbfeld mit Anzeige des Wertes.
 *
 * @param {object} options - label, color, onChange
 */
export function createColorField({ label, color, onChange }) {
  const hex = toHex(color);
  const readout = element("span", { className: "control-row__value", text: hex });

  const input = element("input", {
    className: "color-input",
    attrs: { type: "color", value: hex },
    on: {
      input: (event) => {
        readout.textContent = event.target.value;
        onChange(fromHex(event.target.value));
      },
    },
  });

  return controlRow({ label, control: input, readout });
}

/**
 * Feste Farbauswahl fuer Geraete, deren Firmware nur eine Liste kennt.
 *
 * Statt ein freies Farbfeld anzubieten und die Wahl anschliessend still auf
 * den naechsten Eintrag zu runden, werden die tatsaechlich moeglichen Farben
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
      className: index === selected ? "swatch is-selected" : "swatch",
      attrs: {
        type: "button",
        title: hex,
        "aria-label": hex,
        "aria-pressed": index === selected ? "true" : "false",
      },
      on: { click: () => onChange(entry) },
    });

    // Die Palette kommt vom Geraet und ist deshalb nicht im Voraus als
    // Stilregel formulierbar. Uebergeben wird nur der reine Farbwert, die
    // gesamte Gestaltung steht im Stylesheet.
    swatch.style.setProperty("--swatch-color", hex);
    return swatch;
  });

  return controlRow({
    label,
    control: element("div", { className: "swatches", children: swatches }),
    grouped: true,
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

  const group = element("div", {
    className: "segmented",
    attrs: { role: "group", "aria-label": "Laufrichtung" },
    children: options.map((option) => {
      const active = option.value === value;
      return element("button", {
        className: active ? "segmented__item is-selected" : "segmented__item",
        text: option.label,
        attrs: {
          type: "button",
          "aria-pressed": active ? "true" : "false",
          disabled: disabled || null,
        },
        on: { click: () => onChange(option.value) },
      });
    }),
  });

  return controlRow({ label: "Richtung", control: group, disabled, grouped: true });
}
