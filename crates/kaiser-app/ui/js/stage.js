// The full-screen "now playing" view: the cover, large, beside lyrics that glide
// along with the song.
import { api } from "./api.js";
import { cache } from "./cache.js";
import { artistLinks } from "./cards.js";
import { $, art, bone, el, icon, skeleton } from "./dom.js";
import { player } from "./player.js";
import { prefs } from "./prefs.js";

const LEAD = 0.25; // seconds a line lights up early, so the glide lands on time
const HANDS_OFF = 4000; // ms the scrolling is left alone after the user touches it
const GLIDE = 170; // ms; smaller follows the song more sharply

const audio = player.audio;
const box = $("stage-lyrics");
const known = cache(30); // video id → the request for its lyrics

let shown = null; // video id on screen
let lines = []; // [{ at, node }], only for timed lyrics
let current = -1;
let position = 0; // where the glide is; scrollTop itself may round
let touched = -HANDS_OFF;
let frame = 0;
let timer; // until the next line is due
let previous = 0;
let closing;

export const isOpen = () => $("stage").classList.contains("open");

export function open() {
  if (!player.song) return false;
  clearTimeout(closing);
  $("stage").hidden = false;
  $("stage").offsetWidth; // so that the slide up is seen to start from below
  $("stage").classList.add("open");
  behind(true);
  refresh();
  stop();
  wake();
  $("stage-close").focus({ preventScroll: true });
  return true;
}

export function close() {
  if (!isOpen()) return;
  $("stage").classList.remove("open");
  behind(false);
  stop();
  // Kept until the slide down has finished.
  closing = setTimeout(() => ($("stage").hidden = true), 300);
}

// The page underneath must not take clicks or keyboard focus meanwhile.
function behind(covered) {
  document.body.classList.toggle("staged", covered);
  for (const id of ["top", "content", "panel"]) $(id).inert = covered;
}

// Called whenever the player changes.
export function refresh() {
  if (!isOpen()) return;
  const song = player.song;
  if (!song) return close();
  if (song.video_id === shown) return;
  shown = song.video_id;

  const large = art(song.thumbnails, 440);
  $("stage-cover").hidden = !large;
  if (large) $("stage-cover").src = large;
  // Blurred anyway, so the small picture will do.
  const small = art(song.thumbnails, 56);
  $("stage-backdrop").hidden = !small;
  if (small) $("stage-backdrop").src = small;
  $("stage-title").textContent = song.title;
  $("stage-artist").replaceChildren(...artistLinks(song.artists));
  load(song);
}

const lyricsFor = (videoId) => known.get(videoId, () => api.lyrics(videoId));

function message(text) {
  box.replaceChildren(el("p", { className: "note", textContent: text }));
}

async function load(song) {
  lines = [];
  current = -1;
  position = box.scrollTop = 0;
  touched = -HANDS_OFF;
  $("stage").classList.remove("bare", "synced");
  box.replaceChildren(skeleton(Array.from({ length: 6 }, () => bone("sk-verse"))));
  try {
    const lyrics = await lyricsFor(song.video_id);
    if (shown !== song.video_id) return;
    if (!lyrics) {
      $("stage").classList.add("bare");
      return message("No lyrics for this song.");
    }
    if (lyrics.lines.length) show(lyrics.lines);
    else {
      box.replaceChildren(
        el("p", { className: "note", textContent: "These lyrics have no timing, so they do not follow the song." }),
        el("p", { className: "plain", textContent: lyrics.text }));
    }
    if (lyrics.source) box.append(el("p", { className: "note", textContent: lyrics.source }));
  } catch (error) {
    if (shown !== song.video_id) return;
    known.forget(song.video_id);
    message(String(error));
  }
}

function show(timed) {
  lines = timed.map(({ start_ms: start, text }) => {
    // Music signs mark the parts without words; an icon says it instead.
    const words = text.replace(/[\u2669-\u266f]/g, "").trim();
    const node = el("button", { type: "button", className: "line" }, words || icon("note"));
    if (!words) node.ariaLabel = "Instrumental";
    node.onclick = () => {
      if (!player.loading) audio.currentTime = start / 1000;
      touched = -HANDS_OFF; // follow again at once
      node.blur(); // or Space would jump back here instead of pausing
    };
    return { at: start / 1000, node };
  });
  $("stage").classList.add("synced");
  box.replaceChildren(...lines.map((line) => line.node));
  wake();
}

function stop() {
  clearTimeout(timer);
  cancelAnimationFrame(frame);
  frame = 0;
}

function wake() {
  clearTimeout(timer);
  if (frame || !isOpen() || !lines.length) return;
  position = box.scrollTop;
  previous = performance.now();
  frame = requestAnimationFrame(follow);
}

// Light the line being sung and ease towards it. Runs once per screen frame
// only while the words are moving, and then sleeps until the next line is due.
function follow(time) {
  frame = 0;
  const elapsed = Math.max(0, Math.min(time - previous, 100));
  previous = time;
  if (!lines.length) return;

  const at = audio.currentTime + LEAD;
  let index = lines.length - 1;
  while (index >= 0 && lines[index].at > at) index--;
  if (index !== current) {
    lines[current]?.node.classList.remove("current");
    lines[index]?.node.classList.add("current");
    current = index;
  }

  if (prefs.follow && time - touched >= HANDS_OFF) {
    const node = lines[Math.max(index, 0)].node;
    const wanted = node.offsetTop + node.offsetHeight / 2 - box.clientHeight * 0.4;
    const target = Math.max(0, Math.min(wanted, box.scrollHeight - box.clientHeight));
    if (Math.abs(target - position) >= 0.5) {
      position += (target - position) * (1 - Math.exp(-elapsed / GLIDE));
      box.scrollTop = position;
      frame = requestAnimationFrame(follow);
      return;
    }
  }
  const next = lines[index + 1];
  if (next && !audio.paused) timer = setTimeout(wake, Math.max(20, (next.at - at) * 1000));
}

// Playing, seeking and time passing are what can move the words.
for (const event of ["play", "playing", "seeked", "timeupdate"]) audio.addEventListener(event, wake);

for (const event of ["wheel", "pointerdown", "touchmove"]) {
  box.addEventListener(event, () => (touched = performance.now()), { passive: true });
}
$("stage-close").onclick = close;
