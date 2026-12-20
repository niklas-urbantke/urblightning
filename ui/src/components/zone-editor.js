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
import { createDevicePicker } from "./device-picker.js";
import { createSettingsPanel } from "./settings-panel.js";

/** Beschriftung der Farbfelder je Position in der Palette. */
const COLOR_LABELS = ["Farbe", "Zweite Farbe"];

/** Effekte, bei denen sich etwas bewegt und das Tempo eine Rolle spielt. */
const ANIMATED = ["breathing", "color_cycle", "color_breathing", "rainbow", "wave", "flash", "twinkle"];
/** Effekte, die einzelne LEDs unterschiedlich faerben und deshalb eine Richtung haben. */
const SPATIAL = ["rainbow", "rainbow_still", "wave", "twinkle"];

export function createZoneEditor() {
  const root = element("main", { className: "workspace__main" });

  function render(state) {
    if (state.loading) {
      replaceChildren(root, placeholder("search", "Einen Moment", "Geräte werden gesucht."));
      return;
    }
    if (state.view === "settings") {
      replaceChildren(root, ...createSettingsPanel(state));
      return;
    }
    if (state.view === "devices") {
      replaceChildren(root, ...createDevicePicker(state));
      return;
    }

    const synced = isSynced();
    const effect = currentEffect();

    if (!synced && !state.selection) {
      replaceChildren(
        root,
        placeholder(
          "sliders",
          "Nichts ausgewählt",
          "Links eine Zone wählen oder oben alle Geräte gemeinsam schalten.",
        ),
      );
      return;
    }
    if (!effect) {
      replaceChildren(
        root,
        placeholder("sliders", "Nichts eingestellt", "Für diese Zone ist noch nichts hinterlegt."),
      );
      return;
    }

    const device = synced
      ? null
      : state.devices.find((entry) => entry.id === state.selection.device);
    const zone = device?.zones.find((entry) => entry.index === state.selection.zoneIndex);
    // Ein Effekt aus der eigenen Liste des Geraets, falls einer gewaehlt ist
    const deviceEffect =
      effect.device_effect != null
        ? device?.capabilities.device_effects?.find((entry) => entry.id === effect.device_effect)
        : null;

    replaceChildren(
      root,
      createHeading(synced, device, zone),
      device?.note ? createDeviceNote(device.note) : null,
      createEffectPicker({
        selected: effect.kind,
        selectedDeviceEffect: deviceEffect ? deviceEffect.id : null,
        // In der Sammelansicht gibt es kein einzelnes Geraet, dessen Firmware
        // gemeint waere, deshalb bleibt die Kennzeichnung dort leer
        hardwareEffects: device?.capabilities.hardware_effects ?? [],
        deviceEffects: device?.capabilities.device_effects ?? [],
        firmwareOnly: device ? !device.capabilities.direct_mode : false,
        onSelect: (kind) => actions.updateEffect({ kind, device_effect: null }),
        onSelectDeviceEffect: (entry) =>
          actions.updateEffect({ kind: entry.kind, device_effect: entry.id }),
      }),
      createColorSection(effect, device, deviceEffect),
      createSliderSection(effect, deviceEffect),
      zone?.resizable ? createLengthSection(state, device, zone) : null,
      // Einstellungen des Geraets, etwa DPI-Stufen. Stehen unter der
      // Beleuchtung, weil sie seltener gebraucht werden.
      ...createDeviceSettings(device),
      // Geraete, die jede Aenderung ohnehin dauerhaft ablegen, brauchen kein
      // eigenes Sichern
      device?.capabilities.persistent && !device.capabilities.always_persistent
        ? createPersistSection(device)
        : null,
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
  const title = synced ? "Alle Geräte" : `${device?.name ?? ""} · ${zone?.name ?? ""}`;
  const subtitle = synced
    ? "Der Effekt gilt für jede Zone jedes ansteuerbaren Geräts."
    : "Der Effekt gilt nur für diese Zone.";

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

function createColorSection(effect, device, deviceEffect) {
  // Manche Firmware erzeugt bei einem Effekt ihre Farben selbst, obwohl er
  // anderswo Farben verwendet. Dann gibt es nichts auszuwaehlen. Ein Effekt
  // aus der eigenen Liste des Geraets sagt selbst, ob er eine Farbe nimmt.
  const selfColored = device?.capabilities.self_colored_effects?.includes(effect.kind);
  const slots = deviceEffect
    ? Number(deviceEffect.uses_color)
    : selfColored
      ? 0
      : effectMeta(effect.kind).colorSlots;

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
          text: "Dieses Gerät speichert zu einem Firmware-Effekt nur einen Platz aus einer festen Farbliste. Freie Farben gibt es bei Effekten, die urblightning selbst rechnet.",
        })
      : null,
    ...fields,
  ]);
}

function createSliderSection(effect, deviceEffect) {
  const animated = deviceEffect ? deviceEffect.uses_speed : ANIMATED.includes(effect.kind);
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

function createLengthSection(state, device, zone) {
  // Angezeigt wird die gespeicherte Laenge. Die Maschine setzt sie in ihrem
  // eigenen Faden und ist beim Neuladen direkt nach der Eingabe oft noch nicht
  // fertig, dann sprang das Feld auf den alten Wert zurueck.
  const stored = state.profile?.devices?.[device.id]?.zone_led_counts?.[zone.index];

  return section("Streifenlänge", [
    element("p", {
      className: "help",
      text: "Die Hardware kann die Länge nicht messen. Ein zu kleiner Wert lässt das Ende dunkel, ein zu großer lässt den Effekt zu langsam wirken.",
    }),
    createNumberField({
      label: "LEDs am Anschluss",
      value: stored ?? zone.led_count,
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
        text: "Übernimmt die aktuellen Einstellungen in den Speicher des Geräts, sodass sie auch ohne urblightning gelten. Nur sparsam verwenden: der Speicher hält eine begrenzte Zahl von Schreibvorgängen aus.",
      }),
      element("div", {
        className: "editor__actions",
        children: [
          element("button", {
            className: "btn btn--secondary",
            attrs: { type: "button" },
            on: {
              click: () => {
                if (window.confirm("Einstellungen dauerhaft in das Gerät schreiben?")) {
                  actions.persistDevice(device.id);
                }
              },
            },
            children: [
              icon("save", { size: "sm" }),
              element("span", { text: "In das Gerät schreiben" }),
            ],
          }),
        ],
      }),
    ],
    "editor__section--muted",
  );
}
