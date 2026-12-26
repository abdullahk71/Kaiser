// Where the system's title bar is turned off (Windows), the app draws the
// window's three buttons itself. Dragging is done by the elements marked
// `data-tauri-drag-region`, and a double click on one maximizes.
import { api } from "./api.js";
import { el, icon, iconButton, phone } from "./dom.js";

async function build() {
  const frame = api.frame();
  if (await frame.isDecorated()) return;

  const size = iconButton("maximize", "Maximize", () => frame.toggleMaximize());
  const bar = el("div", { id: "winbar" },
    iconButton("minimize", "Minimize", () => frame.minimize()),
    size,
    iconButton("close", "Close", () => frame.close(), "shut"));
  document.body.append(bar);
  document.documentElement.classList.add("framed");

  // The middle button says what it will do next.
  let large = false;
  const show = async () => {
    const now = await frame.isMaximized();
    if (now === large) return;
    large = now;
    size.replaceChildren(icon(now ? "restore" : "maximize"));
    size.title = now ? "Restore" : "Maximize";
    size.setAttribute("aria-label", size.title);
  };
  window.addEventListener("resize", show);
  show();
}

if (!phone) build();
