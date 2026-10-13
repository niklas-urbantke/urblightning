/**
 * Farbauswahl mit Farbring, Feld fuer Saettigung und Hellwert, festen Farben
 * und Eingabe als RGB oder Hex.
 *
 * Ersetzt das Farbfeld des Browsers. Unter WebKitGTK oeffnet dieses den
 * Farbdialog von GTK mit einer festen Palette, in der sich ein Farbton nicht
 * frei waehlen laesst und die Zahlenwerte erst hinter einem weiteren Knopf
 * stehen.
 *
 * Der Ring waehlt den Farbton. Das Quadrat darin zeigt diesen Farbton mit der
 * Saettigung waagerecht und dem Hellwert senkrecht, hell oben. Gezeichnet wird
 * auf eine Leinwand, weil sich Farbverlaeufe nicht als Stilregel ohne
 * Rohfarben formulieren lassen.
 *
 * Gemeldet wird erst beim Loslassen. Die Oberflaeche baut den Editor nach jeder
 * Meldung neu auf, ein Melden waehrend des Ziehens wuerde das Ziehen deshalb
 * abreissen. Vorschau und Zahlenfelder folgen trotzdem sofort.
 */

import { element, toggleClass } from "../util/dom.js";
import { fromHex, hsvToRgb, rgbToHsv, toHex } from "../util/color.js";

/** Feste Farben unter dem Ring. */
const PRESETS = [
  { name: "Schwarz", color: { r: 0, g: 0, b: 0 } },
  { name: "Rot", color: { r: 255, g: 0, b: 0 } },
  { name: "Orange", color: { r: 255, g: 128, b: 0 } },
  { name: "Gelb", color: { r: 255, g: 255, b: 0 } },
  { name: "Grün", color: { r: 0, g: 255, b: 0 } },
  { name: "Blau", color: { r: 0, g: 0, b: 255 } },
  { name: "Lila", color: { r: 128, g: 0, b: 255 } },
  { name: "Weiß", color: { r: 255, g: 255, b: 255 } },
];

/** Breite des Rings als Anteil der Leinwand. */
const RING_WIDTH = 0.14;
/** Abstand zwischen Ring und Quadrat, als Anteil der Leinwand. */
const RING_GAP = 0.04;

/**
 * @param {object} options - label, color, onChange
 */
