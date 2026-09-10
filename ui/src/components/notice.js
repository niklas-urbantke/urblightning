/**
 * Die Hinweiszeile am oberen Rand.
 *
 * Zeigt Fehler und Bestaetigungen. Bewusst als fester Bereich und nicht als
 * einblendende Meldung: eine Meldung, die von selbst verschwindet, ist genau
 * dann weg, wenn man sie nachlesen will.
 */

import { actions } from "../state/store.js";
import { element, replaceChildren } from "../util/dom.js";

export function createNotice() {
  const root = element("div", { className: "notice", attrs: { hidden: true } });

  function render(state) {
    const notice = state.notice;
    if (!notice) {
      root.setAttribute("hidden", "");
      return;
    }

    root.removeAttribute("hidden");
    root.dataset.tone = notice.tone;

    replaceChildren(
      root,
      element("span", { className: "notice__text", text: notice.text }),
      element("button", {
        className: "notice__dismiss",
        text: "Schliessen",
        attrs: { type: "button" },
        on: { click: () => actions.dismissNotice() },
      }),
    );
  }

  return { root, render };
}
