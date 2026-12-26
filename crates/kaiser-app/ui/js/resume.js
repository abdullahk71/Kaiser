// The queue and the place in the song, kept for the next time the app opens.
import { adopt, player } from "./player.js";
import { prefs } from "./prefs.js";

const KEY = "resume"; // the songs
const PLACE = "resume-at"; // which of them, and how far in
const BEFORE = 50; // songs already played that are kept
const MOST = 200;

let stored = []; // the songs last written

// The place changes all the time and is small; the songs are written only when
// they are not the same ones.
export function save() {
  if (!prefs.resume || player.index < 0) {
    stored = [];
    localStorage.removeItem(KEY);
    localStorage.removeItem(PLACE);
    return;
  }
  const from = Math.max(0, player.index - BEFORE);
  const queue = player.queue.slice(from, from + MOST);
  if (queue.length !== stored.length || queue.some((song, i) => song !== stored[i])) {
    localStorage.setItem(KEY, JSON.stringify({ queue }));
    stored = queue;
  }
  localStorage.setItem(PLACE, JSON.stringify({ index: player.index - from, at: Math.floor(player.position) }));
}

export function restore() {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY));
    // Earlier versions kept the place along with the songs.
    const place = JSON.parse(localStorage.getItem(PLACE)) ?? saved;
    if (prefs.resume && saved) adopt(saved.queue, place.index, place.at);
  } catch {
    // Something unreadable: start with nothing, as the first time.
  }
  player.onChange(save);
  // The place in the song moves on its own.
  let last = 0;
  player.audio.addEventListener("timeupdate", () => {
    if (Math.abs(player.position - last) < 5) return;
    last = player.position;
    save();
  });
  window.addEventListener("pagehide", save);
}
