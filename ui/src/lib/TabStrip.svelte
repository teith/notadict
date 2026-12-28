<script lang="ts">
  // Open words as tabs of a paper card index.
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import type { Tab } from './tabs';

  import { prefs } from './settings.svelte.ts';

  let { tabs, tab, wide, low = false, onopen, onclose, onnew }: {
    tabs: Tab[];
    tab: number;
    wide: boolean;
    /** It stands in the block at the bottom. */
    low?: boolean;
    onopen: (t: Tab) => void;
    onclose: (t: Tab) => void;
    onnew: () => void;
  } = $props();

  let strip: HTMLElement;
  $effect(() => {
    void tabs.length;
    const on = strip.querySelector<HTMLElement>(`[data-tab="${tab}"]`);
    if (on) strip.scrollTo({ left: on.offsetLeft - (strip.clientWidth - on.offsetWidth) / 2, behavior: prefs.reader ? 'auto' : 'smooth' });
  });
</script>

<div class={['strip', { wide, low }]} bind:this={strip} role="tablist">
  {#each tabs as item (item.id)}
    <div class={['tab', { on: item.id === tab }]} data-tab={item.id}>
      <button class="open" dir="auto" role="tab" aria-selected={item.id === tab} onclick={() => onopen(item)}
        onauxclick={(e) => e.button === 1 && onclose(item)}>{item.word}</button>
      {#if wide || item.id === tab}<button class="x" aria-label={t('tabClose', item.word)} onclick={() => onclose(item)}><Icon name="close" /></button>{/if}
    </div>
  {/each}
  <button class="new" aria-label={t('tabNew')} onclick={onnew}><Icon name="plus" /></button>
</div>

<style>
  .strip {
    flex: none;
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 4px 12px 4px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .tab {
    flex: none;
    display: flex;
    align-items: center;
    max-width: 200px;
    height: 36px;
    border-radius: 12px;
    border: 1px solid transparent;
    /* The article is seen behind the strip, but not through its tabs. */
    background: var(--m3-surface-high);
    color: var(--m3-on-surface-variant);
    transition: background-color 0.18s ease, color 0.18s ease, border-color 0.18s ease;
  }
  .on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .open {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 12px;
    text-align: left;
    font-size: 14px;
    font-weight: inherit;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .x {
    width: 30px;
    height: 100%;
    margin-left: -6px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: inherit;
    opacity: 0.72;
  }
  .x :global(svg) {
    width: 15px;
    height: 15px;
  }
  .wide .tab {
    min-width: 112px;
  }
  .new {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 12px;
    border: 1px solid transparent;
    /* The article is seen behind the strip, but not through its tabs. */
    background: var(--m3-surface-high);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--m3-primary);
    transition: background-color 0.16s ease;
  }
  .new :global(svg) {
    width: 18px;
    height: 18px;
  }
  .new:active {
    background: var(--m3-surface-highest);
  }
  /* On the block itself, like the field there. Tabs that do not fit end inside of it. */
  .low {
    height: 36px;
    margin: 2px 8px 6px;
    padding: 0;
    border-radius: 12px;
  }
  .low .tab:not(.on),
  .low .new:not(:active) {
    background: var(--bg);
  }
</style>
