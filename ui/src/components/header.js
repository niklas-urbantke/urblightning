/**
 * Die Kopfzeile: Profilauswahl, Speichern, Sammelschalter, Notaus, Theme,
 * Einstellungen.
 */

import { actions, isSynced, updateAvailable } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";
import { icon } from "../util/icon.js";

export function createHeader() {
  const root = element("header", { className: "app-header glass" });

  function render(state) {
    const active = state.settings?.active_profile ?? "";

    replaceChildren(
      root,
      createBrand(),
      createProfileGroup(state, active),
      createActionGroup(state),
    );
  }

  return { root, render };
}

function createBrand() {
  return element("div", {
    className: "app-header__brand",
    children: [
      element("span", {
        className: "icon-tile icon-tile--azure icon-tile--sm",
        children: [icon("urbl-bulb")],
      }),
      element("h1", { className: "app-header__title", text: "urblightning" }),
    ],
  });
}

function createProfileGroup(state, active) {
  const selector = element("select", {
    className: "select app-header__select",
    attrs: { "aria-label": "Profil" },
    on: {
      change: (event) => {
        if (event.target.value) {
          actions.loadProfile(event.target.value);
        }
      },
    },
    children: [
      element("option", { text: "Profil wählen", attrs: { value: "" } }),
      ...state.profileNames.map((name) =>
        element("option", {
          text: name,
          attrs: { value: name, selected: name === active },
        }),
      ),
    ],
  });

  const save = element("button", {
    className: "btn btn--secondary",
    attrs: { type: "button" },
    on: { click: () => promptAndSave(active) },
    children: [icon("save", { size: "sm" }), element("span", { text: "Speichern" })],
  });

  const remove = element("button", {
    className: "btn btn--ghost btn--icon",
    attrs: {
      type: "button",
      disabled: !active || null,
      title: active ? `Profil ${active} löschen` : "Kein Profil gewählt",
      "aria-label": "Profil löschen",
    },
    on: {
      click: () => {
        if (active && window.confirm(`Profil ${active} wirklich löschen?`)) {
          actions.deleteProfile(active);
        }
      },
    },
    children: [icon("trash", { size: "sm" })],
  });

  return element("div", {
    className: "app-header__group",
    children: [selector, save, remove],
  });
}

function createActionGroup(state) {
  return element("div", {
    className: "app-header__group app-header__group--end",
    children: [
      createSyncSwitch(state),
      createBlackoutButton(state),
      createThemeToggle(),
      createSettingsButton(state),
    ],
  });
}

function createSyncSwitch(state) {
  const anyControllable = state.devices.some((device) => device.capabilities.controllable);

  const input = element("input", {
    attrs: {
      type: "checkbox",
      checked: isSynced() || null,
      disabled: !anyControllable || null,
    },
    on: { change: (event) => actions.setSynced(event.target.checked) },
  });

  return element("label", {
    className: "switch",
    children: [
      input,
      element("span", { className: "switch__track" }),
      element("span", { text: "Alle gemeinsam" }),
    ],
  });
}

function createSettingsButton(state) {
  const open = state.view === "settings";
  // Eine verfuegbare Aktualisierung zeigt sich am Zahnrad, dort steht sie
  const pending = updateAvailable() && !state.update.running;
  const title = open ? "Zurück zum Editor" : pending ? "Einstellungen: Aktualisierung verfügbar" : "Einstellungen";
  return element("button", {
    className: open ? "btn btn--glass is-active" : "btn btn--glass",
    attrs: {
      type: "button",
      title,
      "aria-label": title,
      "aria-pressed": open ? "true" : "false",
    },
    on: { click: () => (open ? actions.closeSettings() : actions.openSettings()) },
    children: [
      icon("settings", { size: "sm" }),
      pending ? element("span", { className: "badge badge--accent", text: "Neu" }) : null,
    ],
  });
}

/**
 * Schaltet alles aus und mit dem naechsten Klick wieder an. Aus ist es, wenn
 * der Sammeleffekt „Aus“ gilt, die Effekte der Zonen bleiben dabei erhalten.
 */
function createBlackoutButton(state) {
  const off = state.profile?.global_effect?.kind === "off";
  return element("button", {
    className: off ? "btn btn--glass" : "btn btn--danger",
    attrs: {
      type: "button",
      title: off ? "Vorherige Beleuchtung wiederherstellen" : "Beleuchtung aller Geräte ausschalten",
      "aria-pressed": off ? "true" : "false",
    },
    on: { click: () => actions.blackout() },
    children: [icon("power", { size: "sm" }), element("span", { text: off ? "Alles an" : "Alles aus" })],
  });
}

/**
 * Der Umschalter fuer Hell und Dunkel.
 *
 * Den Klick behandelt das Theme-Skript ueber das Kennzeichen am Element, die
 * Beschriftung wird hier gesetzt. Das Skript kann sie nicht allein setzen: es
 * laeuft einmal beim Start, die Kopfzeile entsteht aber erst danach und wird
 * bei jeder Zustandsaenderung neu aufgebaut.
 *
 * Gezeigt wird, wohin der Klick fuehrt, nicht wo man gerade steht.
 */
function createThemeToggle() {
  const dark = document.documentElement.getAttribute("data-theme") === "dark";
  const title = dark ? "Zu hellem Design wechseln" : "Zu dunklem Design wechseln";

  return element("button", {
    className: "btn btn--glass",
    attrs: {
      type: "button",
      "data-theme-toggle": "",
      title,
      "aria-label": title,
    },
    children: [
      icon(dark ? "sun" : "moon", { size: "sm" }),
      element("span", { text: dark ? "Hell" : "Dunkel" }),
    ],
  });
}

function promptAndSave(suggestion) {
  const name = window.prompt("Name des Profils", suggestion || "Neues Profil");
  if (name && name.trim()) {
    actions.saveProfile(name.trim());
  }
}
