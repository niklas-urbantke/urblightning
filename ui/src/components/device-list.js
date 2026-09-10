/**
 * Die Geraeteliste mit ihren Zonen.
 *
 * Nicht ansteuerbare Geraete stehen bewusst mit in der Liste, abgesetzt und mit
 * Begruendung. Ein Geraet, das gar nicht auftaucht, sieht aus wie ein Fehler
 * der Erkennung und schickt die Suche in die falsche Richtung.
 */

import { getState, selectZone } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";

/** Kurzzeichen je Geraeteklasse, damit die Liste ohne Bilddateien auskommt. */
const KIND_SYMBOLS = {
  motherboard: "MB",
  keyboard: "KB",
  mouse: "MS",
  memory: "RAM",
  graphics_card: "GPU",
  cooler: "FAN",
  led_strip: "LED",
  other: "?",
};

export function createDeviceList() {
  const root = element("aside", { className: "device-list" });

  function render(state) {
    if (state.loading) {
      replaceChildren(root, element("p", { className: "device-list__hint", text: "Suche Geraete" }));
      return;
    }

    if (state.devices.length === 0) {
      replaceChildren(root, createEmptyHint());
      return;
    }

    replaceChildren(
      root,
      element("h2", { className: "device-list__heading", text: "Geraete" }),
      ...state.devices.map((device) => createDeviceCard(device, state)),
    );
  }

  return { root, render };
}

function createEmptyHint() {
  return element("div", {
    className: "device-list__empty",
    children: [
      element("p", { text: "Kein Geraet gefunden." }),
      element("p", {
        className: "device-list__hint",
        text: "Fehlen die Berechtigungen, hilft einmalig: sudo packaging/udev/install.sh",
      }),
    ],
  });
}

function createDeviceCard(device, state) {
  const controllable = device.capabilities.controllable;
  const failure = state.failures.find((entry) => entry.device === device.id);

  const zones = controllable
    ? device.zones.map((zone) => createZoneButton(device, zone, state))
    : [];

  return element("section", {
    className: controllable ? "device" : "device device--inactive",
    children: [
      element("div", {
        className: "device__header",
        children: [
          element("span", {
            className: "device__symbol",
            text: KIND_SYMBOLS[device.kind] ?? KIND_SYMBOLS.other,
          }),
          element("div", {
            className: "device__naming",
            children: [
              element("span", { className: "device__name", text: device.name }),
              element("span", { className: "device__vendor", text: device.vendor }),
            ],
          }),
        ],
      }),
      device.note ? element("p", { className: "device__note", text: device.note }) : null,
      failure ? element("p", { className: "device__failure", text: failure.message }) : null,
      zones.length > 0 ? element("ul", { className: "device__zones", children: zones }) : null,
      controllable && device.capabilities.persistent ? createPersistHint() : null,
    ],
  });
}

function createZoneButton(device, zone, state) {
  const selected =
    state.selection?.device === device.id && state.selection?.zoneIndex === zone.index;

  const description = zone.resizable
    ? `${zone.led_count} LED, Laenge einstellbar`
    : `${zone.led_count} LED`;

  return element("li", {
    children: [
      element("button", {
        className: selected ? "zone zone--selected" : "zone",
        attrs: { type: "button" },
        on: { click: () => selectZone(device.id, zone.index) },
        children: [
          element("span", { className: "zone__name", text: zone.name }),
          element("span", { className: "zone__meta", text: description }),
        ],
      }),
    ],
  });
}

function createPersistHint() {
  return element("p", {
    className: "device__hint",
    text: "Effekte gelten sofort, aber fluechtig. Dauerhaft speichern geht im Editor rechts.",
  });
}

/** Das gerade gewaehlte Geraet, oder null. */
export function selectedDevice() {
  const state = getState();
  if (!state.selection) {
    return null;
  }
  return state.devices.find((device) => device.id === state.selection.device) ?? null;
}
