/**
 * Die Einstellungen der Anwendung: Start mit der Anmeldung, Startprofil,
 * Verhalten des Fensters und Aktualisierung.
 *
 * Steht im rechten Bereich anstelle des Editors. Geoeffnet und geschlossen
 * wird sie ueber das Zahnrad in der Kopfzeile, die Wahl einer Zone links
 * kehrt ebenfalls zum Editor zurueck.
 */

import { actions, updateAvailable } from "../state/store.js";
import { element } from "../util/dom.js";
import { icon } from "../util/icon.js";

export function createSettingsPanel(state) {
  const settings = state.settings ?? {};

  return [
    createHeading(),
    createDeviceSection(state),
    section("Start", [
      settingsRow(
        createSwitch("Mit der Anmeldung starten", state.autostart, (enabled) =>
          actions.setAutostart(enabled),
        ),
        "urblightning startet bei jeder Anmeldung und stellt die Beleuchtung wieder her. " +
          "Dafür wird ein Eintrag unter ~/.config/autostart angelegt.",
      ),
      settingsRow(
        createSwitch("Im Hintergrund starten", settings.start_hidden, (enabled) =>
          actions.saveSettings({ start_hidden: enabled }),
        ),
        "Beim Start mit der Anmeldung erscheint nur das Symbol in der Leiste, kein Fenster. " +
          "Ein Klick auf das Symbol oder ein Start aus dem Menü öffnet es.",
      ),
      settingsRow(
        createStartupProfile(state, settings),
        "Ohne eigenes Startprofil kommt der Zustand zurück, der beim Beenden eingestellt war.",
      ),
    ]),
    section("Fenster", [
      settingsRow(
        createSwitch("Schließen legt die App in die Leiste", settings.minimize_to_tray, (enabled) =>
          actions.saveSettings({ minimize_to_tray: enabled }),
        ),
        "Sonst beendet das Schließen die App. Effekte, die urblightning selbst rechnet, enden dann.",
      ),
    ]),
    createUpdateSection(state, settings),
  ];
}

/**
 * Welche Geraete urblightning ansteuern darf.
 *
 * Die Auswahl selbst steht in einer eigenen Ansicht, hier steht nur der
 * Einstieg und wie viel gerade ausgewaehlt ist.
 */
function createDeviceSection(state) {
  const models = state.catalog?.models ?? [];
  const selected = models.filter((entry) => entry.selected);
  const found = selected.filter((entry) => entry.present).length;

  const summary = state.catalog?.chosen
    ? `${describeCount(selected.length)} ausgewählt, ${found} davon gerade angeschlossen.`
    : "Noch nichts ausgewählt. Derzeit wird alles angesteuert, was gefunden wird.";

  return section("Geräte", [
    element("div", {
      className: "settings__row",
      children: [
        element("p", { text: summary }),
        element("p", {
          className: "help",
          text:
            "urblightning steuert nur an, was in der Auswahl steht. So bleibt ein Gerät " +
            "unberührt, das jemand anders verwaltet.",
        }),
      ],
    }),
    element("div", {
      className: "editor__actions settings__actions",
      children: [
        element("button", {
          className: state.catalog?.chosen ? "btn btn--glass" : "btn btn--primary",
          attrs: { type: "button" },
          on: { click: () => actions.openDevicePicker() },
          children: [icon("sliders", { size: "sm" }), element("span", { text: "Meine Geräte" })],
        }),
      ],
    }),
  ]);
}

function describeCount(count) {
  if (count === 0) return "Kein Gerät";
  if (count === 1) return "Ein Gerät";
  return `${count} Geräte`;
}

/**
 * Aktualisierung aus dem Repository: Branch waehlen, suchen, installieren.
 *
 * Installiert wird nur auf Klick. Das dauert einige Minuten und startet die
 * Anwendung neu.
 */
function createUpdateSection(state, settings) {
  const update = state.update;
  const status = update.status;
  const busy = update.running || update.checking;

  const rows = [
    settingsRow(
      createSwitch("Regelmäßig nach Aktualisierungen suchen", settings.check_for_updates, (enabled) =>
        actions.saveSettings({ check_for_updates: enabled }),
      ),
      "Eine Minute nach dem Start und danach alle sechs Stunden. Installiert wird nur auf Klick.",
    ),
  ];

  if (status) {
    rows.push(settingsRow(createBranchSelect(status, busy), `Repository: ${status.source}`));
  }

  rows.push(element("div", { className: "settings__row", children: describeUpdate(update) }));

  rows.push(
    element("div", {
      className: "editor__actions settings__actions",
      children: [
        element("button", {
          className: "btn btn--glass",
          attrs: { type: "button", disabled: busy || null },
          on: { click: () => actions.checkForUpdate() },
          children: [icon("refresh", { size: "sm" }), element("span", { text: "Jetzt suchen" })],
        }),
        element("button", {
          className: "btn btn--primary",
          attrs: { type: "button", disabled: busy || !updateAvailable() || null },
          on: { click: () => actions.installUpdate() },
          children: [icon("download", { size: "sm" }), element("span", { text: "Aktualisieren" })],
        }),
      ],
    }),
  );

  return section("Aktualisierung", rows);
}

