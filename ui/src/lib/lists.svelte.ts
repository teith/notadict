// Long lists. What is seen of one is there at once, and the rest comes when there is nothing
// else to do: a slow phone needs a quarter of a second for two hundred dictionaries.
import { getContext, untrack } from 'svelte';
import { idle } from './later';

/** No row is lower than that. */
const LOW = 46;

/** How many rows there may be by now. For a component that comes together with its list. */
export function rows(all: () => number) {
  // The app tells how far down it opens the screen. The height of the window would have to be measured.
  let ready = $state(Math.ceil((untrack(getContext<() => number>('depth')) + screen.height) / LOW));
  $effect(() => {
    if (ready >= all()) return;
    let gone = false;
    idle(() => gone || (ready += 40));
    return () => void (gone = true);
  });
  return () => ready;
}
