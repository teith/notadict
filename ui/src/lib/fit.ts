import { early, later } from './later';
import { cache, load } from './settings.svelte.ts';

type Fit = [size: number, snug: boolean];
const SIZES: Fit[] = [[11, false], [10, false], [11, true], [10, true], [9, true], [8, true]];
/** What the last bars came to, by their captions. */
const known = load<Record<string, Fit>>('fit', {});

/**
 * Captions of a bar get smaller until they fit. When that is not enough, as with
 * large letters of the system, long ones take room from short ones. They never go
 * away by themselves: that would look as if their switch did not work.
 * Those marked with `data-cap="any"` may be cut: they are words of any length.
 */
export function fit(bar: HTMLElement, width = innerWidth) {
  const captions = [...bar.querySelectorAll<HTMLElement>('[data-cap=""]')];
  const set = ([size, snug]: Fit) => {
    bar.classList.toggle('snug', snug);
    bar.style.fontSize = `${size}px`;
  };
  const of = [width, bar.childElementCount, ...captions.map((x) => x.textContent)].join();
  if (early() && known[of]) {
    set(known[of]);
    // The system may have other letters by now. To look before the first frame is to draw it later.
    return later(() => bar.isConnected && fit(bar, width));
  }
  // scrollWidth is rounded, and half a pixel is enough for an ellipsis.
  const text = document.createRange();
  const cut = () => captions.some((x) => {
    text.selectNodeContents(x);
    return text.getBoundingClientRect().width > x.getBoundingClientRect().width + 0.1;
  });
  const found = SIZES.find((s) => (set(s), !cut())) ?? SIZES[SIZES.length - 1];
  if (String(known[of]) === String(found)) return;
  known[of] = found;
  // Widths and languages that are gone need no place.
  cache('fit', Object.fromEntries(Object.entries(known).slice(-8)));
}
