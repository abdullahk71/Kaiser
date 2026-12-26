// Colour themes: a few built in, and any number of the listener's own.
// A theme picks six colours; everything else is worked out from them, so
// that text stays readable whatever is chosen.

export const PARTS = [
  ["bg", "Background"],
  ["surface", "Cards"],
  ["text", "Text"],
  ["accent", "Accent"],
  ["highlight", "Play button"],
  ["dock", "Player bar"],
];

const preset = (id, name, ...values) =>
  ({ id, name, colors: Object.fromEntries(PARTS.map(([key], i) => [key, values[i]])) });

export const PRESETS = [
  // Glass: the ground is the cover of the song (js/backdrop.js), and these six
  // are only what a copy of it starts from.
  { ...preset("sheesha", "Sheesha", "#0c0c0e", "#1c1c21", "#ffffff", "#4c57e8", "#ffffff", "#141418"), glass: true },
  preset("daylight", "Daylight", "#eef0f6", "#ffffff", "#111111", "#2b36c9", "#ffd23f", "#111111"),
  preset("midnight", "Midnight", "#0e1016", "#191c26", "#eef0f6", "#4c57e8", "#ffd23f", "#272b3a"),
  preset("black", "Pure black", "#000000", "#121315", "#f3f3f3", "#0f7a66", "#2ee6b8", "#1a1c20"),
  preset("forest", "Forest", "#0f1a14", "#182820", "#eaf3ec", "#2f7d55", "#c6e65a", "#233a2e"),
  preset("plum", "Plum", "#191330", "#251d45", "#f6f1ff", "#6c4ad8", "#ff8a5b", "#322857"),
  preset("rose", "Rose", "#f6eef1", "#ffffff", "#22141a", "#b3245c", "#ff9fb2", "#2a151e"),
];

export const ACCENTS = ["#2b36c9", "#6c4ad8", "#b3245c", "#d9480f", "#0f7a66", "#2f7d55", "#1f6fd0", "#5c6470"];

const isColor = (value) => /^#[0-9a-f]{6}$/i.test(value);

function load() {
  try {
    const saved = JSON.parse(localStorage.getItem("theme"));
    const custom = (saved.custom ?? []).filter((t) => PARTS.every(([key]) => isColor(t.colors?.[key])));
    // A choice made before Sheesha arrived: it is shown once, and the old
    // theme is still there to go back to.
    if (!saved.glassSeen) return { selected: "sheesha", accent: null, custom, glassSeen: true };
    return { selected: saved.selected, accent: isColor(saved.accent) ? saved.accent : null, custom, glassSeen: true };
  } catch {
    return { selected: "sheesha", accent: null, custom: [], glassSeen: true };
  }
}

const state = load();

export const custom = () => state.custom;
export const accent = () => state.accent;
export const current = () =>
  [...PRESETS, ...state.custom].find((t) => t.id === state.selected) ?? PRESETS[0];
export const isCustom = () => state.custom.includes(current());
export const isGlass = () => !!current().glass;

// The hue of the song on screen, which the Sheesha theme takes its colours from.
export const PLAIN_TINT = 232;
let tint = Number(localStorage.getItem("tint") ?? PLAIN_TINT);

const colors = () => ({
  ...current().colors,
  ...(isGlass() && { accent: hsl(tint, 0.75, 0.6) }),
  ...(state.accent && { accent: state.accent }),
});

