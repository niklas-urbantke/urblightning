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

/**
 * Wandelt eine Farbe in Farbton, Saettigung und Hellwert um.
 *
 * Farbton in Grad von 0 bis 360, die beiden anderen von 0 bis 1. Bei Grau ist
 * der Farbton bedeutungslos und wird als 0 gemeldet.
 *
 * @param {{r: number, g: number, b: number}} color
 * @returns {{h: number, s: number, v: number}}
 */
export function rgbToHsv({ r, g, b }) {
  const red = r / 255;
  const green = g / 255;
  const blue = b / 255;
  const max = Math.max(red, green, blue);
  const delta = max - Math.min(red, green, blue);

  let h = 0;
  if (delta > 0) {
    if (max === red) {
      h = 60 * (((green - blue) / delta) % 6);
    } else if (max === green) {
      h = 60 * ((blue - red) / delta + 2);
    } else {
      h = 60 * ((red - green) / delta + 4);
    }
  }

  return { h: (h + 360) % 360, s: max === 0 ? 0 : delta / max, v: max };
}

/**
 * Umkehrung von {@link rgbToHsv}.
 *
 * @param {{h: number, s: number, v: number}} hsv
 * @returns {{r: number, g: number, b: number}}
 */
export function hsvToRgb({ h, s, v }) {
  const channel = (n) => {
    const k = (n + h / 60) % 6;
    return Math.round((v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255);
  };
  return { r: channel(5), g: channel(3), b: channel(1) };
}
