<script lang="ts">
  // Tabs that pass by above the buttons while a finger goes over them. The one in the middle opens when it is lifted.
  // The finger tells where they should be, and they get there by themselves from frame to frame: touches come
  // unevenly, and tabs that jumped with each of them would shake.
  import { onMount, untrack } from 'svelte';
  import { backend } from './backend';
  import { language } from './language.svelte.ts';
  import { prefs } from './settings.svelte.ts';
  import type { Swipe } from './swipe';
  import type { Tab } from './tabs';

  let { tabs, tab, swipe, onrest, onpick, ondone }: {
    tabs: Tab[];
    /** The one being read. */
    tab: number;
    swipe: Swipe;
    /** The finger stays at a tab: how its article begins is of use now. */
    onrest: (t: Tab) => void;
    onpick: (t: Tab) => void;
    ondone: () => void;
  } = $props();

  /** The room of one tab, as a part of the width. */
  const WIDE = 31;
  /** So near to the edge of the screen tabs go on by themselves, faster and faster: so many of them in a second. */
  const EDGE = 40, SLOW = 5, FAST = 16;
  /** The next tab is chosen a little beyond the middle between two, or a finger that rests there would choose them in turn. */
  const HOLD = 0.6;
  /**
   * A swipe to the next tab and a finger that looks for a tab go the same way. The first never stops and is soon over:
   * until the finger has been slower than this (pixels in a millisecond) for a moment, or stays too long for a swipe,
   * it leads to the next tab and no farther, however long it is.
   */
  const SLOWLY = 0.25, MOMENT = 80, LONG = 450;

  const here = untrack(() => tabs.findIndex((t) => t.id === tab)), last = untrack(() => tabs.length - 1);
  /** So far a finger goes from one tab to the next: the more of them, the closer they are. */
  const step = Math.max(30, Math.min(48, 220 / last));
  const turned = language.rtl ? 1 : -1;

  let near = $state(here);
  let gone = $state(false);
  let row: HTMLElement;
  /** Where the tabs are, and how many have gone by without the finger. */
  let at = here, drift = 0;
  let frame = 0, before = 0, held = 0, resting = 0;
  let seeks = false, age = 0, slow = 0, lastX = 0;

  const clamp = (x: number, by = 0) => Math.max(-by, Math.min(last + by, x));
  const put = () => (row.style.transform = `translateX(${turned * at * WIDE}%)`);
  function choose(to: number) {
    if (to === near) return;
    near = to;
    if (prefs.tickPower) backend.tick(prefs.tickPower);
    clearTimeout(resting);
    resting = window.setTimeout(() => onrest(tabs[near]), 140);
  }
  /** Where the finger wants the tabs. */
  function goal() {
    const by = (swipe.x * turned) / step;
    return clamp(here + (seeks ? by + drift : Math.max(-1, Math.min(1, by))), 0.2);
  }
  function run(now: number) {
    // A late frame may tell a time from before the touch; counted backwards, tabs would jump the wrong way.
    const past = before ? Math.max(0, Math.min(50, now - before)) : 0;
    before = now;
    if (!seeks && past) {
      age += past;
      slow = Math.abs(swipe.x - lastX) < SLOWLY * past ? slow + past : 0;
      lastX = swipe.x;
      seeks = slow > MOMENT || age > LONG;
    }
    const x = (swipe.from ?? innerWidth / 2) + swipe.x;
    const side = !seeks ? 0 : x > innerWidth - EDGE && swipe.x > 0 ? 1 : x < EDGE && swipe.x < 0 ? -1 : 0;
    held = side ? held + past : 0;
    // Not beyond the last one, or the way back would begin late.
    if (side && goal() === clamp(goal())) drift += (side * turned * Math.min(FAST, SLOW + held / 120) * past) / 1000;
    const to = goal();
    at = prefs.reader ? near : at + (to - at) * (1 - Math.exp(-past / 45));
    if (Math.abs((prefs.reader ? to : at) - near) > HOLD) choose(clamp(Math.round(prefs.reader ? to : at)));
    put();
    frame = requestAnimationFrame(run);
  }
  function finish({ x, speed }: Swipe) {
    cancelAnimationFrame(frame);
    // Without a way and a speed the swipe was called off.
    const to = x || speed ? goal() : here;
    if (Math.abs(to - near) > HOLD) choose(clamp(Math.round(to)));
    // A short quick swipe leads to the next one, as in browsers.
    if (near === here && Math.abs(speed) > 0.3 && speed * x > 0) choose(clamp(here + Math.sign(x) * turned));
    at = near;
    gone = true;
    if (!prefs.reader) row.style.transition = 'transform 0.14s ease-out';
    put();
    // The article is put on the page when this movement is under way already, and cannot be held up by it.
    if (near !== here) requestAnimationFrame(() => requestAnimationFrame(() => onpick(tabs[near])));
    setTimeout(ondone, prefs.reader ? 50 : 260);
  }

  $effect(() => {
    if (swipe.end) untrack(() => !gone && finish(swipe));
  });
  onMount(() => {
    put();
    frame = requestAnimationFrame(run);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(resting);
    };
  });
</script>

<div class={['peek', { gone, calm: prefs.reader }]} aria-hidden="true">
  <div class="what"><b dir="auto">{tabs[near]?.word}</b><span dir="auto">{tabs[near]?.gist || '\u00a0'}</span></div>
  <div class="row" bind:this={row}>
    {#each tabs as item, i (item.id)}
      <!-- Of many tabs only those in sight. -->
      {#if Math.abs(i - near) < 5}
        {const from = $derived(`${i * WIDE + (100 - WIDE) / 2}%`)}
        <div class={['tab', { on: i === near }]} style:left={language.rtl ? null : from} style:right={language.rtl ? from : null} style:width={`${WIDE}%`}><span><b dir="auto">{item.word}</b></span></div>
      {/if}
    {/each}
  </div>
</div>

<style>
  /* Android makes letters larger with the text size of the system, and heights of lines with them, but not boxes:
     so no line has a height in pixels here. */
  .peek {
    position: absolute;
    bottom: 100%;
    left: 12px;
    right: 12px;
    overflow: hidden;
    border-radius: 28px;
    background: var(--m3-surface-high);
    box-shadow: var(--bar-shadow);
    pointer-events: none;
    animation: come 0.12s ease-out;
  }
  .what {
    padding: 11px 20px 3px;
  }
  b,
  .what span,
  .tab b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .what b {
    font-size: 20px;
    line-height: 1.3;
  }
  .what span {
    font-size: 13px;
    line-height: 1.5;
    color: var(--dim);
  }
  .row {
    position: relative;
    height: 54px;
    will-change: transform;
  }
  .tab {
    position: absolute;
    top: 4px;
    padding: 0 4px;
  }
  .tab span {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 38px;
    padding: 0 10px;
    border-radius: 12px;
    background: var(--bg);
    color: var(--m3-on-surface-variant);
    font-size: 14px;
    transition: background-color 0.1s, color 0.1s;
  }
  .tab b {
    line-height: 1.3;
    font-weight: inherit;
  }
  .on span {
    background: var(--accent);
    color: var(--on-accent);
  }
  .gone {
    opacity: 0;
    transition: opacity 0.12s 0.13s;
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
