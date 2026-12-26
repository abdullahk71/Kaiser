// Building elements. Text from YouTube only ever goes in through textContent.

export const $ = (id) => document.getElementById(id);

// Faint shapes standing in for what is on its way.
export const skeleton = (...shapes) =>
  el("div", { className: "skeleton", role: "status", ariaLabel: "Loading" }, ...shapes);
export const bone = (className) => el("i", { className });

export function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

// 24×24 line drawings. `solid` ones are filled instead of stroked.
const ICONS = {
  home: "M3 11 12 4l9 7v9h-6v-6H9v6H3z",
  compass: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M15.5 8.5l-2 5-5 2 2-5z",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14M20 20l-4-4",
  library: "M5 4v16M10 4v16M14.5 4.5l5 15",
  back: "M15 5l-7 7 7 7",
  down: "M5 9l7 7 7-7",
  chevron: "M9 5l7 7-7 7",
  note: "M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0M20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  video: "M3 6h18v12H3zM10 9l5 3-5 3z",
  close: "M6 6l12 12M18 6 6 18",
  minimize: "M6 12h12",
  maximize: "M6.5 6.5h11v11h-11z",
  restore: "M5.5 9h9.5v9.5H5.5zM9 9V5.5h9.5V15H15",
  play: "M8 5l11 7-11 7z",
  pause: "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z",
  next: "M6 5l9 7-9 7zM16.5 5H19v14h-2.5z",
  previous: "M18 5l-9 7 9 7zM5 5h2.5v14H5z",
  shuffle: "M3 7h3c5 0 6 10 11 10h4M3 17h3c2 0 3.300-1.600 4.300-3.500M13.700 10.500C14.700 8.600 15.800 7 17 7h4M18 4l3 3-3 3M18 14l3 3-3 3",
  repeat: "M4 11V9a3 3 0 0 1 3-3h12M16 3l3 3-3 3M20 13v2a3 3 0 0 1-3 3H5M8 21l-3-3 3-3",
  heart: "M12 20s-8-4.700-8-10.500A4.500 4.500 0 0 1 12 7a4.500 4.500 0 0 1 8 2.500C20 15.300 12 20 12 20z",
  queue: "M4 6h16M4 12h9M4 18h9M16 12v8l5-4z",
  lyrics: "M5 6h14M5 11h14M5 16h8",
  volume: "M4 9h4l5-4v14l-5-4H4zM16.500 8.500a5 5 0 0 1 0 7",
  muted: "M4 9h4l5-4v14l-5-4H4zM16 9.500l5 5M21 9.500l-5 5",
  radio: "M12 10.500a1.500 1.500 0 1 0 0 3 1.500 1.500 0 0 0 0-3M8 16a5.500 5.500 0 0 1 0-8M16 8a5.500 5.500 0 0 1 0 8M5 19a10 10 0 0 1 0-14M19 5a10 10 0 0 1 0 14",
  playNext: "M4 6h13M4 12h8M4 18h8M17 12v8M13 16h8",
  save: "M6 4h12v17l-6-4-6 4z",
  import: "M12 3v12M7 10l5 5 5-5M4 16v4h16v-4",
  settings: "M4 7h10M18 7h2M4 17h4M12 17h8M16 4.500v5M10 14.500v5",
  chat: "M4 5h16v11H10l-5 4v-4H4z",
  playback: "M8 5l11 7-11 7z",
  keyboard: "M3 6h18v12H3zM7 10h.010M12 10h.010M17 10h.010M8 14h8",
  info: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 11v5M12 8h.010",
  moon: "M20 14.500A8 8 0 0 1 9.500 4 8 8 0 1 0 20 14.500z",
  download: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 7.500v8M8.500 12l3.500 3.500 3.500-3.500",
  downloaded: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M8 12.500l3 3 5-6",
  speaker: "M7 3h10v18H7zM12 7h.010M12 12a3 3 0 1 0 0 6 3 3 0 0 0 0-6",
  dislike: "M7 14V4H4v10zM7 14l4 7c1.500 0 2.500-1 2.500-2.500V15h4.700a2 2 0 0 0 2-2.300l-1.100-7A2 2 0 0 0 17.100 4H7",
  hide: "M3 12s3-6 9-6 9 6 9 6-3 6-9 6-9-6-9-6M12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5M4 4l16 16",
  listAdd: "M4 6h15M4 11h11M4 16h6M17 13v8M13 17h8",
  listRemove: "M4 6h15M4 11h11M4 16h6M13 17h8",
  pin: "M9 4h6l-1 6 3 4H7l3-4zM12 14v6",
  link: "M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1",
  disc: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
  person: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8M5 20c1-4 4-5.500 7-5.500s6 1.500 7 5.500",
  plus: "M12 5v14M5 12h14",
  grip: "M9 6h.010M15 6h.010M9 12h.010M15 12h.010M9 18h.010M15 18h.010",
};
const SOLID = new Set(["play", "pause", "next", "previous"]);

export function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  if (SOLID.has(name)) svg.classList.add("solid");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

export function setIcon(button, name) {
  button.querySelector("svg")?.remove();
  button.prepend(icon(name));
}

export function iconButton(name, label, action, className = "") {
  return el("button", {
    type: "button",
    className: `icon ${className}`,
    title: label,
    ariaLabel: label,
    onclick: (event) => {
      event.stopPropagation();
      action(event.currentTarget);
    },
  }, icon(name));
}

export function button(label, action, { iconName, className = "" } = {}) {
  return el("button", { type: "button", className: `button ${className}`, onclick: (e) => action(e.currentTarget) },
    iconName && icon(iconName), el("span", { textContent: label }));
}

// A touch screen held in the hand: no tray, no keyboard, nothing to hover with.
// An iPad says it is a Mac, though one with a touch screen.
export const ios = /iPhone|iPad/.test(navigator.userAgent)
  || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
export const phone = ios || /Android/.test(navigator.userAgent);
export const names = (artists) => artists.map((a) => a.name).join(", ");
export const join = (...parts) => parts.filter(Boolean).join(" • ");

// A video's picture is a frame of it, which can show anything: wide, and from
// YouTube's video host. A song has its square album cover.
export const isVideo = (thumbnails = []) =>
  thumbnails.some((t) => t.width > t.height * 1.2 || t.url.includes("i.ytimg.com"));

export function clock(seconds) {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds)) return "";
  const s = Math.floor(seconds);
  const tail = String(s % 60).padStart(2, "0");
  if (s < 3600) return `${Math.floor(s / 60)}:${tail}`;
  return `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${tail}`;
}

// The smallest picture that is still sharp at `size` CSS pixels.
export function art(thumbnails, size) {
  if (!thumbnails?.length) return "";
  const need = Math.ceil(size * window.devicePixelRatio);
  const sorted = [...thumbnails].sort((a, b) => a.width - b.width);
  const fit = sorted.find((t) => t.width >= need);
  if (fit) return fit.url;
  const largest = sorted.at(-1);
  // Google's image host resizes on request: `…=w120-h120-…`.
  return largest.url.replace(/=w(\d+)-h(\d+)/, (_, w, h) => `=w${need}-h${Math.round((need * h) / w)}`);
}

export function picture(thumbnails, size, className = "") {
  const src = art(thumbnails, size);
  return src
    ? el("img", { src, alt: "", loading: "lazy", decoding: "async", className })
    : el("span", { className: `placeholder ${className}` });
}

let toastTimer;
export function toast(message) {
  const node = $("toast");
  node.textContent = message;
  node.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (node.hidden = true), 5000);
}
