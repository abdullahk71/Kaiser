// Which speakers or headphones the music comes out of.
import { api } from "./api.js";
import { setSink } from "./deck.js";
import * as equalizer from "./equalizer.js";

const KEY = "output";
// An empty id is whatever the system uses.
let chosen = JSON.parse(localStorage.getItem(KEY) ?? "null") ?? { id: "", label: "" };

export const supported = "setSinkId" in HTMLMediaElement.prototype;
export const selected = () => chosen;

// The devices to choose from, the system's own choice first.
export async function devices() {
  const list = () => navigator.mediaDevices.enumerateDevices();
  let found = await list();
  if (found.some((d) => d.kind === "audiooutput" && !d.label)) {
    await api.nameOutputs();
    found = await list();
  }
  const outputs = found.filter((d) => d.kind === "audiooutput" && d.label
    && d.deviceId !== "default" && d.deviceId !== "communications");
  return [{ id: "", label: "System default" }, ...outputs.map((d) => ({ id: d.deviceId, label: d.label }))];
}

// With the equalizer's engine in use it is the engine that has to move: an
// element it has taken over may refuse.
async function apply(id) {
  const elements = setSink(id);
  elements.catch(() => {});
  if (!(await equalizer.setSink(id))) await elements;
}

export async function select(device) {
  await apply(device.id);
  chosen = device;
  localStorage.setItem(KEY, JSON.stringify(device));
}

// The chosen device if it is plugged in, the system's otherwise. It stays
// chosen, so that plugging it back in brings the music back to it.
async function follow() {
  if (!chosen.id) return;
  try {
    const list = await devices();
    // By name too, as the webview can give a device a new id.
    const there = list.find((d) => d.id === chosen.id) ?? list.find((d) => d.label === chosen.label);
    if (there) chosen = there;
    await apply(there ? there.id : "");
  } catch {
    // Left on whatever it was.
  }
}

if (supported) {
  navigator.mediaDevices.addEventListener("devicechange", follow);
  follow();
}
