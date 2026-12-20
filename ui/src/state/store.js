/**
 * Der Zustand der Oberflaeche.
 *
 * Ein einziger Speicher mit Abonnements. Wer etwas aendert, ruft eine Aktion
 * auf, die Aktion schreibt in die Anwendung und aktualisiert danach den
 * Zustand. Die Bestandteile der Oberflaeche lesen nur und zeichnen sich neu.
 *
 * Der Zustand der Hardware kommt immer aus der Anwendung zurueck und wird nie
 * in der Oberflaeche vorweggenommen. Ein Regler, der schon leuchtet, obwohl das
 * Geraet den Befehl abgelehnt hat, waere schlimmer als ein kurzer Verzug.
 */

import { backend, BackendError } from "../api/backend.js";

/** Effektarten in der Reihenfolge, in der die Oberflaeche sie anbietet. */
export const EFFECTS = [
  { kind: "off", label: "Aus", colorSlots: 0 },
  { kind: "static", label: "Statisch", colorSlots: 1 },
  { kind: "breathing", label: "Atmen", colorSlots: 1 },
  { kind: "color_cycle", label: "Farbwechsel", colorSlots: 0 },
  { kind: "color_breathing", label: "Farbatmen", colorSlots: 0 },
  // Welle vor Regenbogen, so wie die Taste der Sharkoon-Maus weiterschaltet
  { kind: "wave", label: "Welle", colorSlots: 2 },
  { kind: "rainbow", label: "Regenbogen", colorSlots: 0 },
  // Derselbe Farbkreis, aber stehend. Wird gerechnet, nicht von der Firmware,
  // und deshalb nur ein einziges Mal geschrieben.
  { kind: "rainbow_still", label: "Regenbogen stehend", colorSlots: 0 },
  { kind: "flash", label: "Blitz", colorSlots: 1 },
  { kind: "twinkle", label: "Funkeln", colorSlots: 1 },
];

export function effectMeta(kind) {
  return EFFECTS.find((entry) => entry.kind === kind) ?? EFFECTS[1];
}

const DEFAULT_EFFECT = {
  kind: "static",
  colors: [{ r: 0, g: 120, b: 255 }],
  speed: 0.5,
  brightness: 1.0,
  direction: "forward",
};

const state = {
  devices: [],
  failures: [],
  /** Der Geraetekatalog mit dem Stand der Auswahl. */
  catalog: { models: [], chosen: true },
  profile: null,
  profileNames: [],
  settings: null,
  /** Ob die Anwendung mit der Anmeldung startet. Steht nicht in den
   * Einstellungen, sondern ergibt sich aus dem Autostart-Eintrag. */
  autostart: false,
  /** Was rechts angezeigt wird: der Editor, die Einstellungen oder die Geraeteauswahl. */
  view: "editor",
  /** Aktuell bearbeitete Zone, oder null wenn die Sammelansicht aktiv ist. */
  selection: null,
  notice: null,
  loading: true,
  /** Aktualisierung aus dem Repository. */
  update: {
    /** Ergebnis der letzten Suche, oder null. */
    status: null,
    /** Ob gerade gesucht wird. */
    checking: false,
    /** Ob gerade aktualisiert wird, und der zuletzt gemeldete Schritt. */
    running: false,
    progress: null,
    /** Fehler der letzten Suche oder Aktualisierung. */
    error: null,
    /** Protokolldatei der Aktualisierung. */
    log: "",
  },
};

const listeners = new Set();

export function subscribe(listener) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function emit() {
  for (const listener of listeners) {
    listener(state);
  }
}

export function getState() {
  return state;
}

/** Wie lange eine Erfolgsmeldung stehen bleibt. */
const SUCCESS_NOTICE_MS = 4000;

/**
 * Setzt die Hinweiszeile.
 *
 * Fehler bleiben stehen, bis sie geschlossen werden: genau dann will man sie
 * nachlesen. Bestaetigungen verschwinden nach kurzer Zeit von selbst, sonst
 * stand etwa "Profil gespeichert" bis zur naechsten Aktion da.
 */
function setNotice(text, tone = "info") {
  const notice = text ? { text, tone } : null;
  state.notice = notice;

  if (notice && tone === "success") {
    setTimeout(() => {
      // Nur die eigene Meldung entfernen, nicht eine inzwischen neuere
      if (state.notice === notice) {
        state.notice = null;
        emit();
      }
    }, SUCCESS_NOTICE_MS);
  }
}

