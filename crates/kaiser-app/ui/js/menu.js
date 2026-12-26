// The menu of a song, opened by right click, or by holding it on a phone. It
// belongs to any element that carries the song, or one around it.
import { toggleDownload } from "./cards.js";
import { $, clock, el, icon, join, names, phone, picture, toast } from "./dom.js";
import { library } from "./library.js";
import { offline } from "./offline.js";
import * as playback from "./player.js";
import { current, go } from "./router.js";

const EDGE = 8; // pixels kept clear around the menu
const LINE = "line"; // a divider between two groups

let menu = null; // the one on screen
let before = null; // what had the focus

const link = (song) => `https://music.youtube.com/watch?v=${song.video_id}`;

export function close() {
  if (!menu) return;
  const had = menu.contains(document.activeElement);
  menu.remove();
  menu = null;
  if (had) before?.focus?.({ preventScroll: true });
}

// For the phone's back button: whether there was something of this to close.
export function dismiss() {
  const info = $("info");
  if (info) info.close();
  else if (menu) close();
  else return false;
  return true;
}

// One line. `stay` is for lines that lead to more of the menu.
function item(iconName, label, action, { stay = false, more = stay } = {}) {
  return el("button", {
    type: "button",
    role: "menuitem",
    onclick: () => {
      if (!stay) close();
      action();
    },
  }, icon(iconName), el("span", { textContent: label }), more && el("span", { className: "more" }, icon("chevron")));
}

// Puts lines into the menu, and keeps all of it on the screen.
function fill(lines, at) {
  const shown = [];
  for (const line of lines) {
    if (line === LINE) {
      if (shown.length && shown.at(-1).tagName !== "HR") shown.push(el("hr"));
    } else if (line) shown.push(line); // the rest do not apply to this song
  }
  menu.replaceChildren(...shown);
  menu.at = at;
  const { offsetWidth: width, offsetHeight: height } = menu;
  menu.style.left = `${Math.max(EDGE, Math.min(at.x, window.innerWidth - width - EDGE))}px`;
  menu.style.top = `${Math.max(EDGE, Math.min(at.y, window.innerHeight - height - EDGE))}px`;
  menu.focus({ preventScroll: true });
}

async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast("Link copied");
  } catch {
    toast(`Could not copy. The link is ${text}`);
  }
}

// Every place the song has in the queue, so that it stops now if it is playing.
function takeOut(videoId) {
  for (let i = playback.player.queue.findIndex((s) => s.video_id === videoId); i >= 0;
    i = playback.player.queue.findIndex((s) => s.video_id === videoId)) playback.remove(i);
}

const hiddenEntry = (song) => ({ kind: "song", id: song.video_id, name: `${song.title} — ${names(song.artists)}` });

// Out of suggestions, and no longer held at the front of "Listen again".
async function hide(song) {
  if (library.isPinned(song.video_id)) await library.togglePinned(song);
  await library.toggleHidden(hiddenEntry(song));
}

// Unlike, never suggest again, and drop it from what is playing.
async function dislike(song) {
  if (library.isLiked(song.video_id)) await library.toggleLike(song);
  if (!library.isHidden({ type: "song", ...song })) await hide(song);
  takeOut(song.video_id);
  toast(`“${song.title}” will not be suggested`);
}

async function toggle(change, song, on, off) {
  const had = change.has(song.video_id);
  await change.flip(song);
  toast(had ? off : on);
}

const LIKE = { has: (id) => library.isLiked(id), flip: (song) => library.toggleLike(song) };
const SAVE = { has: (id) => library.isSaved(id), flip: (song) => library.toggleSaved(song) };
const PIN = { has: (id) => library.isPinned(id), flip: (song) => library.togglePinned(song) };

const holding = (song) => library.local.filter((p) => p.songs.some((s) => s.video_id === song.video_id));

async function addTo(name, song) {
  await library.addToLocal(name, song);
  toast(`Added to ${name}`);
}

async function takeFrom(playlist, song) {
  await library.removeFromLocal(playlist.id, song.video_id);
  toast(`Removed from ${playlist.name}`);
  // The page of the playlist itself is not rebuilt by changes.
  const route = current().route;
  if (route.name === "local" && route.id === playlist.id) go(route, { replace: true });
}

