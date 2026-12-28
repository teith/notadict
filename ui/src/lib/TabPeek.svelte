<script lang="ts">
  // Tabs that pass by above the buttons while a finger goes over them. The one in the middle is going to open.
  import { language } from './language.svelte.ts';
  import { prefs } from './settings.svelte.ts';
  import type { Tab } from './tabs';

  let { tabs, at, gone }: {
    tabs: Tab[];
    /** Which one is in the middle; between two of them while the finger is on its way. */
    at: number;
    /** The finger is lifted. */
    gone: boolean;
  } = $props();

  /** A card and the room beside it, as parts of the width. */
  const WIDE = 64;
  let near = $derived(Math.max(0, Math.min(tabs.length - 1, Math.round(at))));
  /** A card stays near the middle for a while and passes on quickly: which one is chosen is felt, not guessed. */
  let place = $derived(near + 4 * (at - near) ** 3);
  const from = (i: number) => `${i * WIDE + (100 - WIDE) / 2}%`;
</script>

<div class={['peek', { gone, calm: prefs.reader }]} aria-hidden="true">
  <div class="row" style:transform={`translateX(${(language.rtl ? 1 : -1) * place * WIDE}%)`}>
    {#each tabs as item, i (item.id)}
      <!-- Of many tabs only those in sight. -->
      {#if Math.abs(i - near) < 3}
        <div class={['card', { on: i === near }]} style:left={language.rtl ? null : from(i)} style:right={language.rtl ? from(i) : null} style:width={`${WIDE}%`}>
          <div><b dir="auto">{item.word}</b><span dir="auto">{item.gist ?? ''}</span></div>
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
  .peek {
    position: absolute;
    bottom: 100%;
    left: 12px;
    right: 12px;
    height: 104px;
    overflow: hidden;
    border-radius: 28px;
    background: var(--m3-surface-high);
    box-shadow: var(--bar-shadow);
    pointer-events: none;
    animation: come 0.12s ease-out;
  }
  .row {
    position: relative;
    height: 100%;
  }
  .card {
    position: absolute;
    top: 0;
    height: 100%;
    padding: 10px 5px;
  }
  .card div {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 9px 14px;
    border-radius: 18px;
    background: var(--bg);
    opacity: 0.6;
    transition: opacity 0.12s, box-shadow 0.12s;
  }
  .on div {
    opacity: 1;
    box-shadow: inset 0 0 0 2.5px var(--accent);
  }
  b {
    flex: none;
    font-size: 19px;
    line-height: 26px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  span {
    max-height: 36px;
    overflow: hidden;
    font-size: 13px;
    line-height: 18px;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  .gone {
    opacity: 0;
    transition: opacity 0.12s 0.1s;
  }
  .gone .row {
    transition: transform 0.12s ease-out;
  }
  /* Electronic ink shows only what has changed for good. */
  .calm,
  .calm * {
    animation: none;
    transition: none;
  }
  @keyframes come {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
</style>
