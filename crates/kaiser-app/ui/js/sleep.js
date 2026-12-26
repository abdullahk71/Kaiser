// The sleep timer: stop after a while, or when the song ends.
let timer;
let until = 0;
let endOfSong = false;
let expire = () => {};
const listeners = new Set();

export const onChange = (listener) => listeners.add(listener);
export const onExpire = (action) => (expire = action);
export const atEndOfSong = () => endOfSong;

// Null while no timer is set.
export function state() {
  if (endOfSong) return { end: true };
  return until ? { minutes: Math.max(1, Math.ceil((until - Date.now()) / 60_000)) } : null;
}

// Minutes from now, "end" for the end of this song, or 0 for never.
export function set(choice) {
  clearTimeout(timer);
  endOfSong = choice === "end";
  until = typeof choice === "number" && choice > 0 ? Date.now() + choice * 60_000 : 0;
  if (until) {
    timer = setTimeout(() => {
      set(0);
      expire();
    }, choice * 60_000);
  }
  listeners.forEach((listener) => listener());
}
