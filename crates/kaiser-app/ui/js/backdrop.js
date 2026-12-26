// The ground of the app: the cover of the song, blurred. It is drawn
// once per song into a very small picture that the screen stretches, so nothing
// is filtered while it is on screen.
import { api } from "./api.js";
import { art } from "./dom.js";
import { offline } from "./offline.js";
import * as theme from "./theme.js";

const SIZE = 64;
const RADIUS = 3; // of each of three box blurs, about the softness of a wide Gaussian
const BRIGHTEST = 72; // of 255, so that white words can be read on any cover

// Two, so that one song's ground can fade in over the last one's.
const layers = [...document.querySelectorAll(".backdrop")];
let front = 0;
let wanted = null; // the song asked for
let drawn = null; // the song whose ground is up, or being made

export function show(song) {
  wanted = song ?? null;
  draw();
}

async function draw() {
  const song = wanted;
  if (!song || song.video_id === drawn) return;
  const id = (drawn = song.video_id);
  try {
    const image = await cover(song);
    if (drawn !== id) return; // another song came meanwhile
    const canvas = layers[1 - front];
    const hue = paint(canvas, image);
    layers[front].classList.remove("on");
    canvas.classList.add("on");
    front = 1 - front;
    theme.setTint(hue);
  } catch {
    // No picture to be had: the ground stays, and is tried again next time.
    if (drawn === id) drawn = null;
  }
}

function load(src) {
  return new Promise((done, failed) => {
    const image = new Image();
    // Without this its pixels could be shown but not read.
    image.crossOrigin = "anonymous";
    image.onload = () => done(image);
    image.onerror = () => failed(new Error("no picture"));
    image.src = src;
  });
}

async function cover(song) {
  if (offline.has(song.video_id)) {
    const local = await load(api.proxied(`${song.video_id}.jpg`)).catch(() => null);
    if (local) return local;
  }
  return load(art(song.thumbnails, 96));
}

// Draws the blurred cover and returns the hue that stands out most in it.
function paint(canvas, image) {
  canvas.width = canvas.height = SIZE;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  const side = Math.min(image.naturalWidth, image.naturalHeight);
  context.drawImage(image, (image.naturalWidth - side) / 2, (image.naturalHeight - side) / 2, side, side,
    0, 0, SIZE, SIZE);
  const picture = context.getImageData(0, 0, SIZE, SIZE);
  const hue = standOut(picture.data);
  for (let pass = 0; pass < 3; pass++) {
    blur(picture.data, 4, SIZE * 4); // along the rows
    blur(picture.data, SIZE * 4, 4); // down the columns
  }
  tone(picture.data);
  context.putImageData(picture, 0, 0);
  return hue;
}

// A box blur of every line: `step` is from one pixel of a line to the next,
// `stride` from one line to the next.
function blur(data, step, stride) {
  const line = new Uint8ClampedArray(SIZE);
  const clamp = (i) => Math.max(0, Math.min(SIZE - 1, i));
  for (let n = 0; n < SIZE; n++) {
    for (let channel = 0; channel < 3; channel++) {
      const start = n * stride + channel;
      for (let i = 0; i < SIZE; i++) line[i] = data[start + i * step];
      let sum = 0;
      for (let i = -RADIUS; i <= RADIUS; i++) sum += line[clamp(i)];
      for (let i = 0; i < SIZE; i++) {
        data[start + i * step] = sum / (2 * RADIUS + 1);
        sum += line[clamp(i + RADIUS + 1)] - line[clamp(i - RADIUS)];
      }
    }
  }
}

// Richer and darker.
function tone(data) {
  for (let i = 0; i < data.length; i += 4) {
    const grey = 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
    const dim = Math.min(0.55, BRIGHTEST / Math.max(grey, 1));
    for (let c = 0; c < 3; c++) data[i + c] = (grey + (data[i + c] - grey) * 1.5) * dim;
  }
}

function standOut(data) {
  const bins = new Array(24).fill(0);
  for (let i = 0; i < data.length; i += 4) {
    const [r, g, b] = [data[i] / 255, data[i + 1] / 255, data[i + 2] / 255];
    const high = Math.max(r, g, b);
    const span = high - Math.min(r, g, b);
    if (span < 0.12) continue;
    const sixth = high === r ? (g - b) / span : high === g ? (b - r) / span + 2 : (r - g) / span + 4;
    bins[Math.floor(((sixth * 60 + 360) % 360) / 15)] += span * span;
  }
  const most = Math.max(...bins);
  // A cover with next to no colour in it gets the app's usual blue.
  return most < 4 ? theme.PLAIN_TINT : bins.indexOf(most) * 15 + 7;
}
