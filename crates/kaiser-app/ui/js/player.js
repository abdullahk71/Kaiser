// The queue and the audio. Knows nothing about the page. On Android, phone.js
// tells the app what is playing so that it carries on out of sight.
import { api } from "./api.js";
import { current, deck, fade, spare, swap } from "./deck.js";
import * as equalizer from "./equalizer.js";
import { library } from "./library.js";
import { offline } from "./offline.js";
import { art, names, toast } from "./dom.js";
import { prefs } from "./prefs.js";
import { seedFor } from "./seed.js";
import * as sleep from "./sleep.js";

const listeners = new Set();
const LEAD = 20; // seconds before the end to get the next song ready
const KEEP = 50; // songs a radio added that stay behind, for going back
const AHEAD = 2; // songs whose addresses are looked up before they are needed

export const player = {
  queue: [],
  index: -1,
  loading: false,
  shuffle: localStorage.getItem("shuffle") === "true",
  repeat: localStorage.getItem("repeat") ?? "off", // off | all | one
  audio: deck,
  get song() { return this.queue[this.index]; },
  get playing() { return this.loading ? wanted : !deck.paused; },
  // Also right for a song brought back from last time and not loaded yet.
  get position() { return current().getAttribute("src") ? deck.currentTime : resumeAt; },
  onChange: (listener) => listeners.add(listener),
};

let attempt = 0; // bumps whenever the current song changes
let wanted = true; // false if paused while the song was still loading
let ordered = null; // the queue before shuffling
let radioToken = null; // continuation of the radio feeding the queue
let queueNumber = 0; // bumps when a different queue starts
let extending = false;
let failures = 0;
let retried = false;
let resumeAt = 0; // where the current song is to start from
let preparing = null; // the song the spare element was last asked to load
let ready = null; // the same, once it has been given its address
let ramp = null; // a fade in progress
const dropped = new Set(); // out of this queue for good, so no radio brings it back
const fromRadio = new WeakSet(); // songs nobody picked

const emit = () => listeners.forEach((listener) => listener());

function shuffled(list) {
  const copy = [...list];
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy;
}

function shuffleUpcoming() {
  ordered = [...player.queue];
  const keep = player.queue.slice(0, player.index + 1);
  player.queue = [...keep, ...shuffled(player.queue.slice(player.index + 1))];
}

// Downloaded songs come from the device.
async function streamFor(videoId) {
  if (offline.has(videoId)) return { url: api.proxied(videoId) };
  return api.stream(videoId);
}

function nextIndex(from, direction) {
  let i = from + direction;
  while (player.queue[i] && !player.queue[i].available) i += direction;
  if (player.queue[i]) return i;
  if (player.repeat !== "all" || !player.queue.length) return -1;
  return direction > 0 ? player.queue.findIndex((s) => s.available) : player.queue.findLastIndex((s) => s.available);
}

// An endless radio must not make an endless queue: what it added and was played
// long ago goes. Songs the listener chose all stay.
function trim() {
  const gone = new Set(player.queue.slice(0, Math.max(0, player.index - KEEP)).filter((s) => fromRadio.has(s)));
  if (!gone.size) return;
  gone.forEach((song) => dropped.add(song.video_id));
  player.queue = player.queue.filter((song) => !gone.has(song));
  ordered &&= ordered.filter((song) => !gone.has(song));
  player.index -= gone.size;
}

// ---- the spare element -----------------------------------------------------

// Points an element at a song. With the equalizer switched off since the
// element was last used, that is a fresh element.
function point(element, videoId, url) {
  const fresh = equalizer.retire(element);
  fresh.src = equalizer.source(fresh, videoId, url);
  return fresh;
}

function empty(element) {
  element.pause();
  element.removeAttribute("src");
  element.load();
}

function discard() {
  preparing = ready = null;
  empty(spare());
}

// The song that will follow without anyone asking for it, if any.
function upcoming() {
  if (player.repeat === "one" || sleep.atEndOfSong()) return -1;
  return nextIndex(player.index, 1);
}

async function prepare() {
  const song = player.queue[upcoming()];
  if (!song || preparing === song) return;
  discard();
  preparing = song;
  try {
    const stream = await streamFor(song.video_id);
    if (preparing !== song) return;
    point(spare(), song.video_id, stream.url).load();
    ready = song;
  } catch {
    // Playing it will say what is wrong.
  }
}

const usable = (song) => !!song && ready === song && !spare().error && spare().readyState >= 2;

// ---- fades -----------------------------------------------------------------