function createBranchSelect(status, busy) {
  return element("label", {
    className: "control-row",
    children: [
      element("span", { className: "control-row__label", text: "Branch" }),
      element("select", {
        className: "select",
        attrs: { disabled: busy || null },
        on: { change: (event) => actions.selectUpdateBranch(event.target.value) },
        children: status.branches.map((name) =>
          element("option", {
            text: name === status.branch ? `${name} (installiert)` : name,
            attrs: { value: name, selected: name === status.target },
          }),
        ),
      }),
    ],
  });
}

/** Die Zeilen, die den Stand beschreiben. */
function describeUpdate(update) {
  const status = update.status;
  const lines = [];
  const text = (content, className = "help") => element("p", { className, text: content });

  if (update.running) {
    const progress = update.progress;
    lines.push(
      text(
        progress ? `Schritt ${progress.step} von ${progress.steps}: ${progress.text} …` : "Aktualisierung startet …",
        "settings__status",
      ),
      text("Das dauert einige Minuten. Danach startet urblightning neu."),
    );
    return lines;
  }
  if (update.checking) {
    lines.push(text("Suche im Repository …", "settings__status"));
    return lines;
  }
  if (update.error) {
    lines.push(text(update.error, "help help--error"));
    if (update.log) lines.push(text(`Protokoll: ${update.log}`));
  }
  if (!status) {
    if (!update.error) lines.push(text("Noch nicht gesucht.", "settings__status"));
    return lines;
  }

  const switching = status.target !== status.branch;
  if (switching) {
    lines.push(text(`Wechsel von ${status.branch} auf ${status.target}.`, "settings__status"));
    if (status.dropped > 0) {
      lines.push(
        text(
          `Auf ${status.target} fehlen ${status.dropped} Änderungen des installierten Stands. ` +
            "Kennt der Branch keine Aktualisierung, geht es nur von Hand zurück.",
          "help help--error",
        ),
      );
    }
  } else if (status.behind > 0) {
    lines.push(text(`${status.behind} neue Änderungen auf ${status.target}.`, "settings__status"));
  } else {
    lines.push(text(`Auf dem neuesten Stand von ${status.target}.`, "settings__status"));
  }

  if (status.commits.length > 0) {
    lines.push(
      element("ul", {
        className: "settings__commits",
        children: status.commits.map((subject) => element("li", { text: subject })),
      }),
    );
  }

  if (status.dirty) {
    lines.push(text("Im Ordner gibt es ungesicherte Änderungen. Erst committen oder verwerfen.", "help help--error"));
  } else if (status.ahead > 0) {
    lines.push(
      text(
        `Auf ${status.target} liegen ${status.ahead} lokale Commits, die das Repository noch nicht kennt. Erst pushen.`,
        "help help--error",
      ),
    );
  }

  const checked = new Date(status.checked_at * 1000);
  lines.push(text(`Zuletzt gesucht: ${checked.toLocaleString("de-DE")}`));
  return lines;
}

function createHeading() {
  return element("div", {
    className: "editor__header settings__header",
    children: [
      element("div", {
        children: [
          element("h2", { className: "editor__title", text: "Einstellungen" }),
          element("p", { className: "editor__subtitle", text: "Geräte, Start und Fenster" }),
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

function createStartupProfile(state, settings) {
  const current = settings.startup_profile ?? "";

  return element("label", {
    className: "control-row",
    children: [
      element("span", { className: "control-row__label", text: "Startprofil" }),
      element("select", {
        className: "select",
        on: {
          change: (event) => actions.saveSettings({ startup_profile: event.target.value || null }),
        },
        children: [
          element("option", {
            text: "Zuletzt verwendeter Zustand",
            attrs: { value: "", selected: current === "" },
          }),
          ...state.profileNames.map((name) =>
            element("option", { text: name, attrs: { value: name, selected: name === current } }),
          ),
        ],
      }),
    ],
  });
}

function createSwitch(label, checked, onChange) {
  return element("label", {
    className: "switch",
    children: [
      element("input", {
        attrs: { type: "checkbox", checked: Boolean(checked) || null },
        on: { change: (event) => onChange(event.target.checked) },
      }),
      element("span", { className: "switch__track" }),
      element("span", { text: label }),
    ],
  });
}

function settingsRow(control, help) {
  return element("div", {
    className: "settings__row",
    children: [control, element("p", { className: "help", text: help })],
  });
}

function section(heading, children) {
  return element("section", {
    className: "card card--glass editor__section",
    children: [
      element("div", {
        className: "card__body",
        children: [element("h3", { className: "section-label", text: heading }), ...children],
      }),
    ],
  });
}