export function createColorPicker({ label, color, onChange }) {
  let hsv = rgbToHsv(color);

  const wheel = element("canvas", {
    className: "color-picker__wheel",
    attrs: { "aria-label": `${label}: Farbring und Farbfeld`, role: "img" },
  });
  const preview = element("span", { className: "color-picker__preview" });

  const presets = PRESETS.map((preset) => {
    const swatch = element("button", {
      className: "swatch",
      attrs: { type: "button", title: preset.name, "aria-label": preset.name },
      on: { click: () => adopt(preset.color) },
    });
    swatch.style.setProperty("--swatch-color", toHex(preset.color));
    return { swatch, color: preset.color };
  });

  const channels = ["r", "g", "b"].map((key) =>
    element("input", {
      className: "input color-picker__channel",
      attrs: { type: "number", min: "0", max: "255", step: "1", "aria-label": key.toUpperCase() },
      on: { change: () => takeRgb() },
    }),
  );
  const hex = element("input", {
    className: "input color-picker__hex",
    attrs: { type: "text", maxlength: "7", spellcheck: "false", "aria-label": "Hex" },
    on: { change: () => takeHex() },
  });

  function currentRgb() {
    return hsvToRgb(hsv);
  }

  /** Bringt Vorschau, Felder, feste Farben und Leinwand auf den aktuellen Stand. */
  function show() {
    const rgb = currentRgb();
    preview.style.setProperty("--swatch-color", toHex(rgb));
    channels.forEach((input, index) => {
      input.value = String([rgb.r, rgb.g, rgb.b][index]);
    });
    hex.value = toHex(rgb).toUpperCase();
    for (const { swatch, color: preset } of presets) {
      const same = preset.r === rgb.r && preset.g === rgb.g && preset.b === rgb.b;
      toggleClass(swatch, "is-selected", same);
    }
    drawWheel(wheel, hsv);
  }

  function commit() {
    onChange(currentRgb());
  }

  /**
   * Uebernimmt eine Farbe aus den Feldern oder den festen Farben.
   *
   * Bei Grau und Schwarz hat die Farbe keinen Farbton. Der bisherige bleibt
   * dann stehen, damit die Markierung im Ring nicht auf Rot springt.
   */
  function adopt(rgb) {
    const next = rgbToHsv(rgb);
    hsv = {
      h: next.s === 0 || next.v === 0 ? hsv.h : next.h,
      s: next.v === 0 ? hsv.s : next.s,
      v: next.v,
    };
    show();
    commit();
  }

  function takeRgb() {
    const [r, g, b] = channels.map((input) => {
      const value = Number.parseInt(input.value, 10);
      return Number.isFinite(value) ? Math.min(255, Math.max(0, value)) : 0;
    });
    adopt({ r, g, b });
  }

  function takeHex() {
    const text = hex.value.trim().replace(/^#?/, "#");
    if (/^#[0-9a-fA-F]{6}$/.test(text)) {
      adopt(fromHex(text));
    } else {
      show();
    }
  }

  attachPointer(wheel, (target, point) => {
    if (target === "ring") {
      hsv = { ...hsv, h: point.hue };
    } else {
      hsv = { ...hsv, s: point.saturation, v: point.value };
    }
    show();
  }, commit);

  // Die Leinwand bekommt ihre Groesse erst, wenn sie im Dokument steht.
  // Gezeichnet wird in der tatsaechlichen Pixelgroesse, sonst verschwimmen
  // die Markierungen auf Bildschirmen mit hoher Aufloesung.
  const observer = new ResizeObserver(() => {
    // Der Editor wird bei jeder Aenderung neu aufgebaut. Ein Picker, der dabei
    // aus dem Dokument gefallen ist, gibt seinen Beobachter frei.
    if (!wheel.isConnected) {
      observer.disconnect();
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    const size = Math.max(1, Math.round(wheel.clientWidth * ratio));
    wheel.width = size;
    wheel.height = size;
    show();
  });
  observer.observe(wheel);

  show();

  return element("div", {
    className: "color-picker",
    children: [
      element("span", { className: "control-row__label", text: label }),
      wheel,
      element("div", { className: "swatches", children: presets.map(({ swatch }) => swatch) }),
      element("div", {
        className: "color-picker__fields",
        children: [
          preview,
          ...["R", "G", "B"].map((name, index) =>
            element("label", {
              className: "color-picker__field",
              children: [element("span", { text: name }), channels[index]],
            }),
          ),
          element("label", {
            className: "color-picker__field",
            children: [element("span", { text: "Hex" }), hex],
          }),
        ],
      }),
    ],
  });
}

/**
 * Masse von Ring und Quadrat in Pixeln der Leinwand.
 */
function geometry(size) {
  const center = size / 2;
  const outer = center - size * 0.01;
  const inner = outer - size * RING_WIDTH;
  // Das Quadrat steht im Innenkreis, mit etwas Luft zum Ring
  const half = (inner - size * RING_GAP) / Math.SQRT2;
  return { center, outer, inner, half, left: center - half, top: center - half, side: half * 2 };
}

/**
 * Farbton an einem Winkel des Rings.
 *
 * Rot liegt rechts, die Farbtoene laufen gegen den Uhrzeigersinn ueber Gelb
 * oben rechts zu Gruen, Cyan links, Blau und Magenta unten.
 */
function hueAt(angle) {
  return ((360 - (angle * 180) / Math.PI) % 360 + 360) % 360;
}

/**
 * Entscheidet beim Druecken, ob Ring oder Quadrat gemeint ist, und meldet
 * danach jede Bewegung fuer dieses Ziel, auch wenn der Zeiger es verlaesst.
 */
function attachPointer(canvas, onMove, onRelease) {
  let target = null;

  const locate = (event) => {
    const box = canvas.getBoundingClientRect();
    const scale = canvas.width / box.width;
    const x = (event.clientX - box.left) * scale;
    const y = (event.clientY - box.top) * scale;
    const shape = geometry(canvas.width);
    const dx = x - shape.center;
    const dy = y - shape.center;
    return {
      distance: Math.hypot(dx, dy),
      inSquare: Math.abs(dx) <= shape.half && Math.abs(dy) <= shape.half,
      hue: hueAt(Math.atan2(dy, dx)),
      saturation: Math.min(1, Math.max(0, (x - shape.left) / shape.side)),
      value: Math.min(1, Math.max(0, 1 - (y - shape.top) / shape.side)),
      shape,
    };
  };

  canvas.addEventListener("pointerdown", (event) => {
    const point = locate(event);
    if (point.inSquare) {
      target = "square";
    } else if (point.distance >= point.shape.inner && point.distance <= point.shape.outer) {
      target = "ring";
    } else {
      return;
    }
    canvas.setPointerCapture(event.pointerId);
    onMove(target, point);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (target) {
      onMove(target, locate(event));
    }
  });
  const stop = () => {
    if (target) {
      target = null;
      onRelease();
    }
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
}

function drawWheel(canvas, hsv) {
  const context = canvas.getContext("2d");
  const size = canvas.width;
  const shape = geometry(size);
  context.clearRect(0, 0, size, size);

  // Ring: Kegelverlauf, Farbton gegen den Uhrzeigersinn
  const ring = context.createConicGradient(0, shape.center, shape.center);
  for (let step = 0; step <= 12; step += 1) {
    const offset = step / 12;
    ring.addColorStop(offset, `hsl(${(360 * (1 - offset)) % 360}, 100%, 50%)`);
  }
  context.beginPath();
  context.arc(shape.center, shape.center, shape.outer, 0, Math.PI * 2);
  context.arc(shape.center, shape.center, shape.inner, 0, Math.PI * 2, true);
  context.fillStyle = ring;
  context.fill();

  // Quadrat: nach rechts gesaettigter, nach unten dunkler
  const pure = toHex(hsvToRgb({ h: hsv.h, s: 1, v: 1 }));
  const saturation = context.createLinearGradient(shape.left, 0, shape.left + shape.side, 0);
  saturation.addColorStop(0, "rgb(255, 255, 255)");
  saturation.addColorStop(1, pure);
  context.fillStyle = saturation;
  context.fillRect(shape.left, shape.top, shape.side, shape.side);

  const value = context.createLinearGradient(0, shape.top, 0, shape.top + shape.side);
  value.addColorStop(0, "rgba(0, 0, 0, 0)");
  value.addColorStop(1, "rgba(0, 0, 0, 1)");
  context.fillStyle = value;
  context.fillRect(shape.left, shape.top, shape.side, shape.side);

  // Markierungen
  const angle = -(hsv.h * Math.PI) / 180;
  const middle = (shape.outer + shape.inner) / 2;
  drawMarker(context, shape.center + Math.cos(angle) * middle, shape.center + Math.sin(angle) * middle);
  drawMarker(context, shape.left + hsv.s * shape.side, shape.top + (1 - hsv.v) * shape.side);
}

/** Ring mit dunklem Saum, damit er auf hellen wie dunklen Flaechen sichtbar bleibt. */
function drawMarker(context, x, y) {
  const ratio = window.devicePixelRatio || 1;
  context.lineWidth = 2 * ratio;

  context.beginPath();
  context.arc(x, y, 7 * ratio, 0, Math.PI * 2);
  context.strokeStyle = "rgba(0, 0, 0, 0.6)";
  context.stroke();

  context.beginPath();
  context.arc(x, y, 5 * ratio, 0, Math.PI * 2);
  context.strokeStyle = "rgb(255, 255, 255)";
  context.stroke();
}
