<script lang="ts">
  // Everything the dictionaries have about one word.
  import { tick, untrack, type Snippet } from 'svelte';
  import type { Dict } from './backend';
  import Card, { type FrameMessage } from './Card.svelte';
  import { muted } from './groups.svelte';
  import { arrow, t } from './i18n';
  import NoteCard from './NoteCard.svelte';
  import type { WordPage } from './page.svelte.ts';
  import { closed, lookOf, prefs, store, type Look } from './settings.svelte.ts';
  import Sites from './Sites.svelte';

  let { page, active, dark, looks, above, below, finding, mark, onmessage, onmove, onopen, onall, onnote, onmenu, similar }: {
    page: WordPage;
    active: boolean;
    dark: boolean;
    looks: Omit<Look, 'scale'>;
    /** How much of the page the bars cover at both ends. */
    above: number;
    below: number;
    finding: string;
    mark?: { id: string; index: number };
    onmessage: (m: FrameMessage) => void;
    /** The page was scrolled, by so much. */
    onmove: (by: number) => void;
    onopen: (word: string, e?: Event) => void;
    /** Search in all dictionaries instead of the chosen ones. */
    onall: () => void;
    onnote: () => void;
    /** What can be done with the article of one dictionary. */
    onmenu: (id: string) => void;
    /** Words to offer when there is no such word. */
    similar?: Snippet;
  } = $props();

  let main: HTMLElement;
  let found = $derived(page.found);
  let shown = $derived(page.shown);
  const isOpen = (id: string, i: number) => page.opened[id] ?? (!closed[id] && (!prefs.collapseAfter || i < prefs.collapseAfter));
  let how: ScrollBehavior = $derived(prefs.reader ? 'auto' : 'smooth');

  /** Set by a jump: the last cards may be too short to reach the top. */
  let pinned = '';
  let lastTop = 0;

  /** Where in the article of a dictionary to go, once for every link. */
  function placeIn(id: string) {
    const { name, times } = page.place;
    if (page.went[id] === times) return;
    page.went[id] = times;
    // The reader comes back to where they were.
    if (!times && untrack(() => page.scroll)) return;
    return { place: name, word: page.word };
  }

  $effect(() => {
    page.view = { jump, turn, flip, free, keep };
    return () => (page.view = undefined);
  });
  $effect(() => {
    if (found && page.want) void tick().then(() => (main.scrollTop = page.want));
  });

  /** Which part of which article is at the top, while articles get their new heights. */
  let held: { id: string; part: number; until: number } | undefined;
  function keep() {
    if (main.scrollTop < 8 || page.want || pinned) return;
    for (const c of main.querySelectorAll<HTMLElement>('[data-dict]')) {
      const { height } = c.getBoundingClientRect();
      if (from(c) + height <= 0) continue;
      held = { id: c.dataset.dict!, part: -from(c) / height, until: Date.now() + 1200 };
      return;
    }
  }

  // Frames report their heights one by one; keep trying until the place exists.
  function onsize() {
    if (page.want) void tick().then(() => (main.scrollTop = page.want));
    else if (pinned) void tick().then(() => pinned && bring(pinned, 'auto'));
    else if (held && Date.now() < held.until) void tick().then(() => {
      const c = held && card(held.id);
      if (c) main.scrollTop += from(c) + held!.part * c.getBoundingClientRect().height;
    });
  }
  function onscroll() {
    if (!active) return;
    const at = main.scrollTop;
    // The page finds its place by itself: that is no reading, and the bars stay.
    const alone = !!page.want || (!!held && Date.now() < held.until);
    if (Math.abs(at - page.want) < 2) page.want = 0;
    if (!page.want) page.scroll = at;
    if (Math.abs(at - lastTop) > 12) {
      if (!alone) onmove(at < 80 ? -1 : at - lastTop);
      lastTop = at;
    }
    look();
  }
  function look() {
    let id = '';
    for (const c of main.querySelectorAll<HTMLElement>('[data-dict]')) {
      if (id && from(c) > 80) break;
      id = c.dataset.dict!;
    }
    const at = main.scrollTop;
    if (pinned) id = pinned;
    else if (at > 0 && at + main.clientHeight >= main.scrollHeight - 2) id = shown[shown.length - 1]?.id ?? id;
    page.current = id;
  }
  const card = (id: string) => main.querySelector(`[data-dict="${id}"]`);
  /** How far below the bar at the top something is. */
  const from = (el: Element) => el.getBoundingClientRect().top - main.getBoundingClientRect().top - above;
  /** The height that is not behind the bars. */
  const seen = () => main.clientHeight - above - below;
  function bring(id: string, behavior: ScrollBehavior) {
    const c = card(id);
    if (c) main.scrollBy({ top: from(c) - 8, behavior });
  }
  function free() {
    page.want = 0;
    pinned = '';
    held = undefined;
  }
  function jump(id: string) {
    const i = shown.findIndex((d) => d.id === id);
    if (i < 0) return;
    if (!isOpen(id, i)) toggle(id, i, true);
    page.want = 0;
    pinned = page.current = id;
    bring(id, how);
  }
  function turn(by: number) {
    const i = shown.findIndex((d) => d.id === page.current);
    const c = card(page.current);
    // Up goes to the start of the dictionary being read first.
    const inside = by < 0 && !pinned && c && from(c) < 0;
    jump(shown[(i + (inside ? 0 : by) + shown.length) % shown.length]?.id);
  }
  function flip(by: number) {
    free();
    // A little of what was read stays, so that the eye finds its place.
    main.scrollBy({ top: by * Math.max(48, seen() - 48), behavior: how });
  }
  function toggle(id: string, i: number, on: boolean) {
    page.opened[id] = on;
    // Remembered, unless the card was folded only for its place on the page.
    if (on) delete closed[id];
    else if (!prefs.collapseAfter || i < prefs.collapseAfter) closed[id] = true;
    store('closed', closed);
  }

  function receive(m: FrameMessage) {
    if (m.type === 'touch') free();
    else if (m.type === 'found') page.hits[m.id] = m.count;
    else if (m.type === 'scroll') {
      const top = m.top - main.getBoundingClientRect().top - above;
      main.scrollBy({ top: top - (m.center ? seen() / 3 : 8), behavior: m.center ? 'auto' : how });
    } else {
      if (m.type === 'voice') page.voices[m.id] = m.name;
      onmessage(m);
    }
  }
