<script lang="ts" generics="T">
  // The rows of a long list, see lists.svelte.ts.
  import type { Snippet } from 'svelte';
  import { rows } from './lists.svelte';

  let { items, id, row }: { items: readonly T[]; id: (item: T) => string; row: Snippet<[T]> } = $props();

  const ready = rows(() => items.length);
</script>

{#each items.slice(0, ready()) as item (id(item))}{@render row(item)}{/each}