// Calls `step` with 0 to 1 over `seconds`, then `settle`, which also runs if
// something else happens first.
function startRamp(seconds, step, settle) {
  endRamp();
  const from = performance.now();
  const timer = setInterval(() => {
    const done = Math.min(1, (performance.now() - from) / (seconds * 1000));
    step(done);
    if (done >= 1) endRamp();
  }, 50);
  ramp = { timer, settle };
}

function endRamp() {
  if (!ramp) return;
  const { timer, settle } = ramp;
  clearInterval(timer);
  ramp = null;
  settle();
}

function crossfade(seconds) {
  const index = upcoming();
  const song = player.queue[index];
  if (!usable(song)) return;
  const out = current();
  const into = spare();
  preparing = ready = null;
  const number = ++attempt;
  fade(into, 0);
  swap();
  Object.assign(player, { index, loading: false });
  wanted = true;
  retried = false;
  resumeAt = 0;
  into.play().then(
    () => number === attempt && started(song),
    () => number === attempt && start(index));
  // Equal power, so that the two together stay as loud as one.
  startRamp(seconds, (done) => {
    fade(into, Math.sin((done * Math.PI) / 2));
    fade(out, Math.cos((done * Math.PI) / 2));
  }, () => {
    empty(out);
    fade(out, 1);
    fade(into, 1);
  });
  describe(song);
  emit();
}

// The sleep timer ran out: turn down, then pause.
function doze() {
  if (player.loading) {
    wanted = false;
    return emit();
  }
  if (deck.paused) return;
  endRamp();
  const element = current();
  startRamp(5, (done) => fade(element, 1 - done), () => {
    element.pause();
    fade(element, 1);
  });
}
sleep.onExpire(doze);

// ---- playing ---------------------------------------------------------------

function started(song) {
  failures = 0;
  library.addRecent(song);
  prefetch();
  extendRadio();
}

async function load(index, { from = 0, paused = false } = {}) {
  const song = player.queue[index];
  if (!song) return;
  const number = ++attempt;
  endRamp();
  const prepared = !from && usable(song);
  empty(current());
  // Already on the spare element: take that one, and there is no wait.
  if (prepared) swap();
  if (prepared) preparing = ready = null;
  else discard();
  player.index = index;
  player.loading = true;
  wanted = !paused;
  resumeAt = from;
  describe(song);
  emit();
  try {
    if (!prepared) {
      const stream = await streamFor(song.video_id);
      if (number !== attempt) return;
      const element = point(current(), song.video_id, stream.url);
      if (from) element.currentTime = from;
      resumeAt = 0;
    }
    if (wanted) await current().play();
    if (number !== attempt) return;
    player.loading = false;
    emit();
    if (wanted) started(song);
  } catch (error) {
    if (number !== attempt) return;
    api.forgetStream(song.video_id);
    if (!retried) {
      retried = true;
      return load(player.index, { from, paused });
    }
    player.loading = false;
    emit();
    toast(`Could not play “${song.title}”: ${error}`);
    // Skip past one bad song, but do not race through a broken connection.
    const next = nextIndex(player.index, 1);
    if (next >= 0 && ++failures < 3) start(next);
  }
}

function start(index, from = 0) {
  retried = false;
  return load(index, { from });
}

// Look a stream up before it is asked for. One at a time: sweeping the mouse
// down a list must not turn into a burst of requests.
let warming = false;
let waiting = null; // the latest one asked for meanwhile
export async function warm(videoId) {
  if (!prefs.preload || offline.has(videoId)) return;
  if (warming) {
    waiting = videoId;
    return;
  }
  warming = true;
  try {
    await api.stream(videoId);
  } catch {
    // Playing it will say what is wrong.
  }
  warming = false;
  const next = waiting;
  waiting = null;
  if (next) warm(next);
}

// The songs coming up, so that skipping to them is quick too. One after the
// other, as each may be a program to run; skipping on leaves the rest.
async function prefetch() {
  if (!prefs.preload) return;
  const number = attempt;
  let i = player.index;
  for (let n = 0; n < AHEAD && number === attempt; n++) {
    i = nextIndex(i, 1);
    if (i < 0) return;
    const id = player.queue[i].video_id;
    if (!offline.has(id)) await api.stream(id).catch(() => {});
  }
}

// What a radio may add: nothing removed by hand, marked "not interested" or,
// unless asked for, shown with a video's thumbnail.
const welcome = (song) => !dropped.has(song.video_id) && library.recommends({ type: "song", ...song });

