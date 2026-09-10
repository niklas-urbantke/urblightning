/**
 * Die Geraeteliste mit ihren Zonen.
 *
 * Nicht ansteuerbare Geraete stehen bewusst mit in der Liste, abgesetzt und mit
 * Begruendung. Ein Geraet, das gar nicht auftaucht, sieht aus wie ein Fehler
 * der Erkennung und schickt die Suche in die falsche Richtung.
 */

import { selectZone } from "../state/store.js";
import { element, replaceChildren, toggleClass } from "../util/dom.js";
import { icon } from "../util/icon.js";

/** Symbol und Farbton je Geraeteklasse. */
const KINDS = {
  motherboard: { symbol: "cpu", tone: "azure" },
  keyboard: { symbol: "urbl-keyboard", tone: "indigo" },
  mouse: { symbol: "urbl-mouse", tone: "jade" },
  memory: { symbol: "server", tone: "amber" },
  graphics_card: { symbol: "video", tone: "rose" },
  cooler: { symbol: "refresh", tone: "slate" },
  led_strip: { symbol: "zap", tone: "amber" },
  other: { symbol: "box", tone: "slate" },
};

export function createDeviceList() {
  const root = element("aside", { className: "workspace__sidebar" });

  function render(state) {
    if (state.loading) {
      replaceChildren(root, createSkeleton());
      return;
    }

    if (state.devices.length === 0) {
      replaceChildren(root, createEmptyState());
      return;
    }

    replaceChildren(
      root,
      element("h2", { className: "section-label", text: "Geraete" }),
      ...state.devices.map((device) => createDeviceCard(device, state)),
    );
  }

  return { root, render };
}

function createSkeleton() {
  return element("div", {
    className: "stack",
    children: [
      element("div", { className: "skeleton skeleton--text" }),
      element("div", { className: "skeleton skeleton--text" }),
      element("div", { className: "skeleton skeleton--text" }),
    ],
  });
}

function createEmptyState() {
  return element("div", {
    className: "empty",
    children: [
      element("span", { className: "empty__icon", children: [icon("search", { size: "lg" })] }),
      element("p", { className: "empty__title", text: "Kein Geraet gefunden" }),
      element("p", {
        text: "Fehlen die Berechtigungen, hilft einmalig: sudo packaging/udev/install.sh",
      }),
    ],
  });
}

function createDeviceCard(device, state) {
  const controllable = device.capabilities.controllable;
  const failure = state.failures.find((entry) => entry.device === device.id);
  const appearance = KINDS[device.kind] ?? KINDS.other;

  const card = element("section", {
    className: "card card--glass device",
    children: [
      element("div", {
        className: "card__body stack",
        children: [
          createDeviceHeader(device, appearance, controllable),
          // Bei ansteuerbaren Geraeten steht der Hinweis im Editor, nicht hier.
          // In der Seitenspalte will man Geraete ueberfliegen, nicht lesen.
          controllable || !device.note
            ? null
            : element("p", { className: "help", text: device.note }),
          failure ? createFailure(failure) : null,
          controllable ? createZoneList(device, state) : null,
        ],
      }),
    ],
  });

  toggleClass(card, "device--inactive", !controllable);
  return card;
}

function createDeviceHeader(device, appearance, controllable) {
  return element("div", {
    className: "device__header",
    children: [
      element("span", {
        className: `icon-tile icon-tile--${appearance.tone} icon-tile--sm`,
        children: [icon(appearance.symbol)],
      }),
      element("div", {
        className: "device__naming",
        children: [
          element("span", { className: "device__name", text: device.name, attrs: { title: device.name } }),
          element("span", { className: "device__vendor", text: device.vendor }),
        ],
      }),
      controllable
        ? null
        : element("span", { className: "badge badge--slate", text: "nur erkannt" }),
    ],
  });
}

function createFailure(failure) {
  return element("p", { className: "help help--error", text: failure.message });
}

function createZoneList(device, state) {
  return element("ul", {
    className: "device__zones",
    children: device.zones.map((zone) => createZoneItem(device, zone, state)),
  });
}

function createZoneItem(device, zone, state) {
  const selected =
    state.selection?.device === device.id && state.selection?.zoneIndex === zone.index;

  const description = zone.resizable
    ? `${zone.led_count} LED, einstellbar`
    : `${zone.led_count} LED`;

  const button = element("button", {
    className: "zone",
    attrs: { type: "button", "aria-pressed": selected ? "true" : "false" },
    on: { click: () => selectZone(device.id, zone.index) },
    children: [
      element("span", { className: "zone__name", text: zone.name }),
      element("span", { className: "zone__meta", text: description }),
    ],
  });

  toggleClass(button, "is-selected", selected);
  return element("li", { children: [button] });
}
