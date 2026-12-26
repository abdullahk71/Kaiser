// The mark, drawn from a few flat faces so that it can take the accent
// colour: as SVG for the page, and on a canvas for the window's icon. It has no
// background. Coordinates are those of the 1024 px artwork it was traced from.

const VIEW = [183, 192, 640]; // left, top, side of the square around the letter

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

function toHsl(hex) {
  const [r, g, b] = rgb(hex).map((v) => v / 255);
  const high = Math.max(r, g, b);
  const low = Math.min(r, g, b);
  const l = (high + low) / 2;
  const d = high - low;
  if (!d) return [0, 0, l];
  const h = high === r ? (g - b) / d : high === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [(h * 60 + 360) % 360, d / (1 - Math.abs(2 * l - 1)), l];
}

function fromHsl(h, s, l) {
  const channel = (n) => {
    const k = (n + h / 30) % 12;
    return Math.round(255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return `#${[0, 8, 4].map((n) => channel(n).toString(16).padStart(2, "0")).join("")}`;
}

// Every shade comes from the accent. As in the artwork, where blue runs into
// cyan, the light end is a step round the colour wheel. All are mid-toned, so
// that the letter shows on light and dark grounds alike.
export function palette(accent) {
  const [h, s] = toHsl(accent);
  const vivid = Math.min(1, s * 1.25);
  return {
    main: fromHsl(h, vivid, 0.52),
    bright: fromHsl((h + 335) % 360, vivid, 0.54),
    shade: fromHsl(h, vivid * 0.8, 0.32),
  };
}

// A paint is a shade's name, or [x1, y1, x2, y2, from, to] for a gradient.
const across = [191, 0, 701, 0, "bright", "main"];
const falling = [0, 337, 0, 749, "bright", "main"];
const rising = [0, 378, 0, 749, "main", "bright"];

// [outline, paint], back to front.
const FACES = [
  // the depth of each stroke
  ["M377 385L419 425V708L377 749Z", "shade"],
  ["M605 418L646 385V500L620 512H605Z", "shade"],
  ["M605 588L647 625V749L605 708Z", "shade"],
  ["M191 337H302L377 413L323 392H245Z", "shade"],
  // the two uprights and the bar between them
  ["M323 340L377 392V749H323Z", falling],
  ["M646 378H701V517L664 552H593L646 499Z", rising],
  ["M377 552H664L701 588V749H647V625L608 588H377Z", rising],
  ["M415 512H633L593 552H377Z", across],
  // the beam and its folded end
  ["M323 286H669L701 319V366H377L323 312Z", across],
  ["M191 275H323L377 329V413L301 337H191Z", "bright"],
  // the little terminal
  ["M703 275H790L815 300V367L790 392H703L720 375V292Z", "shade"],
  ["M720 292H815V375H720Z", "main"],
];

// The prompt on the terminal.
const PROMPT = "M737 313L757 333L737 353M766 355H797";
const PROMPT_WIDTH = 13;

export function svg(accent) {
  const colours = palette(accent);
  const gradients = [];
  const fill = (paint) => {
    if (typeof paint === "string") return colours[paint];
    const [x1, y1, x2, y2, from, to] = paint;
    const id = `mark-${gradients.length}`;
    gradients.push(`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">`
      + `<stop stop-color="${colours[from]}"/><stop offset="1" stop-color="${colours[to]}"/></linearGradient>`);
    return `url(#${id})`;
  };
  const faces = FACES.map(([d, paint]) => `<path d="${d}" fill="${fill(paint)}"/>`).join("");
  const [left, top, side] = VIEW;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${left} ${top} ${side} ${side}" aria-hidden="true">`
    + `<defs>${gradients.join("")}</defs>${faces}`
    + `<path d="${PROMPT}" fill="none" stroke="#ffffff" stroke-width="${PROMPT_WIDTH}"/></svg>`;
}

export function draw(context, size, accent) {
  const colours = palette(accent);
  const [left, top, side] = VIEW;
  context.setTransform(size / side, 0, 0, size / side, (-left * size) / side, (-top * size) / side);
  context.clearRect(left, top, side, side);
  for (const [d, paint] of FACES) {
    if (typeof paint === "string") context.fillStyle = colours[paint];
    else {
      const [x1, y1, x2, y2, from, to] = paint;
      const gradient = context.createLinearGradient(x1, y1, x2, y2);
      gradient.addColorStop(0, colours[from]);
      gradient.addColorStop(1, colours[to]);
      context.fillStyle = gradient;
    }
    context.fill(new Path2D(d));
  }
  context.strokeStyle = "#ffffff";
  context.lineWidth = PROMPT_WIDTH;
  context.stroke(new Path2D(PROMPT));
}

// The mark as RGBA pixels, which is what a window icon is made of.
export function pixels(accent, size) {
  const canvas = Object.assign(document.createElement("canvas"), { width: size, height: size });
  const context = canvas.getContext("2d");
  draw(context, size, accent);
  return Array.from(context.getImageData(0, 0, size, size).data);
}
