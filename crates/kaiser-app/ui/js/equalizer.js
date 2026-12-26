// A ten band equalizer on Web Audio. The audio element is left alone until it is
// first switched on; from then its sound goes through the filters.
import { api } from "./api.js";
import { renew } from "./deck.js";
import { prefs, setPref } from "./prefs.js";

export const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const LIMIT = 12; // dB either way

export const PRESETS = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "Bass boost": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  "Bass cut": [-6, -5, -4, -2, 0, 0, 0, 0, 0, 0],
  "Treble boost": [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
  Vocal: [-3, -2, -1, 1, 3, 4, 3, 2, 0, -1],
  Rock: [4, 3, 2, 0, -1, -1, 1, 3, 4, 4],
  Pop: [-1, 0, 2, 4, 4, 2, 0, -1, -1, -1],
  Electronic: [5, 4, 1, 0, -2, 1, 0, 2, 4, 5],
};

const listeners = new Set();
let context = null;
let filters = [];
let preamp = null;
let sink = ""; // the output device; empty is the system's

export const onChange = (listener) => listeners.add(listener);
export const state = () => ({ on: false, preset: "Flat", gains: PRESETS.Flat, ...prefs.eq });

export function set(changes) {
  setPref("eq", { ...state(), ...changes });
  apply();
  listeners.forEach((listener) => listener());
}

// Off is every band flat, which leaves the sound as it was.
function apply() {
  if (!context) return;
  const { on, gains } = state();
  const wanted = filters.map((_, i) => (on ? gains[i] : 0));
  wanted.forEach((gain, i) => (filters[i].gain.value = gain));
  // Turned down by the largest boost, so that loud songs do not distort.
  preamp.gain.value = 10 ** (-Math.max(0, ...wanted) / 20);
}

const connected = new Map(); // audio element → where it joins the chain
let idle;

function start() {
  context = new AudioContext({ latencyHint: "playback" });
  preamp = context.createGain();
  filters = BANDS.map((frequency, i) => {
    const filter = context.createBiquadFilter();
    filter.type = i === 0 ? "lowshelf" : i === BANDS.length - 1 ? "highshelf" : "peaking";
    filter.frequency.value = frequency;
    filter.Q.value = 1.4;
    return filter;
  });
  [preamp, ...filters, context.destination].reduce((from, to) => from.connect(to));
  if (sink) context.setSinkId(sink).catch(() => {});
  apply();
}

// With the chain in use, the sound leaves through it and not the elements.
// Says whether the chain is there to be moved.
export async function setSink(id) {
  sink = id;
  if (!context) return false;
  await context.setSinkId(id);
  return true;
}

// There are two audio elements, and each joins the chain once.
function connect(audio) {
  if (!context) start();
  if (connected.has(audio)) return;
  const node = context.createMediaElementSource(audio);
  node.connect(preamp);
  connected.set(audio, node);
  audio.addEventListener("play", () => {
    clearTimeout(idle);
    context?.resume();
  });
  audio.addEventListener("pause", rest);
}

// The audio engine works even on silence, so it is stopped when nothing plays.
function rest() {
  clearTimeout(idle);
  idle = setTimeout(() => {
    if ([...connected.keys()].every((audio) => audio.paused)) context?.suspend();
  }, 2000);
}

// An element cannot leave the chain, so with the equalizer off it is swapped
// for a fresh one before its next song, and the sound goes straight out again.
export function retire(audio) {
  if (state().on || !connected.has(audio)) return audio;
  connected.get(audio).disconnect();
  connected.delete(audio);
  if (!connected.size) {
    context.close();
    context = null;
  }
  return renew(audio);
}

// The address the audio element should load for a song.
export function source(audio, videoId, url) {
  if (!state().on && !connected.has(audio)) {
    audio.removeAttribute("crossorigin");
    return url;
  }
  connect(audio);
  audio.crossOrigin = "anonymous";
  return api.proxied(videoId);
}
