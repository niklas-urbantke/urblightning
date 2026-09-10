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
import { icon } from "../util/icon.js";
import {
  createColorField,
  createDirectionToggle,
  createNumberField,
  createPaletteField,
  createSlider,
} from "./controls.js";
import { createDeviceSettings } from "./device-settings.js";
import { createEffectPicker } from "./effect-picker.js";

/** Beschriftung der Farbfelder je Position in der Palette. */
const COLOR_LABELS = ["Farbe", "Zweite Farbe"];

/** Effekte, bei denen sich etwas bewegt und das Tempo eine Rolle spielt. */
const ANIMATED = ["breathing", "color_cycle", "rainbow", "wave", "flash", "twinkle"];
/** Effekte, die einzelne LEDs unterschiedlich faerben und deshalb eine Richtung haben. */
const SPATIAL = ["rainbow", "wave", "twinkle"];

export function createZoneEditor() {
  const root = element("main", { className: "workspace__main" });

  function render(state) {
    if (state.loading) {
      replaceChildren(root, placeholder("search", "Einen Moment", "Geraete werden gesucht."));
      return;
    }

    const synced = isSynced();
    const effect = currentEffect();

    if (!synced && !state.selection) {
      replaceChildren(
        root,
        placeholder(
          "sliders",
          "Nichts ausgewaehlt",
          "Links eine Zone waehlen oder oben alle Geraete gemeinsam schalten.",
        ),
      );
      return;
    }
    if (!effect) {
      replaceChildren(
        root,
        placeholder("sliders", "Nichts eingestellt", "Fuer diese Zone ist noch nichts hinterlegt."),
      );
      return;
    }

    const device = synced
      ? null
      : state.devices.find((entry) => entry.id === state.selection.device);
    const zone = device?.zones.find((entry) => entry.index === state.selection.zoneIndex);

    replaceChildren(
      root,
      createHeading(synced, device, zone),
      device?.note ? createDeviceNote(device.note) : null,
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
      // Einstellungen des Geraets, etwa DPI-Stufen. Stehen unter der
      // Beleuchtung, weil sie seltener gebraucht werden.
      ...createDeviceSettings(device),
      device?.capabilities.persistent ? createPersistSection(device) : null,
    );
  }

  return { root, render };
}

function placeholder(symbol, title, text) {
  return element("div", {
    className: "empty",
    children: [
      element("span", { className: "empty__icon", children: [icon(symbol, { size: "lg" })] }),
      element("p", { className: "empty__title", text: title }),
      element("p", { text }),
    ],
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

/**
 * Eigenheiten des gewaehlten Geraets.
 *
 * Steht ueber den Reglern, weil es erklaert, warum manche davon anders wirken
 * als erwartet. In der Geraeteliste stuende derselbe Text im Weg.
 */
function createDeviceNote(text) {
  return element("div", {
    className: "alert alert--info editor__section",
    children: [
      element("span", { className: "alert__icon", children: [icon("info")] }),
      element("div", { children: [element("p", { text })] }),
    ],
  });
}

/** Ein Abschnitt als Karte mit Ueberschrift. */
function section(heading, children, variant = "") {
  return element("section", {
    className: `card card--glass editor__section ${variant}`.trim(),
    children: [
      element("div", {
        className: "card__body",
        children: [element("h3", { className: "section-label", text: heading }), ...children],
      }),
    ],
  });
}

function createColorSection(effect, device) {
  const slots = effectMeta(effect.kind).colorSlots;

  if (slots === 0) {
    return section("Farben", [
      element("p", {
        className: "help",
        text: "Dieser Effekt erzeugt seine Farben selbst und verwendet die Auswahl nicht.",
      }),
    ]);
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

  return section("Farben", [
    restricted
      ? element("p", {
          className: "help",
          text: "Dieses Geraet speichert zu einem Firmware-Effekt nur einen Platz aus einer festen Farbliste. Freie Farben gibt es bei Effekten, die urblightning selbst rechnet.",
        })
      : null,
    ...fields,
  ]);
}

function createSliderSection(effect) {
  const animated = ANIMATED.includes(effect.kind);
  const spatial = SPATIAL.includes(effect.kind);

  return section("Regler", [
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
  ]);
}

function createLengthSection(device, zone) {
  return section("Streifenlaenge", [
    element("p", {
      className: "help",
      text: "Die Hardware kann die Laenge nicht messen. Ein zu kleiner Wert laesst das Ende dunkel, ein zu grosser laesst den Effekt zu langsam wirken.",
    }),
    createNumberField({
      label: "LEDs am Anschluss",
      value: zone.led_count,
      min: 0,
      max: 240,
      onChange: (ledCount) => actions.setZoneLedCount(device.id, zone.index, ledCount),
    }),
  ]);
}

function createPersistSection(device) {
  return section(
    "Dauerhaft speichern",
    [
      element("p", {
        className: "help",
        text: "Uebernimmt die aktuellen Einstellungen in den Speicher des Geraets, sodass sie auch ohne urblightning gelten. Nur sparsam verwenden: der Speicher haelt eine begrenzte Zahl von Schreibvorgaengen aus.",
      }),
      element("button", {
        className: "btn btn--secondary",
        attrs: { type: "button" },
        on: {
          click: () => {
            if (window.confirm("Einstellungen dauerhaft in das Geraet schreiben?")) {
              actions.persistDevice(device.id);
            }
          },
        },
        children: [
          icon("save", { size: "sm" }),
          element("span", { text: "In das Geraet schreiben" }),
        ],
      }),
    ],
    "editor__section--muted",
  );
}
