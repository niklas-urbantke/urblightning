/**
 * Die Effektauswahl.
 *
 * Effekte, die die Firmware des gewaehlten Geraets selbst beherrscht, sind
 * gekennzeichnet. Der Unterschied ist praktisch bedeutsam: solche Effekte
 * laufen weiter, wenn urblightning beendet wird, alle anderen brauchen die
 * laufende Anwendung.
 */

import { EFFECTS } from "../state/store.js";
import { element } from "../util/dom.js";

/**
 * @param {object} options - selected, hardwareEffects, onSelect
 */
export function createEffectPicker({ selected, hardwareEffects, onSelect }) {
  return element("div", {
    className: "effect-picker",
    children: [
      element("h3", { className: "editor__heading", text: "Effekt" }),
      element("div", {
        className: "effect-picker__grid",
        children: EFFECTS.map((effect) => createOption(effect, selected, hardwareEffects, onSelect)),
      }),
      element("p", {
        className: "effect-picker__legend",
        text: "Ein Punkt bedeutet: Das Geraet rechnet den Effekt selbst und behaelt ihn, wenn urblightning beendet wird.",
      }),
    ],
  });
}

function createOption(effect, selected, hardwareEffects, onSelect) {
  const isSelected = effect.kind === selected;
  const inFirmware = hardwareEffects.includes(effect.kind);

  return element("button", {
    className: isSelected ? "effect effect--selected" : "effect",
    attrs: {
      type: "button",
      "aria-pressed": isSelected ? "true" : "false",
      title: inFirmware ? "Laeuft im Geraet" : "Wird von urblightning gerechnet",
    },
    on: { click: () => onSelect(effect.kind) },
    children: [
      element("span", { className: "effect__label", text: effect.label }),
      inFirmware ? element("span", { className: "effect__firmware" }) : null,
    ],
  });
}
