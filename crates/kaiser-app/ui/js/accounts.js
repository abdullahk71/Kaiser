// Which accounts are connected, for whoever shows something about them. The
// sign-ins themselves stay in Rust.
import { api } from "./api.js";

export const accounts = {
  spotify: { name: null, client_id: "", redirect: "" },
  google: { name: null, photo: [] }, // YouTube, signed in with Google
  youtube: { name: null, photo: [] }, // YouTube Music, with the browser's cookies
};
const listeners = new Set();

export const onAccounts = (listener) => listeners.add(listener);

// `changed` is true when the user connected or disconnected just now.
export function setAccount(kind, status, { changed = false } = {}) {
  accounts[kind] = status;
  listeners.forEach((listener) => listener(kind, changed));
}

export function loadAccounts() {
  api.spotifyStatus().then((status) => setAccount("spotify", status), () => {});
  api.googleStatus().then((status) => setAccount("google", status), () => {});
  api.youtubeStatus().then((status) => setAccount("youtube", status), () => {});
}
