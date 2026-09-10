/**
 * Kleine Helfer zum Aufbau von Elementen.
 *
 * Bewusst kein Rahmenwerk. Die Oberflaeche hat wenige, klar umrissene Bereiche,
 * und ein Helfer von dreissig Zeilen erspart eine Abhaengigkeit, die bei jedem
 * Sicherheitshinweis gepflegt werden will.
 */

/**
 * Erzeugt ein Element.
 *
 * @param {string} tagName
 * @param {object} [options] - className, text, attrs, dataset, on, children
 * @returns {HTMLElement}
 */
export function element(tagName, options = {}) {
  const node = document.createElement(tagName);

  if (options.className) {
    node.className = options.className;
  }
  if (options.text !== undefined) {
    node.textContent = options.text;
  }

  for (const [name, value] of Object.entries(options.attrs ?? {})) {
    // Falsche Werte entfernen das Attribut, damit sich Zustaende umschalten lassen
    if (value === false || value === null || value === undefined) {
      node.removeAttribute(name);
    } else {
      node.setAttribute(name, value === true ? "" : String(value));
    }
  }

  for (const [name, value] of Object.entries(options.dataset ?? {})) {
    node.dataset[name] = String(value);
  }

  for (const [eventName, handler] of Object.entries(options.on ?? {})) {
    node.addEventListener(eventName, handler);
  }

  for (const child of options.children ?? []) {
    if (child) {
      node.append(child);
    }
  }

  return node;
}

/**
 * Ersetzt den kompletten Inhalt eines Elements.
 *
 * @param {HTMLElement} node
 * @param {...(Node|string|null|undefined)} children
 */
export function replaceChildren(node, ...children) {
  node.replaceChildren(...children.filter(Boolean));
}

/**
 * Setzt eine Klasse abhaengig von einer Bedingung.
 *
 * @param {HTMLElement} node
 * @param {string} className
 * @param {boolean} active
 */
export function toggleClass(node, className, active) {
  node.classList.toggle(className, Boolean(active));
}
