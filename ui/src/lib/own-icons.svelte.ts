// Pictures that the reader has chosen for dictionaries. Each has a key of its own in the storage: they are small,
// but there may be many, and a start needs only a few.
import { cache, load, store } from './settings.svelte.ts';

const KEY = 'icon:';
/** Twice as large as the largest place for it, for dense screens. */
const SIDE = 96;
const safe = (v: unknown): v is string => typeof v === 'string' && /^data:image\/(png|webp|jpeg);base64,/.test(v);

let version = $state(0);
const known = new Map<string, string>();
/** The picture for a dictionary; empty when the reader has not chosen any. */
export function ownIcon(id: string) {
  void version;
  let src = known.get(id);
  if (src === undefined) known.set(id, (src = load(KEY + id, '')));
  return src;
}
export function dropIcon(id: string) {
  localStorage.removeItem(KEY + id);
  known.delete(id);
  version++;
}
/** Makes a small picture of any that the browser can show. Throws when it cannot, or when there is no room. */
export async function takeIcon(id: string, file: Blob) {
  const url = URL.createObjectURL(file);
  try {
    const image = new Image();
    await new Promise((ok, no) => {
      [image.onload, image.onerror] = [ok, no];
      image.src = url;
    });
    // A drawing may have no size of its own.
    const [w, h] = [image.naturalWidth || SIDE, image.naturalHeight || SIDE], by = SIDE / Math.max(w, h);
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = SIDE;
    const pen = canvas.getContext('2d')!;
    pen.imageSmoothingQuality = 'high';
    pen.drawImage(image, (SIDE - w * by) / 2, (SIDE - h * by) / 2, w * by, h * by);
    // Where there is no WebP it is a PNG.
    store(KEY + id, canvas.toDataURL('image/webp', 0.9));
  } finally {
    URL.revokeObjectURL(url);
  }
  known.delete(id);
  version++;
}

/** For the backup. */
export const packIcons = () => Object.fromEntries(Object.keys(localStorage).filter((k) => k.startsWith(KEY)).map((k) => [k, load(k, '')]));
export function unpackIcons(data: Record<string, unknown>) {
  for (const k in data) if (k.startsWith(KEY) && safe(data[k])) cache(k, data[k]);
}

// The popup is another window.
window.addEventListener('storage', (e) => {
  if (!e.key?.startsWith(KEY)) return;
  known.delete(e.key.slice(KEY.length));
  version++;
});