const back = (lines) => [item("back", "Back", () => fill(lines(), menu.at), { stay: true, more: false }), LINE];

function addPage(song, lines) {
  const input = el("input", { className: "name", placeholder: "New playlist", ariaLabel: "Name of the new playlist", maxLength: 80 });
  const form = el("form", {
    onsubmit: (event) => {
      event.preventDefault();
      const name = input.value.trim();
      if (!name) return;
      close();
      addTo(name, song);
    },
  }, icon("plus"), input);
  // A phone's keyboard comes up over the lower half, so the box goes to the top.
  const at = phone ? { x: menu.at.x, y: 48 } : menu.at;
  fill([...back(lines), form, ...library.local.map((p) => item("listAdd", p.name, () => addTo(p.name, song)))], at);
}

function linesFor(song, row) {
  const lines = () => linesFor(song, row);
  const queued = row.closest("#queue");
  const liked = library.isLiked(song.video_id);
  const hidden = library.isHidden({ type: "song", ...song });
  const route = current().route;
  const inPlaylists = holding(song);
  const here = route.name === "local" && !queued && inPlaylists.find((p) => p.id === route.id);
  const artists = (song.artists ?? []).filter((a) => a.id);
  const playable = song.available !== false;

  return [
    item("heart", liked ? "Remove like" : "Like song", () => toggle(LIKE, song, "Added to Liked", "Like removed")),
    !hidden && item("dislike", "Dislike song", () => dislike(song)),
    item("hide", hidden ? "Unhide song" : "Hide song", () => {
      if (hidden) library.toggleHidden(hiddenEntry(song));
      else hide(song);
      // A card that can be waved away goes at once.
      if (!hidden && row.querySelector(".dismiss")) row.remove();
      toast(hidden ? "Shown again" : "Hidden from suggestions");
    }),
    item("listAdd", "Add to playlist", () => addPage(song, lines), { stay: true }),
    here ? item("listRemove", "Remove from playlist", () => takeFrom(here, song))
      : inPlaylists.length && item("listRemove", "Remove from playlist", () =>
        fill([...back(lines), ...inPlaylists.map((p) => item("listRemove", p.name, () => takeFrom(p, song)))], menu.at),
      { stay: true }),
    item("save", library.isSaved(song.video_id) ? "Remove from library" : "Save to library",
      () => toggle(SAVE, song, "Saved to library", "Removed from library")),
    item("pin", library.isPinned(song.video_id) ? "Unpin from Listen again" : "Pin to Listen again",
      () => toggle(PIN, song, "Pinned to Listen again", "Unpinned")),
    item("link", "Copy link", () => copy(link(song))),
    playable && item(offline.has(song.video_id) ? "downloaded" : "download",
      offline.has(song.video_id) ? "Remove download" : "Download", () => toggleDownload(song)),
    LINE,
    playable && item("playNext", "Play next", () => playback.addNext(song)),
    playable && item("queue", "Add to queue", () => playback.addLast(song)),
    playable && item("radio", "Start radio", () => playback.radio(song)),
    queued && item("close", "Remove from queue", () => {
      const at = [...$("queue").children].indexOf(row);
      if (at >= 0) playback.remove(at);
    }),
    LINE,
    song.album && item("disc", "Go to album", () => go({ name: "album", id: song.album.id })),
    artists.length === 1 && item("person", "Go to artist", () => go({ name: "artist", id: artists[0].id })),
    artists.length > 1 && item("person", "Go to artist", () =>
      fill([...back(lines), ...artists.map((a) => item("person", a.name, () => go({ name: "artist", id: a.id })))], menu.at),
    { stay: true }),
    item("info", "Song info", () => showInfo(song)),
  ];
}

