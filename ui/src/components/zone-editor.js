/**
 * Der Editor auf der rechten Seite.
 *
 * Bearbeitet entweder eine einzelne Zone oder, wenn die Sammelansicht aktiv
 * ist, alle Geraete gemeinsam. Beide Faelle nutzen dieselben Bedienelemente,
 * nur die Ueberschrift und der Zielort der Aenderung unterscheiden sich.
 */

import { actions, currentEffect, effectMeta, isSynced } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";
import { withColorAt } from "../util/color.js";
import {
  createColorField,
  createDirectionToggle,
  createNumberField,
  createPaletteField,
  createSlider,
} from "./controls.js";
import { createEffectPicker } from "./effect-picker.js";

/** Beschriftung der Farbfelder je Position in der Palette. */
const COLOR_LABELS = ["Farbe", "Zweite Farbe"];

export function createZoneEditor() {
  const root = element("main", { className: "editor" });

  function render(state) {
    if (state.loading) {
      replaceChildren(root, placeholder("Einen Moment"));
      return;
    }

    const synced = isSynced();
    const effect = currentEffect();

    if (!synced && !state.selection) {
      replaceChildren(root, placeholder("Links eine Zone waehlen oder oben alle Geraete gemeinsam schalten."));
      return;
    }
    if (!effect) {
      replaceChildren(root, placeholder("Fuer diese Zone ist noch nichts eingestellt."));
      return;
    }

    const device = synced ? null : state.devices.find((entry) => entry.id === state.selection.device);
    const zone = device?.zones.find((entry) => entry.index === state.selection.zoneIndex);

    replaceChildren(
      root,
      createHeading(synced, device, zone),
      createEffectPicker({
        selected: effect.kind,
        // In der Sammelansicht gibt es kein einzelnes Geraet, dessen Firmware
        // gemeint waere, deshalb bleibt die Kennzeichnung dort leer
        hardwareEffects: device?.capabilities.hardware_effects ?? [],
        onSelect: (kind) => actions.updateEffect({ kind }),
      }),
      createColorSection(effect, device),
      createSliderSection(effect),
      zone?.resizable ? createLengthSection(device, zone) : null,
      device?.capabilities.persistent ? createPersistSection(device) : null,
    );
  }

  return { root, render };
}

function placeholder(text) {
  return element("div", {
    className: "editor__placeholder",
    children: [element("p", { text })],
  });
}

function createHeading(synced, device, zone) {
  const title = synced ? "Alle Geraete" : `${device?.name ?? ""} · ${zone?.name ?? ""}`;
  const subtitle = synced
    ? "Der Effekt gilt fuer jede Zone jedes ansteuerbaren Geraets."
    : "Der Effekt gilt nur fuer diese Zone.";

  return element("div", {
    className: "editor__header",
    children: [
      element("h2", { className: "editor__title", text: title }),
      element("p", { className: "editor__subtitle", text: subtitle }),
    ],
  });
}

function createColorSection(effect, device) {
  const slots = effectMeta(effect.kind).colorSlots;

  if (slots === 0) {
    return element("section", {
      className: "editor__section",
      children: [
        element("h3", { className: "editor__heading", text: "Farben" }),
        element("p", {
          className: "editor__note",
          text: "Dieser Effekt erzeugt seine Farben selbst und verwendet die Auswahl nicht.",
        }),
      ],
    });
  }

  // Nur wenn der Effekt tatsaechlich in der Firmware laeuft, gilt deren feste
  // Farbauswahl. Im Direktmodus rechnet urblightning und kann jeden Farbwert.
  const palette = device?.capabilities.firmware_palette;
  const runsInFirmware = device?.capabilities.hardware_effects.includes(effect.kind);
  const restricted = Boolean(palette && runsInFirmware);

  const fields = [];
  for (let slot = 0; slot < slots; slot += 1) {
    const label = COLOR_LABELS[slot] ?? `Farbe ${slot + 1}`;
    const color = effect.colors?.[slot] ?? { r: 255, g: 255, b: 255 };
    const onChange = (next) =>
      actions.updateEffect({ colors: withColorAt(effect.colors, slot, next) });

    fields.push(
      restricted
        ? createPaletteField({ label, palette, color, onChange })
        : createColorField({ label, color, onChange }),
    );
  }

  return element("section", {
    className: "editor__section",
    children: [
      element("h3", { className: "editor__heading", text: "Farben" }),
      restricted
        ? element("p", {
            className: "editor__note",
            text: "Dieses Geraet speichert zu einem Firmware-Effekt nur einen Platz aus einer festen Farbliste. Freie Farben gibt es bei Effekten, die urblightning selbst rechnet.",
          })
        : null,
      ...fields,
    ],
  });
}

function createSliderSection(effect) {
  // Bei einem stehenden Effekt bewegt sich nichts, was schneller laufen koennte
  const animated = !["off", "static"].includes(effect.kind);
  const spatial = ["rainbow", "wave", "twinkle"].includes(effect.kind);

  return element("section", {
    className: "editor__section",
    children: [
      element("h3", { className: "editor__heading", text: "Regler" }),
      createSlider({
        label: "Helligkeit",
        value: effect.brightness,
        onChange: (brightness) => actions.updateEffect({ brightness }),
      }),
      createSlider({
        label: "Geschwindigkeit",
        value: effect.speed,
        disabled: !animated,
        onChange: (speed) => actions.updateEffect({ speed }),
      }),
      createDirectionToggle({
        value: effect.direction,
        disabled: !spatial,
        onChange: (direction) => actions.updateEffect({ direction }),
      }),
    ],
  });
}

function createLengthSection(device, zone) {
  return element("section", {
    className: "editor__section",
    children: [
      element("h3", { className: "editor__heading", text: "Streifenlaenge" }),
      element("p", {
        className: "editor__note",
        text: "Die Hardware kann die Laenge nicht messen. Ein zu kleiner Wert laesst das Ende dunkel, ein zu grosser laesst den Effekt zu langsam wirken.",
      }),
      createNumberField({
        label: "LEDs an diesem Anschluss",
        value: zone.led_count,
        min: 0,
        max: 240,
        onChange: (ledCount) => actions.setZoneLedCount(device.id, zone.index, ledCount),
      }),
    ],
  });
}

function createPersistSection(device) {
  return element("section", {
    className: "editor__section editor__section--muted",
    children: [
      element("h3", { className: "editor__heading", text: "Dauerhaft speichern" }),
      element("p", {
        className: "editor__note",
        text: "Uebernimmt die aktuellen Einstellungen in den Speicher des Geraets, sodass sie auch ohne urblightning gelten. Nur sparsam verwenden: der Speicher haelt eine begrenzte Zahl von Schreibvorgaengen aus.",
      }),
      element("button", {
        className: "button button--quiet",
        text: "In das Geraet schreiben",
        attrs: { type: "button" },
        on: {
          click: () => {
            if (window.confirm("Einstellungen dauerhaft in das Geraet schreiben?")) {
              actions.persistDevice(device.id);
            }
          },
        },
      }),
    ],
  });
}
