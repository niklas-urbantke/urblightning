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
  color_breathing: "heart",
  rainbow: "sun",
  wave: "line-chart",
  flash: "zap",
  twinkle: "star",
};

/**
 * Geraete ohne Direktmodus koennen nur, was ihre Firmware kennt. Alles andere
 * wuerde der Planer stillschweigend durch einen Ersatz austauschen, die
 * Auswahl saehe dann anders aus als das Geraet. Solche Effekte werden deshalb
 * gar nicht erst angeboten. In der Sammelansicht gilt die Einschraenkung nicht.
 *
 * Bringt das Geraet eine eigene Effektliste mit, stehen statt der
 * allgemeinen Effekte deren Kacheln da. Die allgemeinen sind darin ohnehin
 * enthalten, doppelte Kacheln waeren nur verwirrend. Ist ein Effekt nur
 * allgemein gesetzt, etwa ueber den Schalter fuer alle Geraete, ist die
 * Hauptkachel dieses Effekts markiert.
 *
 * @param {object} options - selected, selectedDeviceEffect, hardwareEffects,
 *   deviceEffects, firmwareOnly, onSelect, onSelectDeviceEffect
 */
export function createEffectPicker({
  selected,
  selectedDeviceEffect = null,
  hardwareEffects,
  deviceEffects = [],
  firmwareOnly = false,
  onSelect,
  onSelectDeviceEffect,
}) {
  const offered = firmwareOnly
    ? EFFECTS.filter((effect) => hardwareEffects.includes(effect.kind))
    : EFFECTS;
  const tiles =
    deviceEffects.length > 0
      ? deviceEffects.map((entry) =>
          createDeviceOption(entry, isDeviceEffectSelected(entry, selected, selectedDeviceEffect), onSelectDeviceEffect),
        )
      : offered.map((effect) => createOption(effect, selected, hardwareEffects, onSelect));

  return element("section", {
    className: "card card--glass editor__section",
    children: [
      element("div", {
        className: "card__body",
        children: [
          element("h3", { className: "section-label", text: "Effekt" }),
          element("div", {
            className: "effect-grid",
            children: tiles,
          }),
          element("p", {
            className: "help",
            text: "Ein Punkt bedeutet: Das Gerät rechnet den Effekt selbst und behält ihn, wenn urblightning beendet wird.",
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
      title: inFirmware ? "Läuft im Gerät" : "Wird von urblightning gerechnet",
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

function isDeviceEffectSelected(entry, selectedKind, selectedId) {
  if (selectedId !== null) {
    return entry.id === selectedId;
  }
  return entry.primary && entry.kind === selectedKind;
}

/** Eine Kachel aus der eigenen Effektliste. Alle rechnet die Firmware. */
function createDeviceOption(entry, isSelected, onSelectDeviceEffect) {
  const button = element("button", {
    className: "effect",
    attrs: {
      type: "button",
      "aria-pressed": isSelected ? "true" : "false",
      title: "Läuft im Gerät",
    },
    on: { click: () => onSelectDeviceEffect(entry) },
    children: [
      icon(SYMBOLS[entry.kind] ?? "circle", { size: "sm" }),
      element("span", { text: entry.label }),
      element("span", { className: "effect__firmware" }),
    ],
  });

  toggleClass(button, "is-selected", isSelected);
  return button;
}
