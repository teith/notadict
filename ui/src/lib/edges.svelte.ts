// The bars of the system lie over the page. Older WebViews know nothing about them, so the Android
// part tells how high they are, see Windows.kt; elsewhere app.css asks the browser.
import { native } from './backend';
import { load, store } from './settings.svelte.ts';

/** In pixels of the screen. `buttons`: at the bottom there are buttons, not the thin line for gestures. */
export interface Edges {
  top: number;
  bottom: number;
  buttons: boolean;
}

export const edges = $state<Edges>({ top: 0, bottom: 0, buttons: false });

const android = native && /Android/.test(navigator.userAgent);
/** Whether the on-screen keyboard is there. `told`: Android says so itself, elsewhere the height of the window has to do. */
export const keyboard = $state({ up: false, told: android });

export function setEdges(now: Edges) {
  const put = (name: string, px: number) => document.documentElement.style.setProperty(name, `${Math.round((px / devicePixelRatio) * 100) / 100}px`);
  put('--edge-top', now.top);
  put('--edge-bottom', now.bottom);
  Object.assign(edges, now);
  // For the next start. The window of a popup has no such bars.
  if (native && now.top) store('edges', now);
}

if (android) {
  // The answer comes a moment after the first frame, which would jump. A small window over another app has no such bars.
  if (!innerHeight || innerHeight > screen.height * 0.8) setEdges(load<Edges>('edges', { top: Math.round(24 * devicePixelRatio), bottom: 0, buttons: false }));
  Object.assign(window, {
    setEdges(top: number, bottom: number, buttons: boolean) {
      setEdges({ top, bottom, buttons });
    },
    setKeyboard: (up: boolean) => (keyboard.up = up),
  });
}
