/**
 * Einstiegspunkt der Oberflaeche.
 *
 * Baut die Bereiche einmal auf, abonniert den Zustand und laesst jeden Bereich
 * sich selbst neu zeichnen. Fuer den Umfang dieser Oberflaeche ist das
 * ausreichend schnell und deutlich leichter zu durchschauen als ein Abgleich
 * einzelner Knoten.
 */

import { createDeviceList } from "./components/device-list.js";
import { createHeader } from "./components/header.js";
import { createNotice } from "./components/notice.js";
import { createZoneEditor } from "./components/zone-editor.js";
import { listen } from "@tauri-apps/api/event";

import {
  getState,
  onUpdateFailed,
  onUpdateProgress,
  onUpdateStatus,
  refresh,
  subscribe,
} from "./state/store.js";
import { element } from "./util/dom.js";
import { icon, injectSprites } from "./util/icon.js";

// Die Sprites kommen zur Bauzeit als Text herein. Das erspart einen Abruf zur
// Laufzeit und stellt sicher, dass die Symbole im selben Dokument liegen,
// ohne das weder die Farbvariablen noch die Verlaufsstriche greifen.
import urbdesignSprite from "./assets/urbdesign-icons.svg?raw";
import urblightningSprite from "./assets/urblightning-icons.svg?raw";

function mount() {
  injectSprites([urbdesignSprite, urblightningSprite]);

  const app = document.querySelector("#app");

  const header = createHeader();
  const notice = createNotice();
  const deviceList = createDeviceList();
  const zoneEditor = createZoneEditor();

  app.append(
    header.root,
    notice.root,
    element("div", {
      className: "workspace",
      children: [deviceList.root, zoneEditor.root],
    }),
  );

  const parts = [header, notice, deviceList, zoneEditor];

  subscribe((state) => {
    for (const part of parts) {
      part.render(state);
    }
  });

  // Erster Aufbau mit dem noch leeren Zustand, damit sofort etwas zu sehen ist
  for (const part of parts) {
    part.render(getState());
  }

  // Wird ein Geraet selbst umgestellt, etwa ueber die Taste an der Maus,
  // meldet die Anwendung das. Neu geladen wird nur dann, nicht laufend, damit
  // ein Ziehen am Regler nicht unterbrochen wird.
  listen("device-state-changed", () => {
    refresh().catch(() => {});
  });

  // Aktualisierung: Ergebnis der Suche, Fortschritt und Abbruch
  listen("update-status", (event) => onUpdateStatus(event.payload));
  listen("update-progress", (event) => onUpdateProgress(event.payload));
  listen("update-failed", (event) => onUpdateFailed(event.payload));

  refresh().catch((error) => {
    // Schlaegt schon der erste Abruf fehl, ist die Anwendung nicht erreichbar.
    // Dann hilft kein Hinweis in der Oberflaeche, sondern nur eine Meldung, die
    // stehen bleibt.
    app.append(
      element("div", {
        className: "alert alert--danger fatal",
        children: [
          element("span", { className: "alert__icon", children: [icon("alert-triangle")] }),
          element("div", {
            children: [
              element("p", { className: "alert__title", text: "Die Anwendung antwortet nicht" }),
              element("p", { text: error.message }),
            ],
          }),
        ],
      }),
    );
  });
}

mount();