/**
 * Fuehrt eine Aktion aus und faengt Fehler als Hinweis ab.
 *
 * Ein fehlgeschlagener Hardwarezugriff darf die Oberflaeche nicht anhalten.
 * Der Hinweis erklaert, was nicht geklappt hat, alles andere bleibt bedienbar.
 */
async function guard(action) {
  // Alte Meldungen vor der Aktion wegraeumen, nicht danach. Danach geloescht
  // verschwand auch jede Erfolgsmeldung, die die Aktion selbst gesetzt hatte:
  // "Profil gespeichert" kam so nie an.
  setNotice(null);
  try {
    await action();
  } catch (error) {
    if (error instanceof BackendError && error.permissionProblem) {
      setNotice(
        "Kein Zugriff auf die Geräte. Einmalig ausführen: sudo packaging/udev/install.sh",
        "error",
      );
    } else {
      setNotice(error.message, "error");
    }
  }
  emit();
}

/** Liest Geraete, Profil und Einstellungen frisch aus der Anwendung. */
export async function refresh() {
  const [overview, catalog, profile, profileNames, settings, autostart, update] = await Promise.all([
    backend.listDevices(),
    backend.listModels(),
    backend.getWorkingProfile(),
    backend.listProfiles(),
    backend.getSettings(),
    backend.getAutostart(),
    backend.getUpdateStatus(),
  ]);

  state.devices = overview.devices;
  state.failures = overview.failures;
  state.catalog = catalog;
  state.profile = profile;
  state.profileNames = profileNames;
  state.settings = settings;
  state.autostart = autostart;
  state.update.status = update.status ?? state.update.status;
  state.update.running = update.running;
  state.update.log = update.log;
  state.loading = false;

  // Eine Auswahl auf ein inzwischen abgezogenes Geraet muss verschwinden
  if (state.selection && !findDevice(state.selection.device)) {
    state.selection = null;
  }

  emit();
}

export function findDevice(deviceId) {
  return state.devices.find((device) => device.id === deviceId) ?? null;
}

/** Ob es eine Aktualisierung gibt, die sich auch installieren liesse. */
export function updateAvailable() {
  const status = state.update.status;
  if (!status) return false;
  return (status.behind > 0 || status.target !== status.branch) && !status.dirty && status.ahead === 0;
}

/** Ergebnis einer Suche, auch der selbsttaetigen im Hintergrund. */
export function onUpdateStatus(status) {
  state.update.status = status;
  emit();
}

/** Ein Schritt der laufenden Aktualisierung. */
export function onUpdateProgress(progress) {
  state.update.running = true;
  state.update.progress = progress;
  emit();
}

/** Die Aktualisierung ist gescheitert. Bei Erfolg startet die App neu. */
export function onUpdateFailed(message) {
  state.update.running = false;
  state.update.progress = null;
  state.update.error = message;
  emit();
}

/** Ob gerade alle Geraete gemeinsam eingestellt werden. */
export function isSynced() {
  return Boolean(state.profile?.global_effect);
}

/**
 * Der Effekt, der gerade bearbeitet wird.
 *
 * In der Sammelansicht ist das der globale Effekt, sonst der Effekt der
 * gewaehlten Zone. Ist fuer die Zone noch nichts eingestellt, kommt eine
 * Voreinstellung, damit die Regler nicht leer bleiben.
 */
export function currentEffect() {
  if (isSynced()) {
    return state.profile.global_effect;
  }
  if (!state.selection) {
    return null;
  }

  const device = state.profile?.devices?.[state.selection.device];
  return device?.zones?.[state.selection.zoneIndex] ?? { ...DEFAULT_EFFECT };
}

/**
 * Waehlt eine Zone zum Bearbeiten.
 *
 * Ist die Sammelansicht aktiv, wird sie dabei verlassen. Sonst wuerde die
 * Auswahl sichtbar nichts bewirken, weil der globale Effekt Vorrang hat: die
 * Zone waere hervorgehoben, der Editor zeigte aber weiter alle Geraete. Wer
 * eine einzelne Zone anklickt, will sie einzeln einstellen.
 *
 * Die zuvor eingestellten Einzeleffekte leben im Profil weiter, der globale
 * Effekt hat sie nur ueberdeckt.
 */
export function selectZone(deviceId, zoneIndex) {
  state.selection = { device: deviceId, zoneIndex };
  state.view = "editor";

  if (isSynced()) {
    actions.setSynced(false);
    return;
  }

  emit();
}

