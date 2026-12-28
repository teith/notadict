<script lang="ts">
  // The words of one dictionary beside its article: all of them, like the edge of a paper
  // one, or those that belong together with the word being read.
  import { tick, untrack } from 'svelte';
  import { backend, type Dict } from './backend';
  import DictIcon from './DictIcon.svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import RelatedWords from './RelatedWords.svelte';
  import { language } from './language.svelte';
  import { prefs, tiedSeen } from './settings.svelte.ts';

  let { dicts, dict = $bindable(), word, names, meant, reached, width, sizing, most, lined, dark, below, onsize, onname, onopen, onapart, onfail }: {
    /** Those that can be leafed through. */
    dicts: Dict[];
    /** Id of the one whose words are here. */
    dict: string;
    /** The one being read, as this dictionary writes it. */
    word: string;
    /** What else that may be there, and the word itself; missing while it is looked up. */
    names?: string[];
    /** The reader has said which of them it is. */
    meant: boolean;
    /** Id of the one whose article the reader has scrolled to. */
    reached: string;
    /** Of the panel, in pixels, and what it would be while a finger moves its edge. */
    width: number;
    sizing?: number;
    /** It gets no wider than that. */
    most: number;
    /** The panel waits for the end, and only a line follows the finger. */
    lined: boolean;
    dark: boolean;
    /** How much of the list the bar at the bottom covers. */
    below: number;
    /** The edge was moved by so much since it was touched; without a number nothing comes of it. */
    onsize: (by?: number, end?: boolean) => void;
    /** Another of `names` is meant. */
    onname: (name: string) => void;
    onopen: (word: string) => void;
    /** In a tab of its own. */
    onapart: (word: string, e: Event) => void;
    onfail: (e: unknown) => void;
  } = $props();

  /** How many words come at a time. */
  const PIECE = 120;

  let list = $state<HTMLElement>()!;
  let words = $state.raw<[number, string][]>([]);
  let count = $state(0);
  /** Number of the word being read. */
  let at = $state(-1);
  let next: number | null = null;
  /** Where the list is, from 0 to 1. */
  let part = $state(0);
  let held = $state(false);
  let hint = $state('');
  let choosing = $state(false);
  /** Related words are seen, not all of them. */
  let tied = $derived(tiedSeen());
  /** One list needs no switch. */
  let both = $derived(prefs.panelWords && prefs.panelTied);
  let chosen = $derived(dicts.find((d) => d.id === dict));
  /** The dictionary and the word that the list was brought to, or that was touched in it. */
  let stands = '';
  const target = (word: string) => `${dict}\n${word}`;
  let asked = 0;
  let busy = false;
  // What is still on its way has nowhere to go once the list is closed.
  $effect(() => () => void asked++);

  /** Another place of the dictionary, with `middle` or the word itself in the middle of the screen. */
  async function show(where: { word: string } | { middle: number }) {
    const mine = ++asked;
    // Nothing is added to the old place meanwhile.
    busy = true;
    const args = 'word' in where ? where : { from: Math.max(0, where.middle - PIECE / 2) };
    const r = await backend.call('neighbours', { id: dict, ...args, limit: PIECE }).catch(onfail);
    if (mine !== asked) return;
    busy = false;
    if (!r) return;
    [words, next, count] = [r.words, r.next, r.count];
    if ('word' in where) at = r.found ? r.at! : -1;
    const middle = 'word' in where ? r.at! : where.middle;
    await tick();
    if (mine !== asked) return;
    const i = words.findIndex((w) => w[0] >= middle);
    bring(i < 0 ? words.length - 1 : i);
    place();
    // The ends of the dictionary, or a screen taller than one piece.
    void more();
  }
  /** The height that is not behind the bar at the bottom. */
  const seen = () => list.clientHeight - below;
  const row = (i: number) => list.children[i] as HTMLElement | undefined;
  function bring(i: number) {
    const el = row(i);
    if (el) list.scrollTop = el.offsetTop - (seen() - el.offsetHeight) / 2;
  }
  /** Adds words above and below before they are needed. */
  async function more() {
    if (busy || held || !words.length) return;
    const room = 800;
    const down = next !== null && list.scrollHeight - list.scrollTop - list.clientHeight < room;
    const up = !down && words[0][0] > 0 && list.scrollTop < room;
    if (!down && !up) return;
    busy = true;
    const mine = asked;
    const first = words[0];
    const from = down ? next! : Math.max(0, first[0] - PIECE);
    const r = await backend.call('neighbours', { id: dict, from, limit: PIECE }).catch(onfail);
    if (mine !== asked) return;
    busy = false;
    if (!r) return;
    if (down) {
      words = [...words, ...r.words];
      next = r.next;
    } else {
      const above = r.words.filter((w) => w[0] < first[0]);
      // Several entries of one word may lie on both sides.
      if (above.length && above[above.length - 1][1] === first[1]) words = words.slice(1);
      const height = list.scrollHeight;
      words = [...above, ...words];
      await tick();
      if (mine !== asked) return;
      list.scrollTop += list.scrollHeight - height;
    }
    void more();
  }

  /** Index of the word at a height of the list. */
  function rowAt(y: number) {
    let a = 0, b = words.length - 1;
    while (a < b) {
      const m = (a + b + 1) >> 1;
      if (row(m)!.offsetTop <= y) a = m; else b = m - 1;
    }
    return a;
  }
  /** Tells the handle where the list is. */
  function place() {
    if (held || !words.length) return;
    const from = words[rowAt(list.scrollTop)][0], to = words[rowAt(list.scrollTop + seen())][0];
    // Without the height of the screen the end would never be reached.
    part = count > to - from + 1 ? Math.min(1, from / (count - 1 - (to - from))) : 0;
  }
  function onscroll() {
    // The browser tells of it with the next frame, and the list may be closed by then.
    if (!list) return;
    place();
    void more();
  }

  $effect(() => {
    const to = target(word);
    // Out of sight the list waits, and comes to the word when it is seen again.
    if (tied) return;
    untrack(() => {
      if (to === stands) return;
      const here = stands.startsWith(target(''));
      stands = to;
      const i = here ? words.findIndex((w) => w[1] === word) : -1;
      if (i < 0) return void show({ word });
      // What was asked for before leads elsewhere.
      asked++;
      busy = false;
      at = words[i][0];
      bring(i);
    });
  });

  // Related words are those of the article being read. All words stay with their dictionary:
  // nobody leafs through a list that changes by itself.
  /** The place that was followed last, or that a dictionary was chosen at. */
  let followed = untrack(() => reached);
  /** The list goes on while its words are read one by one. */
  let along = $state(false);
  /** Another article was read meanwhile. */
  let passed = false;
  /** So long an article has to stay, in ms: others are only passed on the way. */
  const STAY = 400;
  function keepUp() {
    if (reached === followed) return;
    followed = reached;
    passed = along;
    if (!along && dicts.some((d) => d.id === reached)) dict = reached;
  }
  $effect(() => {
    if (!tied || choosing) return;
    // Another word, and nothing of it has been read yet.
    if (!reached) return void ([followed, passed] = ['', false]);
    const timer = setTimeout(keepUp, STAY);
    return () => clearTimeout(timer);
  });
  function turn(name: 'kindWords' | 'related') {
    if (passed) followed = '';
    along = passed = false;
    if (name === 'related') keepUp();
    prefs.panelRelated = name === 'related';
  }

  function open(w: [number, string]) {
    if (w[0] === at) return;
    at = w[0];
    // The list stays where it is.
    stands = target(w[1]);
    onopen(w[1]);
  }
  async function choose(id: string) {
    dict = id;
    followed = reached;
    passed = false;
    if (tied) return void (choosing = false);
    stands = target(word);
    // The words of the old dictionary do not come up in between.
    await show({ word });
    choosing = false;
  }

  // ---- the handle: the whole dictionary under a finger

  let track = $state<HTMLElement>()!;
  let grip = 0;
  /** Where the finger is, while words of another place are on their way. */
  let wanted: number | undefined;
  const room = () => track.clientHeight - HANDLE;
  const HANDLE = 56;
  async function follow() {
    if (wanted === undefined) return;
    const middle = Math.round(wanted * (count - 1));
    await show({ middle });
    const near = words.find((w) => w[0] >= middle) ?? words[words.length - 1];
    if (near) hint = [...near[1]].slice(0, 3).join('').trim();
    // The finger has gone on meanwhile.
    if (wanted !== undefined && Math.round(wanted * (count - 1)) !== middle) return follow();
    wanted = undefined;
  }
  function down(e: PointerEvent) {
    take(e);
  }
  function lead(e: PointerEvent) {
    // It goes on from here, or it would begin with a jump.
    grip = e.clientY - part * room();
    held = true;
    const near = words[rowAt(list.scrollTop + seen() / 2)];
    hint = near ? [...near[1]].slice(0, 3).join('').trim() : '';
  }
  function move(e: PointerEvent) {
    if (!held) {
      if (!taken || e.pointerId !== taken.id) return;
      const x = Math.abs(e.clientX - taken.x), y = Math.abs(e.clientY - taken.y);
      if (taken.on || (x >= START && x > y)) return drag(e);
      if (y < START) return;
      lead(e);
    }
    part = Math.max(0, Math.min(1, (e.clientY - grip) / room()));
    const idle = wanted === undefined;
    wanted = part;
    if (idle) void follow();
  }
  function up(e: PointerEvent) {
    drop(e);
    held = false;
    void more();
  }

  // ---- the edge: how wide the panel is. The handle stands on it and goes both ways.
  // Under the finger only the article moves, over a list that is as wide as it can get, so
  // that one sees which words have room. Everything is laid out when the finger is lifted.

  /** So far a finger goes before it is known where to, in pixels. */
  const START = 5;
  let taken = $state.raw<{ id: number; x: number; y: number; on: boolean }>();
  const gone = (e: PointerEvent) => (e.clientX - taken!.x) * (language.rtl ? -1 : 1);
  function take(e: PointerEvent) {
    if (taken) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    taken = { id: e.pointerId, x: e.clientX, y: e.clientY, on: false };
  }
  function drag(e: PointerEvent) {
    if (!taken || e.pointerId !== taken.id) return;
    if (!taken.on) {
      if (Math.abs(gone(e)) < START) return;
      taken = { ...taken, x: e.clientX, on: true };
    }
    onsize(gone(e));
  }
  function drop(e: PointerEvent) {
    if (!taken || e.pointerId !== taken.id) return;
    if (taken.on) onsize(e.type === 'pointerup' ? gone(e) : undefined, true);
    taken = undefined;
  }
  // The panel may be closed under the finger.
  $effect(() => () => onsize());
  let live = $derived(sizing !== undefined && !lined);
  /** A narrow list has smaller letters, but not much: they are to be read. */
  const letters = (w: number) => (w >= 148 ? 16 : w >= 134 ? 15 : 14);
  let now = $derived(live ? sizing! : width);
  let handled = $derived(count > 60 && !choosing && !tied);
