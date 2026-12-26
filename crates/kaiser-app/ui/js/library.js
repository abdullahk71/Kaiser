// A copy of the library that Rust keeps on disk.
import { api } from "./api.js";
import { isVideo, toast } from "./dom.js";
import { prefs } from "./prefs.js";

let data = { liked: [], recent: [], albums: [], playlists: [], local: [], hidden: [], saved: [], pinned: [] };
const listeners = new Set();

const marked = (kind, id) => data.hidden.some((h) => h.kind === kind && h.id === id);

// Marking an artist also hides what they made.
const byHidden = (artists = []) => artists.some((artist) => data.hidden.some((h) =>
  h.kind === "artist" && (artist.id ? h.id === artist.id : h.name === artist.name)));

let pending = Promise.resolve();

// One change at a time, so that answers cannot arrive out of order. Each brings
// back only the lists it touched, and listeners are told which.
function apply(change) {
  pending = pending.then(async () => {
    try {
      const changed = await change();
      data = { ...data, ...changed };
      listeners.forEach((listener) => listener(Object.keys(changed)));
    } catch (error) {
      toast(String(error));
    }
  });
  return pending;
}

export const library = {
  get liked() { return data.liked; },
  get recent() { return data.recent; },
  get albums() { return data.albums; },
  get playlists() { return data.playlists; },
  get local() { return data.local; },
  get hidden() { return data.hidden; },
  get saved() { return data.saved; },
  get pinned() { return data.pinned; },
  isSaved: (videoId) => data.saved.some((s) => s.video_id === videoId),
  isPinned: (videoId) => data.pinned.some((s) => s.video_id === videoId),
  toggleSaved: (song) => apply(() => api.toggleSaved(song)),
  togglePinned: (song) => apply(() => api.togglePinned(song)),
  toggleHidden: (hidden) => apply(() => api.toggleHidden(hidden)),
  // Whether an entry may be suggested: not hidden, and unless videos are
  // wanted, not one that would show a frame of a video.
  recommends(item) {
    return !this.isHidden(item) && (prefs.videos || !isVideo(item.thumbnails));
  },
  // Whether an entry of a page was marked "not interested".
  isHidden(item) {
    switch (item.type) {
      case "song": return marked("song", item.video_id) || byHidden(item.artists);
      case "artist": return marked("artist", item.id);
      case "album": return marked("album", item.id) || byHidden(item.artists);
      case "playlist": return marked("playlist", item.id);
      default: return false;
    }
  },
  load: () => apply(api.library),
  onChange: (listener) => listeners.add(listener),
  isLiked: (videoId) => data.liked.some((s) => s.video_id === videoId),
  hasAlbum: (id) => data.albums.some((a) => a.id === id),
  hasPlaylist: (id) => data.playlists.some((p) => p.id === id),
  toggleLike: (song) => apply(() => api.toggleLike(song)),
  toggleAlbum: (album) => apply(() => api.toggleAlbum(album)),
  togglePlaylist: (playlist) => apply(() => api.togglePlaylist(playlist)),
  addRecent: (song) => apply(() => api.addRecent(song)),
  addLocal: (name, songs) => apply(() => api.addLocal(name, songs)),
  removeLocal: (id) => apply(() => api.removeLocal(id)),
  addToLocal: (name, song) => apply(() => api.addToLocal(name, song)),
  removeFromLocal: (id, videoId) => apply(() => api.removeFromLocal(id, videoId)),
};
