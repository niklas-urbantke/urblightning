/**
 * Umrechnung zwischen der Farbdarstellung der Anwendung und der des Browsers.
 *
 * Die Anwendung arbeitet mit {r, g, b} als Zahlen, das Farbfeld des Browsers
 * ausschliesslich mit "#rrggbb".
 */

/**
 * @param {{r: number, g: number, b: number}} color
 * @returns {string} Farbwert in der Form "#rrggbb"
 */
export function toHex(color) {
  if (!color) {
    return "#000000";
  }
  const channel = (value) => Math.max(0, Math.min(255, Math.round(value))).toString(16).padStart(2, "0");
  return `#${channel(color.r)}${channel(color.g)}${channel(color.b)}`;
}

/**
 * @param {string} hex
 * @returns {{r: number, g: number, b: number}}
 */
export function fromHex(hex) {
  const value = Number.parseInt(hex.replace("#", ""), 16);
  if (Number.isNaN(value)) {
    return { r: 0, g: 0, b: 0 };
  }
  return {
    r: (value >> 16) & 0xff,
    g: (value >> 8) & 0xff,
    b: value & 0xff,
  };
}

/**
 * Setzt eine Farbe an eine Position der Palette und fuellt Luecken auf.
 *
 * Ohne das Auffuellen wuerde ein Wechsel von einem einfarbigen Effekt zur
 * Welle eine Palette mit einem Loch erzeugen.
 *
 * @param {Array<{r: number, g: number, b: number}>} colors
 * @param {number} slot
 * @param {{r: number, g: number, b: number}} color
 */
export function withColorAt(colors, slot, color) {
  const next = [...(colors ?? [])];
  while (next.length <= slot) {
    next.push({ r: 255, g: 255, b: 255 });
  }
  next[slot] = color;
  return next;
}
