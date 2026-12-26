// The home page built from what you listen to. YouTube's anonymous home page
// only knows which country you are in.
import { api } from "./api.js";
import { cache } from "./cache.js";
import { shelf, typed } from "./cards.js";
import { library } from "./library.js";
import { seedFor } from "./seed.js";

const SEEDS = 3;
const SHELF = 20;

// Answers are kept on disk too, so that Home is there at once the next time.
// One older than FRESH is still shown, and asked for again for the time after.
const STORE = "foryou";
const FRESH = 6 * 3600e3;
const STALE = 7 * 24 * 3600e3; // older than this is not shown at all
const KEPT = 12;

function stored() {
  try {
    return JSON.parse(localStorage.getItem(STORE)) ?? {};
  } catch {
    return {};
  }
}

function keep(key, value) {
  const all = { ...stored(), [key]: { at: Date.now(), value } };
  const newest = Object.entries(all).sort(([, a], [, b]) => b.at - a.at).slice(0, KEPT);
  try {
    localStorage.setItem(STORE, JSON.stringify(Object.fromEntries(newest)));
  } catch {
    // No room: it is only asked for again.
  }
  return value;
}

async function remembered(key, ask) {
  const entry = stored()[key];
  const age = entry ? Date.now() - entry.at : Infinity;
  if (age > STALE) return keep(key, await ask());
  if (age > FRESH) ask().then((value) => keep(key, value), () => {});
  return entry.value;
}

// The same again while the app is open costs nothing, not even a read.
const asked = cache(KEPT);
const once = (key, ask) => asked.get(key, () => remembered(key, ask));

// Imported playlists count only until something has been played or liked:
// one long import would otherwise outweigh everything since.
function history() {
  const own = [...library.recent, ...library.liked];
  return own.length ? own : library.local.flatMap((playlist) => playlist.songs);
}

// The songs to build on: the last one played, then one each by the artists
// heard most. No artist twice.
export function seeds() {
  const songs = history().filter((song) =>
    song.available && song.artists.length && !library.isHidden({ type: "song", ...song }));
  const count = new Map();
  for (const song of songs) {
    const name = song.artists[0].name;
    count.set(name, (count.get(name) ?? 0) + 1);
  }
  const weight = (song) => count.get(song.artists[0].name);
  // The sort is stable: among equals the more recent stays first.
  const ranked = [...songs.slice(0, 1), ...songs.slice(1).sort((a, b) => weight(b) - weight(a))];
  const taken = new Set();
  return ranked
    .filter((song) => !taken.has(song.artists[0].name) && taken.add(song.artists[0].name))
    .slice(0, SEEDS);
}

// Items of several lists in turn, leaving out repeats, what is not to be
// recommended and whatever `skip` holds.
function blend(type, lists, id, skip) {
  const out = [];
  const longest = Math.max(0, ...lists.map((list) => list.length));
  for (let i = 0; i < longest && out.length < SHELF; i++) {
    for (const item of lists.map((list) => list[i])) {
      if (!item || skip.has(id(item)) || !library.recommends({ type, ...item })) continue;
      skip.add(id(item));
      out.push(item);
    }
  }
  return out.slice(0, SHELF);
}

// Shelves for those songs; none if YouTube could not be asked.
export async function forYou(picks) {
  const known = history();
  const heardSongs = new Set(known.map((song) => song.video_id));
  const heardArtists = new Set(known.flatMap((song) => song.artists.map((artist) => artist.id)));
  const ids = picks.map((song) => song.artists[0].id).filter(Boolean);
  const [radios, pages] = await Promise.all([
    Promise.allSettled(picks.map(async (song) => {
      const id = await seedFor(song);
      return once(id, async () => ({ items: (await api.radio(id)).items }));
    })),
    Promise.allSettled(ids.map((id) => once(id, async () => {
      const { related, albums, singles } = await api.artist(id);
      return { related, albums, singles };
    }))),
  ]);
  const artists = pages.filter((page) => page.status === "fulfilled").map((page) => page.value);

  const row = (title, type, lists, id, skip) =>
    shelf(title, typed(type, blend(type, lists, id, skip)), null, { dismiss: true });
  const sections = picks.map((pick, i) => {
    const songs = (radios[i].value?.items ?? []).filter((song) => song.available);
    return row(`More like ${pick.title}`, "song", [songs], (song) => song.video_id, heardSongs);
  });
  sections.splice(1, 0, row("Artists you might like", "artist",
    artists.map((a) => a.related), (artist) => artist.id, heardArtists));
  sections.push(row("From artists you play", "album",
    artists.map((a) => [...a.albums, ...a.singles]), (album) => album.id, new Set()));
  return sections.filter(Boolean);
}
