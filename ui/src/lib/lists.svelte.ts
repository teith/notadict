// Long lists. What is seen of one is there at once, and the rest comes when there is nothing
// else to do: a slow phone needs a quarter of a second for two hundred dictionaries.
import { getContext, untrack } from 'svelte';
import { idle } from './later';

/** No row is lower than that. */
const LOW = 46;
/** Nobody throws a list so many screens far. Thousands of rows below that would only take memory. */
const FAR = 30;

/** About how far down somebody has come, in pixels. */
let reached = $state(0);
export function onscroll(e: Event) {
  const { scrollTop } = e.currentTarget as HTMLElement;
  if (scrollTop > reached + 1000) reached = scrollTop;
}

/** All rows at once, for a way straight to the end. Until the next list begins. */
export const whole = () => void (reached = Infinity);

/** How many rows there may be by now. For a component that comes together with its list. `whole`: in the end all of them. */
export function rows(all: () => number, whole = false) {
  const until = (depth: number) => Math.ceil(depth / LOW);
  // The app tells how far down it opens the screen. The height of the window would have to be measured.
  reached = untrack(getContext<() => number>('depth'));
  let ready = $state(untrack(() => until(reached + screen.height)));
  $effect(() => {
    if (reached === Infinity) return void (ready = Math.max(ready, all()));
    if (ready >= (whole ? all() : Math.min(all(), until(reached + FAR * screen.height)))) return;
    let gone = false;
    idle(() => gone || (ready += 40));
    return () => void (gone = true);
  });
  return () => (reached === Infinity ? all() : ready);
}