// Autoplay: add songs before the queue runs out, from the radio already
// feeding it or else from one started on its last song.
async function extendRadio() {
  if (!prefs.autoplay || extending || !player.queue.length) return;
  const left = player.queue.length - player.index;
  const token = radioToken;
  const seed = player.queue.at(-1);
  if (token ? left > 5 : left > 2 || player.repeat !== "off") return;
  const number = queueNumber;
  extending = true;
  try {
    const page = token ? await api.moreRadio(token) : await api.radio(await seedFor(seed));
    if (number !== queueNumber) return;
    const known = new Set(player.queue.map((s) => s.video_id));
    const fresh = page.items.filter((s) => !known.has(s.video_id) && welcome(s));
    fresh.forEach((song) => fromRadio.add(song));
    player.queue.push(...fresh);
    ordered?.push(...fresh);
    radioToken = fresh.length ? page.continuation : null;
    trim();
    emit();
  } catch {
    // Tried again with the next song.
  } finally {
    extending = false;
  }
}

function newQueue() {
  queueNumber++;
  radioToken = null;
  ordered = null;
  dropped.clear();
}

export function play(songs, index = 0, { shuffle } = {}) {
  if (!songs.length) return;
  if (shuffle !== undefined) setShuffle(shuffle, { apply: false });
  newQueue();
  player.queue = [...songs];
  player.index = shuffle ? Math.floor(Math.random() * songs.length) : index;
  if (!player.queue[player.index].available) player.index = player.queue.findIndex((s) => s.available);
  if (player.shuffle) {
    // The chosen song goes first, so that everything else is still to come.
    ordered = [...player.queue];
    const [first] = player.queue.splice(player.index, 1);
    player.queue = [first, ...shuffled(player.queue)];
    player.index = 0;
  }
  start(player.index);
}

export async function radio(seed) {
  newQueue();
  player.queue = [seed];
  player.index = 0;
  start(0);
  const number = queueNumber;
  try {
    const id = await seedFor(seed);
    const page = await api.radio(id);
    if (number !== queueNumber) return;
    // A song picked under the search box comes without its length; the radio,
    // which starts with that same song, has it.
    const same = page.items.find((s) => s.video_id === seed.video_id);
    seed.duration_seconds ??= same?.duration_seconds ?? null;
    // Not the same music twice, as the video and then as the song.
    const playing = [seed.video_id, id];
    const found = page.items.filter((s) => !playing.includes(s.video_id) && welcome(s));
    found.forEach((song) => fromRadio.add(song));
    player.queue.push(...found);
    radioToken = page.continuation;
    emit();
    if (!player.loading) prefetch();
  } catch (error) {
    toast(`No radio: ${error}`);
  }
}

// The queue of last time, waiting for play to be pressed.
export function adopt(queue, index, at) {
  if (player.index >= 0 || !queue[index]) return;
  player.queue = queue;
  player.index = index;
  resumeAt = at;
  describe(player.song);
  emit();
}

// The queue the phone played on with while the page was closed.
export function resume(queue, index, at, playing) {
  if (!queue[index]) return;
  newQueue();
  player.queue = queue;
  retried = false;
  load(index, { from: at, paused: !playing });
}

export function addNext(song) {
  if (player.index < 0) return play([song]);
  player.queue.splice(player.index + 1, 0, song);
  ordered?.push(song);
  dropped.delete(song.video_id);
  emit();
  toast(`“${song.title}” plays next`);
}

// After what was already picked, ahead of anything a radio added.
export function addLast(song) {
  if (player.index < 0) return play([song]);
  const radioAt = player.queue.findIndex((s, i) => i > player.index && fromRadio.has(s));
  player.queue.splice(radioAt < 0 ? player.queue.length : radioAt, 0, song);
  ordered?.push(song);
  dropped.delete(song.video_id);
  emit();
  toast(`“${song.title}” added to the queue`);
}

function stop() {
  attempt++;
  endRamp();
  discard();
  empty(current());
  Object.assign(player, { index: -1, loading: false });
  resumeAt = 0;
  emit();
}

export function remove(index) {
  const song = player.queue[index];
  if (!song) return;
  const wasCurrent = index === player.index;
  const wasPlaying = player.playing;
  player.queue.splice(index, 1);
  const before = ordered?.indexOf(song) ?? -1;
  if (before >= 0) ordered.splice(before, 1);
  dropped.add(song.video_id);
  if (index < player.index) player.index--;
  if (!player.queue.length) return stop();
  if (!wasCurrent) {
    emit();
    return extendRadio();
  }
  // The one after it takes over, paused if this one was.
  retried = false;
  load(Math.min(index, player.queue.length - 1), { paused: !wasPlaying });
}

