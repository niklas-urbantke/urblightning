/**
 * Die Aufrufe in die Anwendung hinein.
 *
 * Alle Aufrufe der Oberflaeche laufen ueber diese Datei. Dadurch gibt es genau
 * eine Stelle, an der Namen und Parameter stehen, und beim Umbenennen eines
 * Aufrufs muss nicht die halbe Oberflaeche durchsucht werden.
 */

import { invoke } from "@tauri-apps/api/core";

/**
 * Fehler aus der Anwendung, angereichert um das Kennzeichen fuer fehlende
 * Geraeteberechtigungen.
 */
export class BackendError extends Error {
  constructor(message, permissionProblem) {
    super(message);
    this.name = "BackendError";
    this.permissionProblem = Boolean(permissionProblem);
  }
}

async function call(command, args = {}) {
  try {
    return await invoke(command, args);
  } catch (raw) {
    // Die Anwendung liefert ein Objekt, ein abgestuerzter Aufruf eine Zeichenkette
    if (raw && typeof raw === "object" && "message" in raw) {
      throw new BackendError(raw.message, raw.permission_problem);
    }
    throw new BackendError(String(raw), false);
  }
}

export const backend = {
  listDevices: () => call("list_devices"),
  listModels: () => call("list_models"),
  setSelectedModels: (keys) => call("set_selected_models", { keys }),
  setZoneLedCount: (device, zoneIndex, ledCount) =>
    call("set_zone_led_count", { device, zoneIndex, ledCount }),
  setDeviceSetting: (device, key, value) =>
    call("set_device_setting", { device, key, value }),
  persistDevice: (device) => call("persist_device", { device }),

  getWorkingProfile: () => call("get_working_profile"),
  setZoneEffect: (device, zoneIndex, effect) =>
    call("set_zone_effect", { device, zoneIndex, effect }),
  setGlobalEffect: (effect) => call("set_global_effect", { effect }),
  clearGlobalEffect: () => call("clear_global_effect"),
  blackout: () => call("blackout"),

  listProfiles: () => call("list_profiles"),
  loadProfile: (name) => call("load_profile", { name }),
  saveProfile: (name) => call("save_profile", { name }),
  deleteProfile: (name) => call("delete_profile", { name }),
  renameProfile: (from, to) => call("rename_profile", { from, to }),

  getSettings: () => call("get_settings"),
  saveSettings: (settings) => call("save_settings", { settings }),
  configDirectory: () => call("config_directory"),
  getAutostart: () => call("get_autostart"),
  setAutostart: (enabled) => call("set_autostart", { enabled }),

  getUpdateStatus: () => call("get_update_status"),
  checkForUpdate: () => call("check_for_update"),
  installUpdate: () => call("install_update"),
};
