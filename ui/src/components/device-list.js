/**
 * Die Geraeteliste mit ihren Zonen.
 *
 * Nicht ansteuerbare Geraete stehen bewusst mit in der Liste, abgesetzt und mit
 * Begruendung. Ein Geraet, das gar nicht auftaucht, sieht aus wie ein Fehler
 * der Erkennung und schickt die Suche in die falsche Richtung.
 */

import { actions, selectZone } from "../state/store.js";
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

    const invitation = state.catalog.chosen ? null : createInvitation();

    if (state.devices.length === 0) {
      replaceChildren(root, invitation ?? createEmptyState(state));
      return;
    }

    replaceChildren(
      root,
      element("h2", { className: "section-label", text: "Geräte" }),
      invitation,
      ...state.devices.map((device) => createDeviceCard(device, state)),
      createPickerLink(),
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

function createEmptyState(state) {
  const selected = state.catalog.models.filter((entry) => entry.selected).length;
  const reason =
    selected === 0
      ? "Es ist kein Gerät ausgewählt."
      : "Das Ausgewählte steckt nicht, oder es fehlen die Berechtigungen: sudo packaging/udev/install.sh";

  return element("div", {
    className: "empty",
    children: [
      element("span", { className: "empty__icon", children: [icon("search", { size: "lg" })] }),
      element("p", { className: "empty__title", text: "Kein Gerät gefunden" }),
      element("p", { text: reason }),
      createPickerLink(),
    ],
  });
}

/**
 * Die Bitte, einmal auszuwaehlen.
 *
 * Steht nur, solange niemand ausgewaehlt hat. Bis dahin wird wie frueher
 * alles angesteuert, was gefunden wird, deshalb ist es ein Hinweis und keine
 * Sperre.
 */
function createInvitation() {
  return element("section", {
    className: "card card--glass device",
    children: [
      element("div", {
        className: "card__body stack",
        children: [
          element("p", { className: "empty__title", text: "Welche Geräte hast du?" }),
          element("p", {
            className: "help",
            text:
              "Derzeit wird alles angesteuert, was gefunden wird. Mit einer Auswahl bleibt " +
              "alles Übrige unberührt.",
          }),
          element("button", {
            className: "btn btn--primary",
            attrs: { type: "button" },
            on: { click: () => actions.openDevicePicker() },
            children: [icon("sliders", { size: "sm" }), element("span", { text: "Auswählen" })],
          }),
        ],
      }),
    ],
  });
}

function createPickerLink() {
  return element("button", {
    className: "btn btn--ghost",
    attrs: { type: "button" },
    on: { click: () => actions.openDevicePicker() },
    children: [icon("sliders", { size: "sm" }), element("span", { text: "Meine Geräte" })],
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