</script>

<nav class={{ both, narrow: now < 148 }} style:--letters={`${letters(width)}px`} style:--small={`${letters(now) - 2}px`} style:--laid={live ? `${width}px` : null} aria-label={chosen?.name}>
  <div class="head">
    <button class="name" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>
      {#if chosen}{#key dict}<DictIcon id={dict} name={chosen.name} {dark} size={22} />{/key}{/if}
      <b dir="auto">{chosen?.name ?? ''}</b><i class={{ choosing }}><Icon name="down" /></i>
    </button>
    {#if both}
      <div class="kinds" role="tablist" aria-label={chosen?.name}>
        {#each ['kindWords', 'related'] as const as name (name)}
          <button role="tab" aria-selected={tied === (name === 'related')} data-name={t(name)} onclick={() => turn(name)}>{t(name)}</button>
        {/each}
      </div>
    {/if}
  </div>
  <div class={['list', { covered: choosing || tied }]} style:width={live ? `${most}px` : null} style:--letters={`${letters(now)}px`} bind:this={list} {onscroll}>
    {#each words as w (w[0])}<button class={{ on: w[0] === at }} aria-current={w[0] === at || undefined} dir="auto" onclick={() => open(w)}
        oncontextmenu={(e) => onapart(w[1], e)}>{w[1]}</button>{/each}
  </div>
  {#if tied && !choosing}<RelatedWords {dict} {word} {names} {meant} {onname} bind:along sizing={sizing !== undefined} {onopen} {onapart} {onfail} />{/if}
  {#if choosing}
    <div class="list dicts">
      {#each dicts as d (d.id)}
        <button class={['dict', { on: d.id === dict }]} onclick={() => choose(d.id)}><DictIcon id={d.id} name={d.name} {dark} size={22} /><span dir="auto">{d.name}</span></button>
      {/each}
    </div>
  {/if}
  <div class={['edge', { bare: !handled, lined: lined && sizing !== undefined, taken }]} data-still role="presentation"
    style:transform={lined && sizing !== undefined ? `translateX(${(sizing - width) * (language.rtl ? -1 : 1)}px)` : null}
    onpointerdown={take} onpointermove={drag} onpointerup={drop} onpointercancel={drop}></div>
  <div class="track" bind:this={track}>
    {#if handled}
      <div class={['handle', { held: held || taken }]} data-still role="presentation" style:transform={`translateY(${part * (track ? room() : 0)}px)`}
        onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
        {#if held && hint}<output>{hint}</output>{/if}
      </div>
    {/if}
  </div>
</nav>

<style>
  nav {
    --head: 50px;
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
  }
  /* The name and the switch. */
  .both {
    --head: 96px;
  }
  .head {
    display: flex;
    flex-direction: column;
    flex: none;
  }
  .name {
    display: flex;
    align-items: center;
    flex: none;
    height: 46px;
    margin: 4px 0 0 8px;
    padding: 0 4px 0 10px;
    border-radius: 14px;
    color: var(--accent);
    font-size: 13px;
    text-align: left;
  }
  .name:active {
    background: var(--soft);
  }
  .name b {
    flex: 1;
    min-width: 0;
    margin: 0 4px 0 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .name i {
    color: var(--dim);
    transition: transform 0.18s;
  }
  .name i :global(svg) {
    width: 18px;
    height: 18px;
  }
  .choosing {
    transform: rotate(180deg);
  }
  /* Two parts of one button, each as wide as its name asks for: the panel is narrow. */
  .kinds {
    display: flex;
    flex: none;
    height: 36px;
    margin: 2px 12px 8px 10px;
  }
  .kinds button {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 4px;
    border-radius: 18px 8px 8px 18px;
    background: var(--card);
    color: var(--dim);
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: background-color 0.2s, color 0.2s;
  }
  /* The chosen name is bolder: room for that is always there, so that nothing moves. */
  .kinds button::after {
    content: attr(data-name);
    display: block;
    height: 0;
    overflow: hidden;
    visibility: hidden;
    font-weight: 600;
  }
  .narrow .kinds {
    margin: 2px 8px 8px 6px;
  }
  .narrow .kinds button {
    padding: 0 2px;
    font-size: var(--small);
  }
  .kinds button + button {
    margin-left: 3px;
    border-radius: 8px 18px 18px 8px;
  }
  .kinds [aria-selected='true'] {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .list {
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 6px 12px calc(var(--below) + 12px) 8px;
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    /* Words added above are counted by the list itself. */
    overflow-anchor: none;
    scrollbar-width: none;
  }
  .list::-webkit-scrollbar {
    display: none;
  }
  .covered {
    visibility: hidden;
  }
  .dicts {
    position: absolute;
    top: 50px;
    right: 0;
    bottom: 0;
    left: 0;
  }
  /* Always one line, so that another width moves no word up or down. */
  .list button {
    display: block;
    width: 100%;
    height: 42px;
    padding: 0 10px;
    border-radius: 14px;
    font-size: var(--letters);
    line-height: 42px;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .list button:active {
    background: var(--soft);
  }
  .list .on {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .list .dict {
    display: flex;
    align-items: center;
    height: auto;
    min-height: 50px;
    padding: 6px 10px;
    font-size: 14px;
    line-height: 1.25;
    overflow-wrap: anywhere;
    word-break: break-word;
    white-space: normal;
  }
  .dict span {
    flex: 1;
    min-width: 0;
    margin-left: 10px;
  }
  /* What a finger can take is mostly the empty space at both sides of the edge. */
  .edge {
    position: absolute;
    top: 0;
    right: -10px;
    bottom: 0;
    z-index: 1;
    width: 18px;
    cursor: ew-resize;
    touch-action: none;
  }
  /* Where the handle is missing something else shows that the edge can be moved. */
  .bare::after {
    content: '';
    position: absolute;
    top: calc(50% - var(--below) / 2 - 22px);
    right: 11px;
    width: 4px;
    height: 44px;
    border-radius: 2px;
    background: var(--line);
  }
  .bare.taken::after {
    background: var(--accent);
  }
  .lined::before {
    content: '';
    position: absolute;
    top: 0;
    right: 9px;
    bottom: 0;
    width: 2px;
    background: var(--accent);
  }
  .track {
    z-index: 1;
    position: absolute;
    top: calc(var(--head) + 4px);
    right: 0;
    bottom: calc(var(--below) + 8px);
    width: 0;
  }
  /* A phone that lies on its side has no room for two rows: the name and the switch share one. */
  @media (max-height: 480px) and (min-width: 560px) {
    .both {
      --head: 52px;
    }
    .head {
      flex-direction: row;
    }
    .name {
      flex: 1 1 96px;
      min-width: 66px;
      margin-top: 3px;
    }
    .kinds {
      flex: 1 1 auto;
      min-width: 0;
      margin: 8px 12px 8px 4px;
    }
  }
  /* A finger needs more than what is seen. */
  .handle {
    position: absolute;
    top: 0;
    right: -6px;
    width: 26px;
    height: 56px;
    touch-action: none;
  }
  .handle::after {
    content: '';
    position: absolute;
    top: 6px;
    right: 7px;
    bottom: 6px;
    width: 4px;
    border-radius: 2px;
    background: var(--line);
  }
  .handle.held::after {
    background: var(--accent);
  }
  output {
    position: absolute;
    top: 2px;
    left: 34px;
    min-width: 64px;
    height: 52px;
    padding: 0 18px;
    border-radius: 26px 26px 26px 8px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 24px;
    line-height: 52px;
    font-weight: 600;
    text-align: center;
    white-space: nowrap;
  }
</style>
