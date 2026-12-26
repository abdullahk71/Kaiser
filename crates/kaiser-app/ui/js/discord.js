// Keeps Discord told what is playing, if the user has switched that on, in the
// words and with the parts they chose.
import { api } from "./api.js";
import { art, names } from "./dom.js";
import { player } from "./player.js";

// Kaiser's application on Discord. Not a secret: it only names the app.
const CLIENT_ID = "1453429458584207482";
const GAP = 4000; // ms between updates, so that skipping about does not flood Discord
const audio = player.audio;

// How it looks until changed.
const LOOK = {
  line1: "{title}",
  line2: "{artist}",
  line3: "{album}",
  kind: 2, // Discord's activity type: listening
  status: 1, // what the member list shows: the second line, the artist
  art: true,
  time: true,
  button: true,
  label: "YouTube Music",
  links: true,
  support: true,
  paused: false,
};

const saved = { on: false, ...LOOK, ...JSON.parse(localStorage.getItem("discord") ?? "{}") };
// The button's first text was too long for the card, and was saved along with
// everything else by whoever changed any setting.
if (saved.label === "Listen on YouTube Music") saved.label = LOOK.label;
let told = { id: "", song: null }; // what Discord last heard
let status = "";
let watcher = () => {};
let timer;
let sentAt = -GAP;

export const settings = () => ({ ...saved });

export function save(changes) {
  Object.assign(saved, changes);
  localStorage.setItem("discord", JSON.stringify(saved));
  told = { id: "", song: undefined };
  report("");
  update(0);
}

export const resetLook = () => save(LOOK);

// One watcher: the settings page that is on screen.
export function watch(listener) {
  watcher = listener;
  listener(status);
}

function report(text) {
  status = text;
  watcher(text);
}

// A line with the song's own words put in.
function fill(template, song) {
  const values = {
    title: song.title,
    artist: names(song.artists) || "YouTube Music",
    album: song.album?.name ?? "",
  };
  let missing = false;
  const text = template.replace(/\{(title|artist|album)\}/g, (_, key) => {
    missing ||= !values[key];
    return values[key];
  });
  // A part that was empty can leave a dash or a dot hanging.
  return (missing ? text.replace(/^[\s\-–|·:,]+|[\s\-–|·:,]+$/g, "") : text).trim();
}

// The words as they would be shown for `song`, also used for the preview.
export const words = (song) => ({
  details: fill(saved.line1, song),
  state: fill(saved.line2, song),
  hover: fill(saved.line3, song),
});

function wanted() {
  const id = saved.on ? CLIENT_ID : "";
  const song = player.song;
  if (!id || !song || player.loading || (audio.paused && !saved.paused)) return { id, song: null };
  const text = words(song);
  if (audio.paused) text.state = [text.state, "Paused"].filter(Boolean).join(" · ");
  const timed = saved.time && !audio.paused;
  const start = timed ? Math.floor(Date.now() / 1000 - audio.currentTime) : null;
  const length = Math.round(Number.isFinite(audio.duration) ? audio.duration : song.duration_seconds ?? 0);
  return {
    id,
    song: {
      video_id: song.video_id,
      ...text,
      art: saved.art ? art(song.thumbnails, 512) || null : null,
      artist_id: song.artists[0]?.id ?? null,
      album_id: song.album?.id ?? null,
      links: saved.links,
      support: saved.support,
      button: saved.button ? saved.label : null,
      start,
      end: timed && length ? start + length : null,
      kind: saved.kind,
      status: saved.status,
    },
  };
}

// The start time wobbles by a second or so without anything having happened.
function same(a, b) {
  if (a.id !== b.id || !a.song || !b.song) return a.id === b.id && a.song === b.song;
  const rest = ({ start, end, ...song }) => JSON.stringify(song);
  return rest(a.song) === rest(b.song) && Math.abs(a.song.start - b.song.start) <= 2
    && (a.song.end === null) === (b.song.end === null);
}

async function send() {
  const next = wanted();
  if (same(next, told)) return;
  sentAt = performance.now();
  try {
    await api.discordPresence(next.id, next.song);
    told = next;
    if (!next.id) report("");
    else report(next.song ? "Showing on your Discord profile." : "Connected to Discord.");
  } catch (error) {
    // Tried again at the next change, by when Discord may be running.
    report(String(error));
  }
}

function update(delay = 800) {
  clearTimeout(timer);
  timer = setTimeout(send, Math.max(delay, sentAt + GAP - performance.now()));
}

player.onChange(() => update());
for (const event of ["playing", "pause", "seeked", "durationchange", "emptied"]) {
  audio.addEventListener(event, () => update());
}
update(0);