</script>

<main class={{ active }} style:--above={`${above}px`} style:--below={`${below}px`} bind:this={main} {onscroll} onpointerdown={free} onwheel={free} aria-hidden={!active}>
  {#if found}
    <NoteCard word={found.word} onedit={onnote} />
    {#if found.dicts.length}
      {#if found.bases.length}
        {#each found.bases as b (b.word)}<p class="hint"><span><bdi>{page.word}</bdi> {arrow()}</span><button onclick={(e) => onopen(b.word, e)}>{b.word}</button><small>{t('formBy', b.form)}</small></p>{/each}
      {/if}
      {#each shown as d, i (d.id)}
        <Card id={d.id} name={d.name} word={d.words.join('\n')} place={() => placeIn(d.id)} look={lookOf(d.id, looks)} scale={prefs.scale} zoom={prefs.views[d.id]?.scale} colored={prefs.colored} {dark} eager={i < 3 || !!finding}
          {finding} mark={mark?.id === d.id ? mark.index : -1} bind:open={() => isOpen(d.id, i), (v) => toggle(d.id, i, v)} {active} onmessage={receive} {onsize} onmenu={() => onmenu(d.id)} />
      {/each}
      {#if shown.length < found.dicts.length}
        <button class="plain rest" onclick={() => (page.everything = true)}>{t('showMore', String(found.dicts.length - shown.length))}</button>
      {/if}
      <Sites word={found.word} />
    {:else}
      <div class="none"><h2>{page.word}</h2><p>{t('notIn')}</p>
        {#if prefs.group || muted.ids.length}<button class="plain" onclick={onall}>{t('searchAll')}</button>{/if}
        {#if found.parts.some((p) => p.word)}
          <p class="parts">{t('parts')}</p>
          <div class="pieces">
            {#each found.parts as p, i (i)}
              {#if p.word}<button onclick={(e) => onopen(p.word!, e)}>{p.text}</button>{:else}<span>{p.text}</span>{/if}
            {/each}
          </div>
        {/if}
      </div>
      <Sites word={page.word} />
      {#if active}{@render similar?.()}{/if}
    {/if}
  {/if}
</main>

<style>
  /* Pages that wait keep their size and place, so nothing is drawn anew. */
  main {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
    /* Neither end of the page is ever behind a bar. */
    padding: calc(var(--above) + 8px) 0 calc(var(--below) + 6px);
    scroll-padding: calc(var(--above) + 8px) 0 calc(var(--below) + 6px);
    overflow-y: auto;
    overscroll-behavior: contain;
    visibility: hidden;
    pointer-events: none;
    background: var(--bg);
  }
  main.active {
    visibility: visible;
    pointer-events: auto;
  }
  .hint {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    margin: 0;
    padding: 0 20px 6px 24px;
    color: var(--dim);
    font-size: 14px;
  }
  .hint small {
    font-size: 13px;
  }
  .hint button {
    min-height: 40px;
    padding: 0 8px;
    color: var(--accent);
    font-size: 15px;
    font-weight: 600;
  }
  .rest {
    display: block;
    margin: 4px auto 20px;
  }
  .none {
    padding: 24px 24px 12px;
  }
  .none h2 {
    margin: 0 0 4px;
    overflow-wrap: anywhere;
  }
  .none p {
    margin: 0 0 14px;
    color: var(--dim);
  }
  .none .parts {
    margin: 20px 0 8px;
  }
  .pieces {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    margin: 0 -4px;
  }
  .pieces > * {
    margin: 4px;
  }
  .pieces button {
    min-height: 40px;
    padding: 0 16px;
    border-radius: 20px;
    background: var(--soft);
    color: var(--accent);
    font-weight: 600;
  }
  .pieces span {
    color: var(--dim);
  }
  :global(.wide) main > :global(*) {
    width: calc(100% - 32px);
    max-width: 860px;
    margin-left: auto;
    margin-right: auto;
  }
</style>
