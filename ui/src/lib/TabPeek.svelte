<script lang="ts">
  // A quick swipe over the buttons leads to the next tab. A finger that stays there brings up the tabs, which pass by
  // above the buttons, and the one in the middle opens when it is lifted.
  // The finger tells where they should be, and they get there by themselves from frame to frame: touches come
  // unevenly, and tabs that jumped with each of them would shake.
  import { onMount, untrack } from 'svelte';
  import { backend } from './backend';
  import { language } from './language.svelte.ts';
  import { prefs } from './settings.svelte.ts';
  import type { Swipe } from './swipe';
  import type { Tab } from './tabs';

  let { tabs, tab, swipe, article, onrest, onpick, ondone }: {
    tabs: Tab[];
    /** The one being read. */
    tab: number;
    swipe: Swipe;
    /** What stands still while the tabs are up, and moves without them. */
    article?: HTMLElement;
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
   * A swipe to the next tab and a finger that looks for a tab begin in the same way. So the first one moves the
   * article itself and leads to the next tab only, however long it is. Once the finger has stayed in one place for
   * MOMENT (slower than SLOWLY, in pixels in a millisecond) or is there for LONG, the tabs come up and it goes through
   * them from there on. Fingers slow down before they are lifted, so the moment must not be too short.
   */
  const SLOWLY = 0.12, MOMENT = 170, LONG = 600;
  /** How far the article goes with the finger. */
  const pull = (x: number) => Math.sign(x) * 64 * (1 - Math.exp(-Math.abs(x) / 110));

  const here = untrack(() => tabs.findIndex((t) => t.id === tab)), last = untrack(() => tabs.length - 1);
  /** So far a finger goes from one tab to the next: the more of them, the closer they are. */
  const step = Math.max(30, Math.min(48, 220 / last));
  const turned = language.rtl ? 1 : -1;

  let near = $state(here);
  let gone = $state(false);
  let row: HTMLElement;
  /** Where the tabs are, and how many have gone by without the finger. */
  let at = here, drift = 0;
  let frame = 0, before = 0, held = 0, resting = 0, over = 0;
  /** The tabs are up. */
  let seeks = $state(false);
  /** Where the finger was then, so that no tab is skipped at that moment. */
  let origin = 0;
  let age = 0, slow = 0, lastX = 0;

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
    return clamp(here + ((swipe.x - origin) * turned) / step + drift, 0.2);
  }
  /** Moves the article, at once or in so many milliseconds. */
  function drag(x: number, ms = 0) {
    if (!article || prefs.reader) return;
    article.style.transition = ms ? `transform ${ms}ms ease-out` : 'none';
    article.style.transform = x ? `translateX(${x}px)` : '';
  }
  /** The finger was lifted before the tabs came up. */
  function leap({ x, speed }: Swipe) {
    const way = Math.sign(x), to = here + way * turned;
    // A finger that has come back to where it began is some pixels off by now, see `start` in swipe.ts.
    const far = Math.abs(x) > 36 || (Math.abs(x) > 16 && Math.abs(speed) > 0.3);
    gone = true;
    if (!x || !far || speed * x < 0 || !tabs[to]) {
      drag(0, 160);
      return void (over = window.setTimeout(ondone, 180));
    }
    if (prefs.tickPower) backend.tick(prefs.tickPower);
    const chosen = tabs[to];
    // Not from inside an effect of this component: what Svelte makes there, the page of a word too, dies with it.
    requestAnimationFrame(() => {
      onpick(chosen);
      // The other article comes in from where the finger has pulled it.
      drag(-way * 48);
      requestAnimationFrame(() => requestAnimationFrame(() => drag(0, 180)));
    });
    over = window.setTimeout(ondone, 260);
  }
  function run(now: number) {
    // A late frame may tell a time from before the touch; counted backwards, tabs would jump the wrong way.
    const late = before ? Math.max(0, now - before) : 0, past = Math.min(50, late);
    before = now;
    if (!seeks && late) {
      // By the clock: a busy phone draws few frames.
      age += late;
      slow = Math.abs(swipe.x - lastX) < SLOWLY * late ? slow + late : 0;
      lastX = swipe.x;
      if (slow > MOMENT || age > LONG) {
        seeks = true;
        origin = swipe.x;
        if (prefs.tickPower) backend.tick(prefs.tickPower);
        drag(0, 160);
      } else drag(pull(swipe.x));
    }
    if (!seeks) return void (frame = requestAnimationFrame(run));
    const x = (swipe.from ?? innerWidth / 2) + swipe.x;
    const side = x > innerWidth - EDGE && swipe.x > 0 ? 1 : x < EDGE && swipe.x < 0 ? -1 : 0;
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
    if (!seeks) return leap({ x, speed });
    // Without a way and a speed the swipe was called off.
    const to = x || speed ? goal() : here;
    if (Math.abs(to - near) > HOLD) choose(clamp(Math.round(to)));
    at = near;
    gone = true;
    if (!prefs.reader) row.style.transition = 'transform 0.14s ease-out';
    put();
    // The article is put on the page when this movement is under way already, and cannot be held up by it.
    if (near !== here) requestAnimationFrame(() => requestAnimationFrame(() => onpick(tabs[near])));
    over = window.setTimeout(ondone, prefs.reader ? 50 : 260);
  }

  $effect(() => {
    if (swipe.end) untrack(() => !gone && finish(swipe));
  });
  onMount(() => {
    put();
    if (article && !prefs.reader) article.style.willChange = 'transform';
    frame = requestAnimationFrame(run);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(resting);
      // The next swipe may have begun.
      clearTimeout(over);
      if (article) article.style.transition = article.style.transform = article.style.willChange = '';
    };
  });
</script>

<div class={['peek', { hidden: !seeks, gone, calm: prefs.reader }]} aria-hidden="true">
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
  .hidden {
    display: none;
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