// ---- colour arithmetic ----------------------------------------------------

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hex = (parts) => `#${parts.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
function hsl(h, s, l) {
  const chroma = s * Math.min(l, 1 - l);
  const channel = (n) => {
    const k = (n + h / 30) % 12;
    return 255 * (l - chroma * Math.max(-1, Math.min(k - 3, 9 - k, 1)));
  };
  return hex([channel(0), channel(8), channel(4)]);
}
// `amount` of `a` over `b`.
const mix = (a, b, amount) => hex(rgb(a).map((v, i) => v * amount + rgb(b)[i] * (1 - amount)));

function luminance(color) {
  const [r, g, b] = rgb(color).map((v) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

// Black or white, whichever reads better on `color`.
const ink = (color) => (contrast(color, "#ffffff") >= contrast(color, "#111111") ? "#ffffff" : "#111111");

// `color`, moved towards `towards` until it can be read on `ground`.
function readable(color, ground, towards, ratio = 4.5) {
  for (let amount = 1; amount > 0; amount -= 0.1) {
    const mixed = mix(color, towards, amount);
    if (contrast(mixed, ground) >= ratio) return mixed;
  }
  return towards;
}

// White on panes of glass, over a ground that is always dark.
function glass() {
  const light = state.accent ? readable(state.accent, "#333338", "#ffffff") : hsl(tint, 0.9, 0.78);
  const solid = readable(state.accent ?? hsl(tint, 0.6, 0.42), "#ffffff", "#000000");
  const dim = "rgb(255 255 255 / .74)";
  return {
    "color-scheme": "dark",
    "--glass": "1",
    "--bg": "#0c0c0e",
    "--surface": "rgb(255 255 255 / .09)",
    "--text": "#ffffff",
    "--card-dim": dim,
    "--card-accent": light,
    "--page-text": "#ffffff",
    "--page-dim": dim,
    "--page-accent": light,
    "--raised": "rgb(255 255 255 / .17)",
    "--line": "rgb(255 255 255 / .16)",
    "--accent": solid,
    "--accent-ink": "#ffffff",
    "--highlight": "#ffffff",
    "--highlight-ink": "#111111",
    "--dock": "rgb(14 14 16 / .55)",
    "--dock-ink": "#ffffff",
    "--dock-dim": dim,
    "--dock-line": "rgb(255 255 255 / .22)",
    "--dock-highlight": light,
  };
}

function variables() {
  if (isGlass()) return glass();
  const c = colors();
  const dockInk = ink(c.dock);
  // The chosen text and accent are kept wherever they can be read. Cards and
  // the page behind them are worked out apart, as one may be dark and the
  // other light.
  const on = (ground) => {
    const text = readable(c.text, ground, ink(ground));
    return {
      text,
      dim: readable(mix(text, ground, 0.65), ground, text),
      accent: readable(c.accent, ground, text),
    };
  };
  const card = on(c.surface);
  const page = on(c.bg);
  return {
    "color-scheme": luminance(c.bg) < 0.2 ? "dark" : "light",
    "--bg": c.bg,
    "--surface": c.surface,
    "--text": card.text,
    "--card-dim": card.dim,
    "--card-accent": card.accent,
    "--page-text": page.text,
    "--page-dim": page.dim,
    "--page-accent": page.accent,
    "--raised": mix(card.text, c.surface, 0.07),
    "--line": mix(card.text, c.surface, 0.16),
    "--accent": c.accent,
    "--accent-ink": ink(c.accent),
    "--highlight": c.highlight,
    "--highlight-ink": ink(c.highlight),
    "--dock": c.dock,
    "--dock-ink": dockInk,
    "--dock-dim": mix(dockInk, c.dock, 0.7),
    "--dock-line": mix(dockInk, c.dock, 0.25),
    "--dock-highlight": readable(c.highlight, c.dock, dockInk, 3),
  };
}

const watchers = [];

// Called now and after every change, with the colours in use.
export function watch(listener) {
  watchers.push(listener);
  listener(colors());
}

export function apply() {
  const values = variables();
  const root = document.documentElement;
  root.classList.toggle("glass", isGlass());
  for (const [name, value] of Object.entries(values)) root.style.setProperty(name, value);
  localStorage.setItem("themeColors", JSON.stringify(values));
  for (const listener of watchers) listener(colors());
}

function save() {
  localStorage.setItem("theme", JSON.stringify(state));
  apply();
}

// ---- changes --------------------------------------------------------------

export function setTint(hue) {
  if (hue === tint) return;
  tint = hue;
  localStorage.setItem("tint", hue);
  if (isGlass()) apply();
}

export function select(id) {
  state.selected = id;
  state.accent = null;
  save();
}

export function setAccent(color) {
  state.accent = color;
  save();
}

// A new theme starts as a copy of what is on screen.
export function create() {
  const id = `custom-${Date.now()}`;
  let number = state.custom.length + 1;
  while (state.custom.some((t) => t.name === `My theme ${number}`)) number++;
  state.custom.push({ id, name: `My theme ${number}`, colors: colors() });
  select(id);
}

export function rename(name) {
  if (!isCustom() || !name.trim()) return;
  current().name = name.trim().slice(0, 40);
  save();
}

export function setColor(part, color) {
  if (!isCustom() || !isColor(color)) return;
  // An accent chosen on top of the theme becomes part of it.
  current().colors = { ...colors(), [part]: color };
  state.accent = null;
  save();
}

export function remove() {
  if (!isCustom()) return;
  state.custom = state.custom.filter((t) => t !== current());
  select("daylight");
}

apply();