export const actions = {
  /** Schaltet zwischen Sammelansicht und Einzelzonen um. */
  async setSynced(enabled) {
    await guard(async () => {
      if (enabled) {
        await backend.setGlobalEffect(currentEffect() ?? { ...DEFAULT_EFFECT });
        state.selection = null;
      } else {
        await backend.clearGlobalEffect();
      }
      await refresh();
    });
  },

  /** Schreibt den bearbeiteten Effekt, gemischt aus alten und neuen Werten. */
  async updateEffect(changes) {
    const base = currentEffect();
    if (!base) {
      return;
    }
    const effect = { ...base, ...changes };

    await guard(async () => {
      if (isSynced()) {
        await backend.setGlobalEffect(effect);
      } else {
        await backend.setZoneEffect(state.selection.device, state.selection.zoneIndex, effect);
      }
      await refresh();
    });
  },

  async setZoneLedCount(deviceId, zoneIndex, ledCount) {
    await guard(async () => {
      await backend.setZoneLedCount(deviceId, zoneIndex, ledCount);
      await refresh();
    });
  },

  async blackout() {
    await guard(async () => {
      await backend.blackout();
      await refresh();
    });
  },

  async loadProfile(name) {
    await guard(async () => {
      await backend.loadProfile(name);
      await refresh();
      setNotice(`Profil ${name} geladen`, "success");
    });
  },

  async saveProfile(name) {
    await guard(async () => {
      await backend.saveProfile(name);
      await refresh();
      setNotice(`Profil ${name} gespeichert`, "success");
    });
  },

  async deleteProfile(name) {
    await guard(async () => {
      await backend.deleteProfile(name);
      await refresh();
      setNotice(`Profil ${name} gelöscht`, "success");
    });
  },

  async setDeviceSetting(deviceId, key, value) {
    await guard(async () => {
      await backend.setDeviceSetting(deviceId, key, value);
      await refresh();
    });
  },

  async persistDevice(deviceId) {
    await guard(async () => {
      await backend.persistDevice(deviceId);
      setNotice("Einstellungen im Gerät gespeichert", "success");
    });
  },

  openSettings() {
    state.view = "settings";
    emit();
  },

  /** Oeffnet die Auswahl der eigenen Geraete. */
  openDevicePicker() {
    state.view = "devices";
    emit();
  },

  /**
   * Uebernimmt die Auswahl und sucht die Geraete neu.
   *
   * Der Aufruf kommt erst zurueck, wenn die Suche durch ist. Danach stimmt
   * die Liste, und der Editor kann wieder zeigen, was wirklich da ist.
   */
  async setSelectedModels(keys) {
    await guard(async () => {
      await backend.setSelectedModels(keys);
      // Eine Auswahl auf ein abgewaehltes Geraet ergaebe keinen Sinn mehr
      state.selection = null;
      await refresh();
      state.view = "editor";
      setNotice(
        keys.length === 1 ? "Ein Gerät ausgewählt" : `${keys.length} Geräte ausgewählt`,
        "success",
      );
    });
  },

  closeSettings() {
    state.view = "editor";
    emit();
  },

  /** Speichert einzelne Einstellungen, alle uebrigen bleiben, wie sie sind. */
  async saveSettings(changes) {
    await guard(async () => {
      await backend.saveSettings({ ...state.settings, ...changes });
      await refresh();
    });
  },

  async setAutostart(enabled) {
    await guard(async () => {
      await backend.setAutostart(enabled);
      await refresh();
      setNotice(
        enabled ? "Startet ab jetzt mit der Anmeldung" : "Startet nicht mehr mit der Anmeldung",
        "success",
      );
    });
  },

  async checkForUpdate() {
    state.update.checking = true;
    state.update.error = null;
    emit();
    try {
      state.update.status = await backend.checkForUpdate();
    } catch (error) {
      state.update.error = error.message;
    }
    state.update.checking = false;
    emit();
  },

  /** Waehlt den Branch, von dem aktualisiert wird, und sucht dort. */
  async selectUpdateBranch(branch) {
    // Der ausgecheckte Branch wird nicht gespeichert, damit ein spaeterer
    // Wechsel im Ordner selbst nicht von einer alten Wahl uebersteuert wird
    const installed = state.update.status?.branch;
    await actions.saveSettings({ update_branch: branch === installed ? null : branch });
    await actions.checkForUpdate();
  },

  async installUpdate() {
    state.update.error = null;
    state.update.running = true;
    state.update.progress = null;
    emit();
    try {
      await backend.installUpdate();
    } catch (error) {
      onUpdateFailed(error.message);
    }
  },

  dismissNotice() {
    setNotice(null);
    emit();
  },
};
