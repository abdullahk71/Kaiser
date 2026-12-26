// The colours that follow the song. The rest of the look is fixed, in
// css/app.css; only the accent changes, taking its hue from the cover
// (js/backdrop.js).

export const PLAIN_TINT = 232; // the blue used while there is no cover to go by

const watchers = [];
let tint = Number(localStorage.getItem("tint") ?? PLAIN_TINT);

function hsl(h, s, l) {
  const chroma = s * Math.min(l, 1 - l);
  const channel = (n) => {
    const k = (n + h / 30) % 12;
    return 255 * (l - chroma * Math.max(-1, Math.min(k - 3, 9 - k, 1)));
  };
  return `#${[0, 8, 4].map((n) => Math.round(channel(n)).toString(16).padStart(2, "0")).join("")}`;
}

function luminance(color) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(color.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// The hue at a depth that white words can be read on.
function solid() {
  let lightness = 0.42;
  while (lightness > 0.1 && 1.05 / (luminance(hsl(tint, 0.6, lightness)) + 0.05) < 4.5) lightness -= 0.02;
  return hsl(tint, 0.6, lightness);
}

// The brighter one the mark is drawn in.
const mark = () => ({ accent: hsl(tint, 0.75, 0.6) });

// Called now and after every change.
export function watch(listener) {
  watchers.push(listener);
  listener(mark());
}

function apply() {
  const style = document.documentElement.style;
  style.setProperty("--accent", solid());
  style.setProperty("--accent-text", hsl(tint, 0.9, 0.78));
  for (const listener of watchers) listener(mark());
}

export function setTint(hue) {
  if (hue === tint) return;
  tint = hue;
  localStorage.setItem("tint", hue);
  apply();
}

apply();