export function move(from, to) {
  if (from === to || !player.queue[from] || !player.queue[to]) return;
  const [song] = player.queue.splice(from, 1);
  player.queue.splice(to, 0, song);
  if (player.index === from) player.index = to;
  else if (from < player.index && to >= player.index) player.index--;
  else if (from > player.index && to <= player.index) player.index++;
  emit();
}

export const jump = (index) => start(index);

export function next() {
  const i = nextIndex(player.index, 1);
  if (i >= 0) start(i);
}

export function previous() {
  if (player.position > 4) return seek(0);
  const i = nextIndex(player.index, -1);
  if (i >= 0) start(i);
}

export function seek(seconds) {
  if (!player.song || player.loading) return;
  endRamp();
  if (current().getAttribute("src")) current().currentTime = seconds;
  else resumeAt = seconds;
  emit();
}

export function toggle() {
  if (!player.song) return;
  if (player.loading) wanted = !wanted;
  else if (!current().getAttribute("src")) start(player.index, resumeAt);
  else if (deck.paused) current().play().catch((error) => toast(String(error)));
  else {
    endRamp();
    current().pause();
  }
  emit();
}

export function setShuffle(on, { apply = true } = {}) {
  player.shuffle = on;
  localStorage.setItem("shuffle", on);
  if (apply && player.index >= 0) {
    if (on) shuffleUpcoming();
    else if (ordered) {
      const song = player.song;
      player.queue = ordered;
      player.index = player.queue.indexOf(song);
      ordered = null;
    }
  }
  emit();
}

export function cycleRepeat() {
  player.repeat = { off: "all", all: "one", one: "off" }[player.repeat];
  localStorage.setItem("repeat", player.repeat);
  emit();
}

// A song already playing straight from YouTube has to be loaded again, through
// the app, before the equalizer can touch it.
equalizer.onChange(() => {
  // Switched off, the chain is flat, and each element leaves it at its next song.
  if (!equalizer.state().on || current().crossOrigin) return;
  discard();
  if (player.loading || !player.song || !current().getAttribute("src")) return;
  load(player.index, { from: deck.currentTime, paused: deck.paused });
});

// Heard for half a minute, or half of a short song, counts as a listen.
let counted = 0;
deck.addEventListener("timeupdate", () => {
  const { duration, currentTime, paused } = deck;
  if (counted === attempt || paused || player.loading || !player.song) return;
  if (!(currentTime >= Math.min(30, duration / 2))) return;
  counted = attempt;
  offline.listened(player.song);
});

// Near the end, get the next song ready and, if asked for, fade into it.
deck.addEventListener("timeupdate", () => {
  const { duration, currentTime, paused } = deck;
  const left = duration - currentTime;
  if (!Number.isFinite(left) || paused || player.loading || ramp) return;
  const overlap = prefs.crossfade;
  if (left <= LEAD + overlap && (prefs.preload || overlap)) prepare();
  // Not on a song so short that it would be mostly fade.
  if (overlap && left <= overlap && duration > overlap * 3) crossfade(left);
});

deck.addEventListener("ended", () => {
  if (sleep.atEndOfSong()) {
    sleep.set(0);
    const i = nextIndex(player.index, 1);
    // Waiting, paused, at the next song.
    if (i >= 0) load(i, { paused: true });
    return;
  }
  if (player.repeat === "one") {
    deck.currentTime = 0;
    current().play();
  } else next();
});
deck.addEventListener("play", emit);
deck.addEventListener("pause", emit);
// A URL that dies part way: fetch a fresh one and carry on from the same spot.
deck.addEventListener("error", () => {
  if (player.loading || !current().getAttribute("src") || retried || !player.song) return;
  retried = true;
  api.forgetStream(player.song.video_id);
  load(player.index, { from: deck.currentTime });
});

// Media keys and the system's "now playing" card.
const session = navigator.mediaSession;
function describe(song) {
  document.title = `${song.title} — Kaiser`;
  if (!session) return;
  const src = art(song.thumbnails, 256);
  session.metadata = new MediaMetadata({
    title: song.title,
    artist: names(song.artists),
    album: song.album?.name ?? "",
    artwork: src ? [{ src }] : [],
  });
}
if (session) {
  session.setActionHandler("play", toggle);
  session.setActionHandler("pause", toggle);
  session.setActionHandler("previoustrack", previous);
  session.setActionHandler("nexttrack", next);
  session.setActionHandler("seekto", ({ seekTime }) => seek(seekTime));
}