function showInfo(song) {
  const facts = [
    ["Artist", names(song.artists ?? [])],
    ["Album", song.album?.name],
    ["Length", clock(song.duration_seconds)],
    ["Plays", song.plays],
    ["Explicit", song.explicit ? "Yes" : ""],
    ["On this device", offline.has(song.video_id) ? "Downloaded" : ""],
    ["Video ID", song.video_id],
    ["Link", link(song)],
  ].filter(([, value]) => value);
  const dialog = el("dialog", { id: "info", ariaLabel: "Song info" },
    el("div", { className: "head" },
      picture(song.thumbnails, 72),
      el("div", {}, el("h2", { textContent: song.title }), el("p", { textContent: join(names(song.artists ?? []), song.album?.name) }))),
    el("dl", {}, facts.flatMap(([name, value]) => [el("dt", { textContent: name }), el("dd", { textContent: value })])),
    el("div", { className: "buttons-row" },
      el("button", { type: "button", className: "button", textContent: "Copy link", onclick: () => copy(link(song)) }),
      el("button", { type: "button", className: "button", textContent: "Close", onclick: () => dialog.close() })));
  dialog.onclose = () => dialog.remove();
  // A click beside it, which lands on the dialog itself.
  dialog.onclick = (event) => event.target === dialog && dialog.close();
  document.body.append(dialog);
  dialog.showModal();
}

// The element that stands for a song, going outwards from what was clicked.
function rowOf(target) {
  for (let node = target; node; node = node.parentElement) if (node.song) return node;
  // The bar at the bottom and the full-screen view show the song playing.
  const playing = playback.player.song;
  const now = playing && target.closest(".now, .stage-song");
  if (!now) return null;
  return Object.assign(now, { playing: true });
}

function open(row, x, y) {
  close();
  const song = row.playing ? playback.player.song : row.song;
  before = document.activeElement;
  menu = el("div", { id: "song-menu", role: "menu", ariaLabel: song.title, tabIndex: -1 });
  menu.onkeydown = (event) => {
    // The page's own shortcuts wait while the menu is open.
    event.stopPropagation();
    if (event.key === "Escape") return close();
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const items = [...menu.querySelectorAll("button, input")];
    const at = items.indexOf(document.activeElement);
    items[at < 0 && step < 0 ? items.length - 1 : (at + step + items.length) % items.length].focus();
  };
  document.body.append(menu);
  fill(linesFor(song, row), { x, y });
}

document.addEventListener("contextmenu", (event) => {
  // Text boxes keep the system's menu, for copy and paste; so does marked text.
  if (event.target.closest("input, textarea") || String(window.getSelection())) return;
  event.preventDefault();
  if (event.target.closest("#song-menu, .grip, dialog")) return;
  const row = rowOf(event.target);
  if (!row) return close();
  // From the keyboard there is no pointer to open beside.
  const box = row.getBoundingClientRect();
  const keyboard = !event.clientX && !event.clientY;
  open(row, keyboard ? box.left + 40 : event.clientX, keyboard ? box.bottom : event.clientY);
});

// iOS does not turn a long press into "contextmenu", as Android does.
if (/iPhone|iPad/.test(navigator.userAgent)) {
  let timer = 0;
  let held = false;
  let start;
  const cancel = () => clearTimeout(timer);
  document.addEventListener("touchstart", (event) => {
    cancel();
    held = false;
    if (event.touches.length !== 1) return;
    const [{ clientX, clientY, target }] = event.touches;
    start = { clientX, clientY };
    timer = setTimeout(() => {
      held = true;
      const press = { bubbles: true, cancelable: true, clientX, clientY };
      target.dispatchEvent(new MouseEvent("contextmenu", press));
    }, 500);
  }, { passive: true });
  document.addEventListener("touchmove", ({ touches: [{ clientX, clientY }] }) => {
    if (Math.hypot(clientX - start.clientX, clientY - start.clientY) > 10) cancel();
  }, { passive: true });
  // The finger lifting after a long press is not a tap on what is under it.
  document.addEventListener("touchend", (event) => {
    cancel();
    if (held) event.preventDefault();
  });
  document.addEventListener("touchcancel", cancel);
}

document.addEventListener("pointerdown", (event) => {
  if (menu && !menu.contains(event.target)) close();
}, true);
window.addEventListener("resize", () => {
  // On a phone the keyboard coming up for a new playlist's name is a resize too.
  if (!(phone && menu?.contains(document.activeElement))) close();
});
window.addEventListener("blur", close);
$("content").addEventListener("scroll", close, { passive: true });
