/**
 * Die Hinweiszeile unter der Kopfzeile.
 *
 * Zeigt Fehler und Bestaetigungen. Bewusst als fester Bereich und nicht als
 * einblendende Meldung: eine Meldung, die von selbst verschwindet, ist genau
 * dann weg, wenn man sie nachlesen will.
 */

import { actions } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";
import { icon } from "../util/icon.js";

/** Klasse und Symbol je Tonlage. */
const TONES = {
  info: { variant: "alert--info", symbol: "info" },
  success: { variant: "alert--success", symbol: "check-circle" },
  error: { variant: "alert--danger", symbol: "alert-triangle" },
};

export function createNotice() {
  const root = element("div", { attrs: { hidden: true } });

  function render(state) {
    if (!state.notice) {
      // Die Klasse muss mit weg: `.alert` setzt `display: flex` und hebt damit
      // `hidden` auf. Zurueck blieb sonst ein leerer gruener Rahmen.
      root.className = "";
      root.setAttribute("hidden", "");
      replaceChildren(root);
      return;
    }

    const tone = TONES[state.notice.tone] ?? TONES.info;
    root.removeAttribute("hidden");
    root.className = `alert ${tone.variant}`;

    replaceChildren(
      root,
      element("span", { className: "alert__icon", children: [icon(tone.symbol)] }),
      element("div", { children: [element("p", { text: state.notice.text })] }),
      element("button", {
        className: "btn btn--ghost btn--sm",
        text: "Schließen",
        attrs: { type: "button" },
        on: { click: () => actions.dismissNotice() },
      }),
    );
  }

  return { root, render };
}
