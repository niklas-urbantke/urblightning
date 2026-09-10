/**
 * Die Effektauswahl.
 *
 * Effekte, die die Firmware des gewaehlten Geraets selbst beherrscht, sind
 * gekennzeichnet. Der Unterschied ist praktisch bedeutsam: solche Effekte
 * laufen weiter, wenn urblightning beendet wird, alle anderen brauchen die
 * laufende Anwendung.
 */

import { EFFECTS } from "../state/store.js";
import { element, toggleClass } from "../util/dom.js";
import { icon } from "../util/icon.js";

/** Symbol je Effektart. */
const SYMBOLS = {
  off: "power",
  static: "circle",
  breathing: "activity",
  color_cycle: "refresh",
  rainbow: "sun",
  wave: "line-chart",
  flash: "zap",
  twinkle: "star",
};

/**
 * @param {object} options - selected, hardwareEffects, onSelect
 */
export function createEffectPicker({ selected, hardwareEffects, onSelect }) {
  return element("section", {
    className: "card card--glass editor__section",
    children: [
      element("div", {
        className: "card__body",
        children: [
          element("h3", { className: "section-label", text: "Effekt" }),
          element("div", {
            className: "effect-grid",
            children: EFFECTS.map((effect) =>
              createOption(effect, selected, hardwareEffects, onSelect),
            ),
          }),
          element("p", {
            className: "help",
            text: "Ein Punkt bedeutet: Das Geraet rechnet den Effekt selbst und behaelt ihn, wenn urblightning beendet wird.",
          }),
        ],
      }),
    ],
  });
}

function createOption(effect, selected, hardwareEffects, onSelect) {
  const isSelected = effect.kind === selected;
  const inFirmware = hardwareEffects.includes(effect.kind);

  const button = element("button", {
    className: "effect",
    attrs: {
      type: "button",
      "aria-pressed": isSelected ? "true" : "false",
      title: inFirmware ? "Laeuft im Geraet" : "Wird von urblightning gerechnet",
    },
    on: { click: () => onSelect(effect.kind) },
    children: [
      icon(SYMBOLS[effect.kind] ?? "circle", { size: "sm" }),
      element("span", { text: effect.label }),
      inFirmware ? element("span", { className: "effect__firmware" }) : null,
    ],
  });

  toggleClass(button, "is-selected", isSelected);
  return button;
}
