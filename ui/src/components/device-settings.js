/**
 * Einstellungen eines Geraets jenseits der Beleuchtung.
 *
 * Bewusst ohne Kenntnis einzelner Geraete: der Treiber sagt, welche Werte es
 * gibt und in welchen Grenzen, hier entstehen daraus Bedienelemente. Ein neues
 * Geraet mit eigenen Einstellungen braucht an dieser Datei nichts geaendert.
 */

import { actions } from "../state/store.js";
import { element } from "../util/dom.js";

/**
 * Baut die Abschnitte fuer alle Einstellungen eines Geraets.
 *
 * @param {object} device - Geraetebeschreibung aus der Anwendung
 * @returns {HTMLElement[]} ein Abschnitt je Gruppe, leer wenn es nichts gibt
 */
export function createDeviceSettings(device) {
  const settings = device?.settings ?? [];
  if (settings.length === 0) {
    return [];
  }

  // Nach Gruppe buendeln, Reihenfolge des Treibers beibehalten
  const groups = new Map();
  for (const setting of settings) {
    const name = setting.group ?? "Geraet";
    if (!groups.has(name)) {
      groups.set(name, []);
    }
    groups.get(name).push(setting);
  }

  return [...groups].map(([name, entries]) => createGroup(device, name, entries));
}

function createGroup(device, name, entries) {
  return element("section", {
    className: "card card--glass editor__section",
    children: [
      element("div", {
        className: "card__body",
        children: [
          element("h3", { className: "section-label", text: name }),
          ...entries.map((setting) => createControl(device, setting)),
        ],
      }),
    ],
  });
}

function createControl(device, setting) {
  const control =
    setting.kind.type === "choice"
      ? createChoice(device, setting)
      : setting.kind.type === "toggle"
        ? createToggle(device, setting)
        : createNumber(device, setting);

  const row = element("label", {
    className: "control-row",
    children: [
      element("span", { className: "control-row__label", text: setting.label }),
      control,
      element("span", {
        className: "control-row__value",
        text: setting.kind.unit ?? "",
      }),
    ],
  });

  if (!setting.description) {
    return row;
  }

  return element("div", {
    children: [row, element("p", { className: "help", text: setting.description })],
  });
}

function createNumber(device, setting) {
  const { min, max, step } = setting.kind;

  return element("input", {
    className: "input",
    attrs: {
      type: "number",
      min: String(min),
      max: String(max),
      step: String(step),
      value: String(setting.value),
    },
    on: {
      // Erst beim Verlassen melden. Bei diesem Geraet ist jede Aenderung ein
      // Schreibvorgang im Dauerspeicher, da waere jede Zwischenziffer eine zu viel.
      change: (event) => {
        const next = Number.parseInt(event.target.value, 10);
        if (Number.isFinite(next)) {
          actions.setDeviceSetting(device.id, setting.key, next);
        }
      },
    },
  });
}

function createChoice(device, setting) {
  return element("select", {
    className: "select",
    on: {
      change: (event) => actions.setDeviceSetting(device.id, setting.key, Number(event.target.value)),
    },
    children: setting.kind.options.map((option) =>
      element("option", {
        text: option.label,
        attrs: { value: String(option.value), selected: option.value === setting.value },
      }),
    ),
  });
}

function createToggle(device, setting) {
  return element("input", {
    attrs: { type: "checkbox", checked: setting.value !== 0 || null },
    on: {
      change: (event) =>
        actions.setDeviceSetting(device.id, setting.key, event.target.checked ? 1 : 0),
    },
  });
}
