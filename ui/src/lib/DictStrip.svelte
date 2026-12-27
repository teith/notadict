<script lang="ts">
  // Dictionaries of the open word as a row of their icons, with names or without: a tap leads to the article.
  import type { Dict } from './backend';
  import DictIcon from './DictIcon.svelte';
  import { t } from './i18n';
  import { prefs } from './settings.svelte.ts';

  let { dicts, current, coming, dark, low = false, onopen, onmenu }: {
    dicts: Pick<Dict, 'id' | 'name'>[];
    /** The one being read. */
    current: string;
    /** Another word is on its way: until then the icons stay as they are. */
    coming: boolean;
    dark: boolean;
    /** It stands in the block at the bottom. */
    low?: boolean;
    onopen: (id: string) => void;
    onmenu: (id: string) => void;
  } = $props();

  let last: typeof dicts = [];
  let list = $derived(coming ? last : (last = dicts));

  let strip: HTMLElement;
  /** So many icons are asked for. A word may be in two hundred dictionaries, and few look at them all. */
  let near = $state(20);
  const look = () => (near = Math.max(near, Math.ceil(((Math.abs(strip.scrollLeft) + strip.clientWidth) / strip.scrollWidth) * list.length) + 10));

  let before: typeof dicts | undefined;
  $effect(() => {
    const on = strip.querySelector<HTMLElement>(`[data-id="${current}"]`);
    const same = before === list;
    before = list;
    if (on) strip.scrollTo({ left: on.offsetLeft - (strip.clientWidth - on.offsetWidth) / 2, behavior: prefs.reader || !same ? 'auto' : 'smooth' });
  });
</script>

<nav class={{ low, named: prefs.dictNames }} aria-label={t('dictsHere')}>
  <div class="icons" bind:this={strip} onscroll={look}>
    {#each list as d, i (d.id)}
      <button data-id={d.id} class={{ on: d.id === current }} aria-label={d.name} title={d.name} aria-current={d.id === current || undefined}
        onclick={() => onopen(d.id)} oncontextmenu={(e) => { e.preventDefault(); if (!coming) onmenu(d.id); }}><DictIcon id={d.id} name={d.name} {dark} ready={i < near} size={22} />{#if prefs.dictNames}<span dir="auto">{d.name}</span>{/if}</button>
    {/each}
  </div>
</nav>

<style>
  nav {
    flex: none;
    display: flex;
    height: 38px;
    padding: 0 12px 4px;
  }
  .icons {
    position: relative;
    display: flex;
    max-width: 100%;
    border-radius: 12px;
    /* The article is seen behind the bars, but not through the icons. */
    background: var(--m3-surface-high);
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .icons::-webkit-scrollbar {
    display: none;
  }
  button {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 34px;
    border-radius: 12px;
    transition: background-color 0.18s ease;
  }
  button:active {
    background: var(--m3-surface-highest);
  }
  .on {
    background: var(--m3-secondary-container);
  }
  .named button {
    width: auto;
    max-width: 220px;
    padding: 0 12px 0 8px;
    color: var(--m3-on-surface-variant);
    font-size: 13px;
    font-weight: 500;
  }
  span {
    min-width: 0;
    margin-left: 7px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .named .on {
    color: var(--m3-on-secondary-container);
  }
  :global(.reader) .on {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  /* On the block itself. Icons that do not fit end inside of it. */
  .low {
    height: 40px;
    padding: 0 8px 6px;
  }
</style>
