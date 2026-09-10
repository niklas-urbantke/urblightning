/**
 * Die Kopfzeile: Profilauswahl, Speichern, Sammelschalter, Notaus.
 */

import { actions, isSynced } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";

export function createProfileBar() {
  const root = element("header", { className: "profile-bar" });

  function render(state) {
    const active = state.settings?.active_profile ?? "";

    const selector = element("select", {
      className: "profile-bar__select",
      attrs: { "aria-label": "Profil" },
      on: {
        change: (event) => {
          if (event.target.value) {
            actions.loadProfile(event.target.value);
          }
        },
      },
      children: [
        element("option", { text: "Profil waehlen", attrs: { value: "" } }),
        ...state.profileNames.map((name) =>
          element("option", {
            text: name,
            attrs: { value: name, selected: name === active },
          }),
        ),
      ],
    });

    const saveButton = element("button", {
      className: "button",
      text: "Speichern unter",
      attrs: { type: "button" },
      on: { click: () => promptAndSave(active) },
    });

    const deleteButton = element("button", {
      className: "button button--quiet",
      text: "Loeschen",
      attrs: { type: "button", disabled: !active || null },
      on: {
        click: () => {
          if (active && window.confirm(`Profil ${active} wirklich loeschen?`)) {
            actions.deleteProfile(active);
          }
        },
      },
    });

    replaceChildren(
      root,
      element("div", {
        className: "profile-bar__brand",
        children: [
          element("span", { className: "profile-bar__mark" }),
          element("span", { className: "profile-bar__title", text: "urblightning" }),
        ],
      }),
      element("div", {
        className: "profile-bar__profiles",
        children: [selector, saveButton, deleteButton],
      }),
      element("div", {
        className: "profile-bar__actions",
        children: [createSyncToggle(state), createBlackoutButton()],
      }),
    );
  }

  return { root, render };
}

function createSyncToggle(state) {
  const synced = isSynced();
  const anyControllable = state.devices.some((device) => device.capabilities.controllable);

  const input = element("input", {
    className: "switch__input",
    attrs: {
      type: "checkbox",
      id: "sync-toggle",
      checked: synced || null,
      disabled: !anyControllable || null,
    },
    on: { change: (event) => actions.setSynced(event.target.checked) },
  });

  return element("label", {
    className: "switch",
    attrs: { for: "sync-toggle" },
    children: [
      input,
      element("span", { className: "switch__track" }),
      element("span", { className: "switch__label", text: "Alle Geraete gemeinsam" }),
    ],
  });
}

function createBlackoutButton() {
  return element("button", {
    className: "button button--danger",
    text: "Alles aus",
    attrs: { type: "button" },
    on: { click: () => actions.blackout() },
  });
}

function promptAndSave(suggestion) {
  const name = window.prompt("Name des Profils", suggestion || "Neues Profil");
  if (name && name.trim()) {
    actions.saveProfile(name.trim());
  }
}
