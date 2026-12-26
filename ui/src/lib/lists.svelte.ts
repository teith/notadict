// Long lists. What is seen of one is there at once, and the rest comes when there is nothing
// else to do: a slow phone needs a quarter of a second for two hundred dictionaries.
import { tick } from 'svelte';
import { idle } from './later';

/** No row is lower than that. */
const LOW = 46;
/** Nobody throws a list so many screens far. Thousands of rows below that would only take memory. */
const FAR = 30;

/** Where the screen was opened, in pixels from the top of its list. */
let start = 0;
/** About how far down somebody has come since. */
let reached = $state(0);
export function openAt(depth: number) {
  start = reached = depth;
  // Another list on the same screen begins at its top.
  void tick().then(() => (start = 0));
}
export function onscroll(e: Event) {
  const { scrollTop } = e.currentTarget as HTMLElement;
  if (scrollTop > reached + 1000) reached = scrollTop;
}

/** How many rows there may be by now. For a component that comes together with its list. `whole`: in the end all of them. */
export function rows(all: () => number, whole = false) {
  const until = (depth: number) => Math.ceil(depth / LOW);
  let ready = $state(until(start + screen.height));
  $effect(() => {
    if (ready >= (whole ? all() : Math.min(all(), until(reached + FAR * screen.height)))) return;
    let gone = false;
    idle(() => gone || (ready += 40));
    return () => void (gone = true);
  });
  return () => ready;
}
