// The pages just behind the one on screen stay built, so that Back is instant
// and does not download anything again. Older ones are built again if reached.
import { $, bone, el, skeleton, toast } from "./dom.js";

const ALIVE = 8; // pages of the way back that are kept built
const stack = [];
const roots = new Map(); // top level sections, built once
const listeners = new Set();
let views = {};

export const onNavigate = (listener) => listeners.add(listener);
export const current = () => stack.at(-1);

export function setViews(table) {
  views = table;
}

// Shaped like the page that is coming: shelves of covers for browsing pages,
// lines of songs for the rest, under a header where there will be one.
function placeholder(name) {
  const many = (count, make) => Array.from({ length: count }, make);
  const words = () => [bone("sk-line"), bone("sk-line short")];
  const title = () => bone("sk-title");
  if (["search", "album", "artist", "playlist"].includes(name)) {
    return skeleton(name === "search" ? title() : bone("sk-hero"),
      many(6, () => el("div", { className: "sk-row" }, bone("sk-thumb"), el("div", {}, words()))));
  }
  const shelf = () => el("div", { className: "sk-shelf" },
    many(8, () => el("div", { className: "sk-card" }, bone("sk-art"), words())));
  return skeleton(many(2, () => [title(), shelf()]).flat());
}

function build(route) {
  const page = el("div", { className: "page" });
  const entry = { route, page, scroll: 0, refresh: null };
  const loading = placeholder(route.name);
  // A view puts up what it has already before it first waits; the placeholder
  // goes below that.
  const view = views[route.name](route, page);
  page.append(loading);
  view
    .then((refresh) => (entry.refresh = refresh ?? null))
    .catch((error) => {
      roots.delete(route.name); // try again next time
      page.append(el("div", { className: "problem" },
        el("p", { textContent: String(error).startsWith("network error")
          ? "Could not connect. Check your internet connection."
          : String(error) }),
        el("button", { type: "button", className: "button", textContent: "Try again", onclick: () => reload(entry) })));
    })
    .finally(() => {
      loading.remove();
      // A page built again goes back to where it was left.
      if (entry.restore && current() === entry) $("content").scrollTop = entry.restore;
      listeners.forEach((listener) => listener());
    });
  return entry;
}

function display(entry, opened = false) {
  const content = $("content");
  content.replaceChildren(entry.page);
  content.scrollTop = entry.scroll;
  $("back").disabled = stack.length < 2;
  entry.refresh?.(opened);
  listeners.forEach((listener) => listener());
}

function remember() {
  if (current()) current().scroll = $("content").scrollTop;
}

function reload(entry) {
  const fresh = build(entry.route);
  stack[stack.indexOf(entry)] = fresh;
  display(current());
}

// Lets go of all but the last `keep` pages of the way back. The top level
// sections are built once and stay.
function lighten(keep) {
  for (const entry of stack.slice(0, -keep)) {
    if (roots.get(entry.route.name) !== entry) entry.page = entry.refresh = null;
  }
}

// The window has been out of sight for a while: only the page on it is kept.
// An import may be running in its page.
export function slim() {
  for (const [name, entry] of roots) {
    if (entry !== current() && name !== "import") roots.delete(name);
  }
  lighten(1);
}

export function go(route, { replace = false } = {}) {
  remember();
  const isRoot = ["home", "explore", "library", "import"].includes(route.name);
  let entry = isRoot ? roots.get(route.name) : null;
  if (!entry) {
    entry = build(route);
    if (isRoot) roots.set(route.name, entry);
  }
  if (replace) stack.pop();
  stack.push(entry);
  if (stack.length > 30) stack.shift();
  lighten(ALIVE);
  display(entry, true);
}

// Drops the pages whose content depends on who is signed in. The import page
// stays: an import may be running in it.
export function forgetPages() {
  const names = ["home", "explore", "library"];
  names.forEach((name) => roots.delete(name));
  const open = current();
  if (!names.includes(open?.route.name)) return;
  reload(open);
  roots.set(open.route.name, current());
}

export function back() {
  if (stack.length < 2) return;
  stack.pop();
  let entry = current();
  if (!entry.page) {
    const fresh = build(entry.route);
    fresh.restore = entry.scroll;
    fresh.scroll = entry.scroll;
    entry = stack[stack.length - 1] = fresh;
  }
  display(entry);
}

export function fail(error) {
  toast(String(error));
}
