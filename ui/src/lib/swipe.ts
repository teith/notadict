// A finger that goes sideways over the app itself. Articles are documents of their own
// and tell about theirs in the same words, see frame.js.
//
// A list that comes out by itself is worse than none, so a finger has to mean it:
// 1. It goes the right way from the first moment on. Otherwise the page scrolls as always.
// 2. Nothing is seen until it has gone `start`, and straight enough. The list moves from
//    there on, not from where the finger came down, so that it does not begin with a jump.
// 3. If it turns up or down after all, the list goes back and the page scrolls.
// Whether the list stays is decided in App.svelte when the finger is lifted.
export interface Swipe {
  /** How far, counted from where the list began to move. */
  x: number;
  /** In pixels per millisecond, over the last moment before the end. */
  speed: number;
  end?: boolean;
  /** Where the finger came down, from the left of the window. Not told at the end. */
  from?: number;
}
export interface Rules {
  /** Where the finger must go: 1 to the right, -1 to the left, 0 for both ways. */
  dir: 1 | -1 | 0;
  /** How far, before anything moves. */
  start: number;
  /** How many times farther sideways than up or down. */
  lean: number;
  /** It must come down this close to the side it goes away from; 0 for anywhere. */
  zone: number;
}

/** For `{@attach}`. `id` is the dictionary of the card under the finger, if there is one. */
export const sideways = (tell: (s: Swipe, id?: string) => void, now: () => Rules | undefined) => (el: HTMLElement) => {
  interface Finger { x: number; y: number; held: boolean; told: boolean; on: boolean; trail: [number, number][]; id?: string; rules: Rules; dir: number }
  let finger: Finger | undefined;
  const back = () => {
    if (finger?.told) tell({ x: 0, speed: 0, end: true }, finger.id);
    finger = undefined;
  };
  const start = (e: TouchEvent) => {
    // A second finger means something else: what has begun goes back.
    back();
    const rules = now();
    const t = e.touches[0];
    const on = e.target as HTMLElement;
    if (!rules || e.touches.length > 1 || on.closest('input, [data-still]')) return;
    if (rules.zone && (rules.dir > 0 ? t.clientX : innerWidth - t.clientX) > rules.zone) return;
    finger = { x: t.clientX, y: t.clientY, held: false, told: false, on: false, trail: [], id: on.closest<HTMLElement>('[data-dict]')?.dataset.dict, rules, dir: rules.dir };
  };
  const move = (e: TouchEvent) => {
    if (!finger) return;
    if (e.touches.length > 1) return back();
    const { rules, trail, id } = finger;
    // Where both ways are good, the first movement tells which one it is.
    finger.dir ||= Math.sign(e.touches[0].clientX - finger.x);
    const x = (e.touches[0].clientX - finger.x) * finger.dir, y = Math.abs(e.touches[0].clientY - finger.y);
    if (!finger.held) {
      if (Math.abs(x) < 6 && y < 6) return;
      if (e.defaultPrevented || x < y * 1.2) return void (finger = undefined);
      finger.held = true;
    }
    // One that goes both ways may come back to where it began and beyond.
    if (finger.on ? rules.dir && x < 90 && y > x : y > 8 && y * rules.lean > x) return back();
    if (e.cancelable) e.preventDefault();
    trail.push([e.timeStamp, x]);
    while (trail.length > 2 && e.timeStamp - trail[0][0] > 100) trail.shift();
    finger.on ||= x >= rules.start;
    // Half-way there the list gets ready.
    if (finger.on || (!finger.told && x >= rules.start / 2)) tell({ x: finger.on ? (x - rules.start) * finger.dir : 0, speed: 0, from: finger.x }, id);
    finger.told ||= x >= rules.start / 2;
  };
  const end = (e: TouchEvent) => {
    if (!finger?.on) return back();
    const { rules, trail, id, dir } = finger;
    const from = trail[0], to = trail[trail.length - 1];
    const speed = (to[1] - from[1]) / Math.max(1, e.timeStamp - from[0]);
    finger = undefined;
    tell({ x: (to[1] - rules.start) * dir, speed: speed * dir, end: true }, id);
  };
  el.addEventListener('touchstart', start, { passive: true });
  el.addEventListener('touchmove', move, { passive: false });
  el.addEventListener('touchend', end);
  el.addEventListener('touchcancel', back);
  return () => {
    el.removeEventListener('touchstart', start);
    el.removeEventListener('touchmove', move);
    el.removeEventListener('touchend', end);
    el.removeEventListener('touchcancel', back);
  };
};
