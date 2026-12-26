// Two audio elements behaving as one, so that the next song can be got ready,
// and faded in, while this one is still playing. The page reads and listens to
// `deck`; only the player and the equalizer touch the elements themselves.
const elements = [document.getElementById("audio"), document.getElementById("audio-next")];
const fades = new Map(elements.map((element) => [element, 1]));
let active = 0;
let volume = 1;
let muted = false;
let sink = ""; // the output device; empty is the system's

export const current = () => elements[active];
export const spare = () => elements[1 - active];
export const deck = new EventTarget();

const tell = (name) => deck.dispatchEvent(new Event(name));

const EVENTS = ["timeupdate", "durationchange", "emptied", "play", "playing", "pause", "waiting", "ended", "error", "seeked"];
function wire(element) {
  for (const name of EVENTS) element.addEventListener(name, () => element === current() && tell(name));
}
elements.forEach(wire);

// What an element sounds at: the listener's volume, less its place in a fade.
export function fade(element, level) {
  fades.set(element, Math.min(1, Math.max(0, level)));
  element.volume = volume * fades.get(element);
}

function changed() {
  for (const element of elements) {
    fade(element, fades.get(element));
    element.muted = muted;
  }
  tell("volumechange");
}

// A new element in the place of one that is not playing anything.
export function renew(element) {
  const fresh = new Audio();
  fresh.id = element.id;
  fresh.preload = element.preload;
  elements[elements.indexOf(element)] = fresh;
  fades.delete(element);
  wire(fresh);
  fade(fresh, 1);
  fresh.muted = muted;
  if (sink) fresh.setSinkId(sink).catch(() => {});
  element.replaceWith(fresh);
  return fresh;
}

export async function setSink(id) {
  sink = id;
  await Promise.all(elements.map((element) => element.setSinkId(id)));
}

export function swap() {
  active = 1 - active;
  tell("durationchange");
  tell("timeupdate");
}

Object.defineProperties(deck, {
  currentTime: { get: () => current().currentTime, set: (seconds) => (current().currentTime = seconds) },
  duration: { get: () => current().duration },
  paused: { get: () => current().paused },
  readyState: { get: () => current().readyState },
  volume: { get: () => volume, set: (value) => { volume = value; changed(); } },
  muted: { get: () => muted, set: (value) => { muted = value; changed(); } },
});
