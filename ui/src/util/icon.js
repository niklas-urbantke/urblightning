/**
 * Symbole aus dem Sprite.
 *
 * SVG-Elemente brauchen einen eigenen Namensraum. Mit `document.createElement`
 * entsteht ein HTML-Element gleichen Namens, das der Browser nicht zeichnet,
 * deshalb bekommen Symbole hier eine eigene Bauanleitung statt des allgemeinen
 * Helfers aus `dom.js`.
 *
 * Damit `use` etwas findet und die Farbvariablen greifen, muss das Sprite im
 * selben Dokument liegen. Darum kuemmert sich `injectSprites` beim Start.
 */

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE = "http://www.w3.org/1999/xlink";

/**
 * Baut ein Symbol.
 *
 * @param {string} name - Kennung im Sprite, ohne Raute
 * @param {object} [options] - size ("xs" bis "xl"), tone (Klassenzusatz), label
 * @returns {SVGElement}
 */
export function icon(name, options = {}) {
  const svg = document.createElementNS(SVG_NAMESPACE, "svg");

  const classes = ["icon"];
  if (options.size) {
    classes.push(`icon--${options.size}`);
  }
  if (options.tone) {
    classes.push(`icon--${options.tone}`);
  }
  svg.setAttribute("class", classes.join(" "));

  // Ein Symbol ohne Beschriftung ist reine Zier und gehoert nicht in den
  // Vorlesetext. Eines mit Beschriftung schon.
  if (options.label) {
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", options.label);
  } else {
    svg.setAttribute("aria-hidden", "true");
  }

  const use = document.createElementNS(SVG_NAMESPACE, "use");
  use.setAttribute("href", `#${name}`);
  // Aeltere Webkit-Fassungen kennen nur die Schreibweise mit xlink. Tauri
  // bringt unter Linux genau so eine mit, deshalb bleiben beide stehen.
  use.setAttributeNS(XLINK_NAMESPACE, "xlink:href", `#${name}`);

  svg.append(use);
  return svg;
}

/**
 * Haengt die Sprites in das Dokument.
 *
 * Muss vor dem ersten Zeichnen laufen. Die Sprites kommen zur Bauzeit als Text
 * herein, damit kein zusaetzlicher Abruf noetig ist und die Symbole auch dann
 * da sind, wenn die Anwendung ohne Netz startet.
 *
 * @param {string[]} sources - Inhalte der Sprite-Dateien
 */
export function injectSprites(sources) {
  const holder = document.createElement("div");
  holder.hidden = true;
  holder.innerHTML = sources.join("");
  document.body.prepend(holder);
}
