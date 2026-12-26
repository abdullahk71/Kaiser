// Songs kept on this device: which there are, the ones waiting to be fetched,
// and the count of listens that decides which to fetch unasked.
import { api } from "./api.js";
import { toast } from "./dom.js";
import { prefs } from "./prefs.js";

const entries = new Map(); // video id → { song, bytes, manual }, newest first
const waiting = new Map(); // video id → { song, manual }
const listeners = new Set();
let working = false;

const emit = () => listeners.forEach((listener) => listener());
// A picture's address without the size asked for.
const bare = (url) => url.split("=w")[0];
const covers = new Map(); // picture address → video id, to stand in without a connection

async function load() {
  const found = await api.offlineList();
  entries.clear();
  covers.clear();
  for (const entry of found) {
    entries.set(entry.song.video_id, entry);
    for (const { url } of entry.song.thumbnails) covers.set(bare(url), entry.song.video_id);
  }
  emit();
}

// One at a time: each is a lookup and then a whole song over the network.
async function work() {
  if (working) return;
  working = true;
  let failures = 0;
  while (waiting.size) {
    const [id, { song, manual }] = waiting.entries().next().value;
    try {
      await api.offlineDownload(song, manual);
      failures = 0;
    } catch (error) {
      if (manual) toast(`Could not download “${song.title}”: ${error}`);
      // Most likely there is no connection; the rest would fail the same way.
      if (++failures >= 3) waiting.clear();
    }
    waiting.delete(id);
    await load().catch(() => {});
  }
  working = false;
}

function download(songs, { manual = true } = {}) {
  for (const song of songs) {
    const has = entries.get(song.video_id);
    if (!song.available || (has && (has.manual || !manual))) continue;
    waiting.set(song.video_id, { song, manual });
  }
  emit();
  work();
}

// Fetches the most heard songs that are not here yet.
async function sync() {
  if (!prefs.keepOffline || !navigator.onLine) return;
  try {
    const wanted = await api.offlinePlan(prefs.keepOffline);
    await load();
    download(wanted, { manual: false });
  } catch {
    // Tried again after the next listen.
  }
}

export const offline = {
  has: (id) => entries.has(id),
  pending: (id) => waiting.has(id),
  get songs() { return [...entries.values()].map((entry) => entry.song); },
  get bytes() { return [...entries.values()].reduce((sum, entry) => sum + entry.bytes, 0); },
  get waiting() { return waiting.size; },
  onChange: (listener) => listeners.add(listener),
  load: () => load().catch((error) => toast(String(error))),
  download,
  sync,
  async remove(id) {
    waiting.delete(id);
    await api.offlineRemove(id).catch((error) => toast(String(error)));
    await offline.load();
  },
  async clear() {
    waiting.clear();
    await api.offlineClear().catch((error) => toast(String(error)));
    await offline.load();
  },
  listened: (song) => api.offlineListened(song).then(sync, () => {}),
};

// A picture that will not load, of a song that is here, is taken from the
// device instead.
document.addEventListener("error", ({ target }) => {
  if (target.tagName !== "IMG") return;
  const id = covers.get(bare(target.src));
  if (id) target.src = api.proxied(`${id}.jpg`);
}, true);

window.addEventListener("online", sync);
