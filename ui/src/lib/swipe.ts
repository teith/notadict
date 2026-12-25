// A finger that goes sideways over the app itself. Articles are documents of their own
// and tell about theirs in the same words, see frame.js.
export interface Swipe {
  /** How far from where the finger came down. */
  x: number;
  /** In pixels per millisecond, at the end. */
  speed: number;
  end?: boolean;
}

/** For `{@attach}`. `id` is the dictionary of the card under the finger, if there is one. */
export const sideways = (tell: (s: Swipe, id?: string) => void) => (el: HTMLElement) => {
  let from: { x: number; y: number; at: number; by: number; on: boolean; id?: string } | undefined;
  const start = (e: TouchEvent) => {
    // A second finger means something else: what has begun goes back.
    if (from?.on) tell({ x: 0, speed: 0, end: true }, from.id);
    const t = e.touches[0];
    const on = e.target as HTMLElement;
    from = e.touches.length > 1 || on.closest('input, [data-still]') ? undefined
      : { x: t.clientX, y: t.clientY, at: e.timeStamp, by: 0, on: false, id: on.closest<HTMLElement>('[data-dict]')?.dataset.dict };
  };
  const move = (e: TouchEvent) => {
    if (!from) return;
    const x = e.touches[0].clientX - from.x, y = e.touches[0].clientY - from.y;
    if (!from.on) {
      if (Math.abs(x) < 8 && Math.abs(y) < 8) return;
      if (e.touches.length > 1 || Math.abs(x) < Math.abs(y) * 1.4) return void (from = undefined);
      from.on = true;
    }
    if (e.cancelable) e.preventDefault();
    from.by = x;
    tell({ x, speed: 0 }, from.id);
  };
  const end = (e: TouchEvent) => {
    if (from?.on) tell({ x: e.type === 'touchend' ? from.by : 0, speed: from.by / Math.max(1, e.timeStamp - from.at), end: true }, from.id);
    from = undefined;
  };
  el.addEventListener('touchstart', start, { passive: true });
  el.addEventListener('touchmove', move, { passive: false });
  el.addEventListener('touchend', end);
  el.addEventListener('touchcancel', end);
  return () => {
    el.removeEventListener('touchstart', start);
    el.removeEventListener('touchmove', move);
    el.removeEventListener('touchend', end);
    el.removeEventListener('touchcancel', end);
  };
};
