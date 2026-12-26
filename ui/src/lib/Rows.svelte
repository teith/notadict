<script lang="ts">
  // A long list of words. What is seen is there at once, and the rest comes when there is
  // nothing else to do: a slow phone needs a tenth of a second for five hundred rows.
  import { untrack, type Snippet } from 'svelte';
  import { idle } from './later';

  let { words, depth, row }: {
    words: string[];
    /** How far down the list is to be opened, in pixels. */
    depth: number;
    row: Snippet<[string]>;
  } = $props();

  /** No row is lower than that. */
  const LOW = 46;
  // The height of the window would have to be measured.
  let ready = $state(untrack(() => Math.ceil((depth + screen.height) / LOW)));
  $effect(() => {
    if (ready >= words.length) return;
    let gone = false;
    idle(() => gone || (ready += 40));
    return () => void (gone = true);
  });
</script>

{#each words.slice(0, ready) as w (w)}{@render row(w)}{/each}
