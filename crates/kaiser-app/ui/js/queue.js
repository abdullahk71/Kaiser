// The "Up next" panel: the queue, with songs taken out or dragged elsewhere.
import { songRow } from "./cards.js";
import { $, el, icon, iconButton } from "./dom.js";
import * as playback from "./player.js";

const EDGE = 40; // pixels from the top or bottom at which a drag scrolls

let shown = null; // what the rows were built from
let dragging = false;

function unchanged() {
  const { queue, index } = playback.player;
  return shown && shown.index === index && shown.queue.length === queue.length
    && queue.every((song, i) => song === shown.queue[i]);
}

export function render() {
  // Rebuilding on every play or pause would lose the scroll position, and in
  // the middle of a drag the row being dragged.
  if (dragging || unchanged()) return;
  const { queue, index } = playback.player;
  shown = { queue: [...queue], index };
  $("queue").replaceChildren(...queue.map(row));
  if (!queue.length) $("queue").append(el("p", { className: "empty", textContent: "The queue is empty." }));
}

function move(from, to) {
  playback.move(from, to);
  render();
}

function row(song, i) {
  const node = songRow(song, () => playback.jump(i), { actions: false });
  const grip = el("span", { className: "grip", title: "Drag to reorder" }, icon("grip"));
  grip.onclick = (event) => event.stopPropagation();
  grip.onpointerdown = (event) => drag(event, node, i);
  node.prepend(grip);
  node.append(iconButton("close", "Remove from queue", () => {
    playback.remove(i);
    render();
  }, "remove"));
  node.tabIndex = 0;
  node.addEventListener("keydown", (event) => {
    const step = event.altKey && { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step) {
      event.preventDefault();
      move(i, i + step);
      $("queue").children[i + step]?.focus();
    } else if (event.key === "Delete") {
      playback.remove(i);
      render();
      $("queue").children[i]?.focus();
    }
  });
  return node;
}

// Pointer events rather than drag and drop, which also works by touch.
function drag(event, node, from) {
  if (event.button) return;
  event.preventDefault();
  event.stopPropagation();
  const grip = event.currentTarget;
  const box = $("queue");
  let to = from;
  grip.setPointerCapture(event.pointerId);
  dragging = true;
  node.classList.add("dragging");

  const mark = (rows) => rows.forEach((other, i) => {
    other.classList.toggle("above", i === to && to < from);
    other.classList.toggle("below", i === to && to > from);
  });
  grip.onpointermove = ({ clientY }) => {
    const frame = box.getBoundingClientRect();
    if (clientY < frame.top + EDGE) box.scrollTop -= 12;
    else if (clientY > frame.bottom - EDGE) box.scrollTop += 12;
    const rows = [...box.children];
    const under = rows.findIndex((other) => clientY < other.getBoundingClientRect().bottom);
    to = under < 0 ? rows.length - 1 : under;
    mark(rows);
  };
  const finish = (drop) => {
    grip.onpointermove = grip.onpointerup = grip.onpointercancel = null;
    dragging = false;
    node.classList.remove("dragging");
    for (const other of box.children) other.classList.remove("above", "below");
    if (drop) playback.move(from, to);
    render();
  };
  grip.onpointerup = () => finish(true);
  grip.onpointercancel = () => finish(false);
}
