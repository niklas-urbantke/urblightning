/**
 * Die Auswahl der eigenen Geraete.
 *
 * urblightning steuert nur an, was hier angekreuzt ist. Die Erkennung schlaegt
 * nur noch vor: sie markiert, was gerade gefunden wurde, entscheidet aber
 * nicht mehr. Das macht die Anwendung von der Hardware unabhaengig, auf der
 * sie entstanden ist, und verhindert, dass ein fremdes Geraet ungefragt
 * Befehle bekommt.
 *
 * Steht im rechten Bereich anstelle des Editors, wie die Einstellungen.
 */

import { actions } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";
import { icon } from "../util/icon.js";

/** Symbol und Farbton je Geraeteklasse, wie in der Geraeteliste. */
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

export function createDevicePicker(state) {
  // Die Haken leben nur in dieser Ansicht. Geschrieben wird erst beim
  // Uebernehmen, denn jede Aenderung sucht die Geraete neu, und das dauert.
  const chosen = new Set(
    state.catalog.models.filter((entry) => entry.selected).map((entry) => entry.key),
  );

  const list = element("div", { className: "stack" });
  const summary = element("p", { className: "help" });

  function draw() {
    replaceChildren(list, ...createGroups(state, chosen, toggle));
    summary.textContent = describe(chosen.size, state.catalog.models.length);
  }

  function toggle(key, on) {
    if (on) {
      chosen.add(key);
    } else {
      chosen.delete(key);
    }
    draw();
  }

  draw();

  return [
    createHeading(state),
    element("section", {
      className: "card card--glass editor__section",
      children: [
        element("div", {
          className: "card__body stack",
          children: [
            element("h3", { className: "section-label", text: "Welche Geräte hast du?" }),
            element("p", {
              className: "help",
              text:
                "Angesteuert wird nur, was hier angekreuzt ist. Was urblightning gerade findet, " +
                "ist markiert. Ein Gerät, das noch nicht angesteckt ist, lässt sich trotzdem " +
                "vormerken.",
            }),
            list,
            summary,
          ],
        }),
      ],
    }),
    createActions(state, chosen),
  ];
}

/** Die Modelle nach Hersteller gruppiert, damit die Liste lesbar bleibt. */
function createGroups(state, chosen, toggle) {
  const groups = new Map();
  for (const entry of state.catalog.models) {
    if (!groups.has(entry.vendor)) {
      groups.set(entry.vendor, []);
    }
    groups.get(entry.vendor).push(entry);
  }

  return [...groups].map(([vendor, models]) =>
    element("div", {
      className: "picker__group",
      children: [
        element("p", { className: "picker__vendor", text: vendor }),
        element("ul", {
          className: "picker__list",
          children: models.map((model) => createModelItem(model, chosen, toggle)),
        }),
      ],
    }),
  );
}

function createModelItem(model, chosen, toggle) {
  const appearance = KINDS[model.kind] ?? KINDS.other;
  const ticked = chosen.has(model.key);

  return element("li", {
    className: "picker__item",
    children: [
      element("label", {
        className: "picker__choice",
        children: [
          element("input", {
            attrs: { type: "checkbox", checked: ticked || null },
            on: { change: (event) => toggle(model.key, event.target.checked) },
          }),
          element("span", {
            className: `icon-tile icon-tile--${appearance.tone} icon-tile--sm`,
            children: [icon(appearance.symbol)],
          }),
          element("span", {
            className: "picker__naming",
            children: [
              element("span", { className: "device__name", text: model.name }),
              element("span", { className: "device__vendor", text: describeUsb(model) }),
            ],
          }),
          createPresence(model),
        ],
      }),
      model.note ? element("p", { className: "help picker__note", text: model.note }) : null,
    ],
  });
}

/** Die USB-Kennungen als Hilfe beim Wiedererkennen in `lsusb`. */
function describeUsb(model) {
  if (!model.usb_ids || model.usb_ids.length === 0) {
    return "ohne USB-Kennung";
  }
  return model.usb_ids
    .map((id) => `${hex(id.vendor_id)}:${hex(id.product_id)}`)
    .join(", ");
}

function hex(value) {
  return value.toString(16).padStart(4, "0");
}

/**
 * Ob das Modell gerade gefunden wurde.
 *
 * Nicht ausgewaehlte Modelle werden gar nicht erst gesucht, deshalb sagt das
 * Fehlen eines Hakens nichts darueber aus, ob das Geraet steckt.
 */
function createPresence(model) {
  if (model.present === null || model.present === undefined) {
    return null;
  }
  if (model.present) {
    return element("span", { className: "badge badge--jade", text: "gefunden" });
  }
  if (model.selected) {
    return element("span", { className: "badge badge--slate", text: "nicht gefunden" });
  }
  return null;
}

function describe(count, total) {
  if (count === 0) {
    return `Nichts ausgewählt. urblightning steuert dann kein Gerät an, von ${total} bekannten.`;
  }
  const devices = count === 1 ? "ein Gerät" : `${count} Geräte`;
  return `Ausgewählt: ${devices} von ${total} bekannten.`;
}

function createActions(state, chosen) {
  return element("div", {
    className: "editor__actions settings__actions",
    children: [
      element("button", {
        className: "btn btn--glass",
        attrs: { type: "button" },
        on: { click: () => actions.closeSettings() },
        children: [element("span", { text: "Verwerfen" })],
      }),
      element("button", {
        className: "btn btn--primary",
        attrs: { type: "button" },
        on: { click: () => actions.setSelectedModels([...chosen]) },
        children: [icon("check", { size: "sm" }), element("span", { text: "Übernehmen" })],
      }),
    ],
  });
}

function createHeading(state) {
  const subtitle = state.catalog.chosen
    ? "Angesteuert wird nur, was hier steht"
    : "Einmal einrichten, danach jederzeit änderbar";

  return element("div", {
    className: "editor__header settings__header",
    children: [
      element("div", {
        children: [
          element("h2", { className: "editor__title", text: "Meine Geräte" }),
          element("p", { className: "editor__subtitle", text: subtitle }),
        ],
      }),
      element("button", {
        className: "btn btn--ghost",
        attrs: { type: "button" },
        on: { click: () => actions.closeSettings() },
        children: [icon("arrow-left", { size: "sm" }), element("span", { text: "Zurück" })],
      }),
    ],
  });
}
