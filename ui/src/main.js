/**
 * Einstiegspunkt der Oberflaeche.
 *
 * Baut die Bereiche einmal auf, abonniert den Zustand und laesst jeden Bereich
 * sich selbst neu zeichnen. Fuer den Umfang dieser Oberflaeche ist das
 * ausreichend schnell und deutlich leichter zu durchschauen als ein Abgleich
 * einzelner Knoten.
 */

import { createDeviceList } from "./components/device-list.js";
import { createNotice } from "./components/notice.js";
import { createProfileBar } from "./components/profile-bar.js";
import { createZoneEditor } from "./components/zone-editor.js";
import { getState, refresh, subscribe } from "./state/store.js";
import { element } from "./util/dom.js";

function mount() {
  const app = document.querySelector("#app");

  const notice = createNotice();
  const profileBar = createProfileBar();
  const deviceList = createDeviceList();
  const zoneEditor = createZoneEditor();

  app.append(
    profileBar.root,
    notice.root,
    element("div", {
      className: "workspace",
      children: [deviceList.root, zoneEditor.root],
    }),
  );

  const parts = [notice, profileBar, deviceList, zoneEditor];
  subscribe((state) => {
    for (const part of parts) {
      part.render(state);
    }
  });

  // Erster Aufbau mit dem noch leeren Zustand, damit sofort etwas zu sehen ist
  for (const part of parts) {
    part.render(getState());
  }

  refresh().catch((error) => {
    // Schlaegt schon der erste Abruf fehl, ist die Anwendung nicht erreichbar
    app.append(
      element("p", {
        className: "fatal",
        text: `Die Anwendung antwortet nicht: ${error.message}`,
      }),
    );
  });
}

mount();
