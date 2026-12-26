<script lang="ts">
  // Everything the dictionaries have about one word.
  import { tick, untrack, type Snippet } from 'svelte';
  import type { Dict } from './backend';
  import Card, { type FrameMessage } from './Card.svelte';
  import { muted } from './groups.svelte';
  import { arrow, t } from './i18n';
  import { later } from './later';
  import NoteCard from './NoteCard.svelte';
  import type { WordPage } from './page.svelte.ts';
  import { closed, lookOf, prefs, store, type Look } from './settings.svelte.ts';
  import Sites from './Sites.svelte';
  import type { Rules } from './swipe';

  let { page, active, dark, looks, above, below, aside, dim, led, swipes, finding, mark, onmessage, onmove, onwhole, onopen, onall, onnote, onmenu, similar }: {
    page: WordPage;
    active: boolean;
    dark: boolean;
    looks: Omit<Look, 'scale'>;
    /** How much of the page the bars cover at both ends. */
    above: number;
    below: number;
    /** What the list of words takes from the width. */
    aside: number;
    /** How much paler it is, from 0 to 1, and whether a finger decides that. */
    dim: number;
    led: boolean;
    swipes?: Rules;
    finding: string;
    mark?: { id: string; index: number };
    onmessage: (m: FrameMessage) => void;
    /** The page was scrolled, by so much. */
    onmove: (by: number) => void;
    /** Every article that is on the screen has come. Missing when nobody waits for that, or when it would not be all. */
    onwhole?: () => void;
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
  let open = $derived(shown.filter((d, i) => isOpen(d.id, i)));
  /** The card of a dictionary may have been there before the word was. */
  function seat(id: string) {
    const i = page.seats.indexOf(id);
    return i < 0 ? id : String(i);
  }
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
    page.view = { jump, turn, flip, free };
    return () => (page.view = undefined);
  });
  $effect(() => {
    if (found && page.want) void tick().then(() => (main.scrollTop = page.want));
  });

  // ---- Another width, when the list of words comes or goes. Text cannot be laid out anew in
  // small steps, and heights of frames come with messages, so for a moment everything is in a
  // wrong place. Nobody sees that: the page fades out, changes, and fades in with the line that
  // was being read where it was.

  const cards: Record<string, ReturnType<typeof Card> | undefined> = {};
  /** The width that articles are laid out for. Pages in memory wait until they are shown. */
  let room = $state(untrack(() => aside));
  let veiled = $state(false);
  /** Articles out of sight that still have the width from before, in pixels. */
  let late = $state<Record<string, number>>({});
  /** The line, how high it was on the screen and where in its frame it is now; without it the whole card. */
  let held: { id: string; top: number; line?: number; at: number; until: number } | undefined;
  let shaping = false;
  /** The page was on the screen already. */
  let before = false;
  $effect(() => {
    const [on, other] = [active, aside !== room];
    untrack(() => {
      if (on && other) void reshape(before);
      before = on;
    });
  });
  async function reshape(fade: boolean) {
    if (shaping) return;
    shaping = veiled = true;
    try {
      if (fade && !prefs.reader) await fadeOut();
      // It may have changed its mind meanwhile.
      while (main && room !== aside) {
        await hold();
        if (!main) return;
        // Only what is on the screen changes now, or many dictionaries would take their time.
        late = Object.fromEntries(shown.filter((d) => !onScreen(d.id)).map((d) => [d.id, card(d.id)!.clientWidth]));
        let next = shown.map((d) => d.id).filter((id) => !(id in late));
        room = aside;
        while (next.length) {
          await tick();
          await Promise.all(next.map((id) => cards[seat(id)]?.measure()));
          await tick();
          if (!main) return;
          settle();
          // When these get shorter, others come up from below.
          next = Object.keys(late).filter(onScreen);
          for (const id of next) delete late[id];
        }
      }
    } finally {
      shaping = veiled = false;
    }
    // The others one by one, the nearest first: nobody scrolls there any faster.
    const here = shown.findIndex((d) => !(d.id in late));
    const others = shown.map((d, i) => ({ id: d.id, far: Math.abs(i - here) })).filter((o) => o.id in late);
    for (const { id } of others.sort((a, b) => a.far - b.far)) {
      await new Promise((r) => setTimeout(r, 40));
      if (shaping || !main) return;
      delete late[id];
      await tick();
      await cards[seat(id)]?.measure();
    }
  }
  /** A busy phone begins to fade later, so the page itself is asked, not the clock. */
  async function fadeOut() {
    const end = Date.now() + 500;
    do await new Promise((r) => (requestAnimationFrame(r), setTimeout(r, 100)));
    while (main && +getComputedStyle(main).opacity > 0.03 && Date.now() < end);
  }
  async function hold() {
    // Nothing was scrolled since the last time: the same line, or the way back would end elsewhere.
    if (held && Math.abs(main.scrollTop - held.at) < 2) return;
    held = undefined;
    if (main.scrollTop < 8 || page.want || pinned) return;
    const c = [...main.querySelectorAll<HTMLElement>('[data-dict]')].find((c) => from(c) + c.offsetHeight > 0);
    if (!c) return;
    const id = c.dataset.dict!;
    const frame = c.querySelector('iframe');
    const top = frame ? from(frame) : 0;
    const line = top < 0 ? await cards[seat(id)]?.hold(8 - top) : undefined;
    // The page may be gone by now.
    if (main) held = { id, top: line === undefined ? from(c) : top + line, line, at: 0, until: 0 };
  }
  /** Goes where the page should be, once heights are known. */
  function settle() {
    const c = held && card(held.id);
    if (page.want) main.scrollTop = page.want;
    else if (pinned) bring(pinned, 'auto');
    else if (held && c) {
      const frame = held.line === undefined ? undefined : c.querySelector('iframe');
      main.scrollTop += (frame ? from(frame) + held.line! : from(c)) - held.top;
      held.at = main.scrollTop;
      held.until = Date.now() + 1200;
    }
    // Bars do not come and go because of this.
    lastTop = main.scrollTop;
  }

  // Frames report their heights one by one; keep trying until the place exists.
  function onsize(id: string, line?: number) {
    if (held?.id === id && held.line !== undefined && line !== undefined) held.line = line;
    if (shaping) return;
    if (page.want || pinned || (held && Date.now() < held.until)) return void tick().then(() => main && settle());
    // An article above the screen does not push away what is being read.
    const c = card(id);
    const read = [...main.children].find((x) => from(x) + x.clientHeight > 0);
    if (!c || !read || from(c) >= from(read)) return;
    const was = from(read);
    void tick().then(() => {
      const by = main ? from(read) - was : 0;
      if (!by) return;
      main.scrollTop += by;
      lastTop += by;
      if (held) held.at += by;
    });
  }
  const come = new Set<string>();
  /** How many cards may load. While somebody waits for the page, only those that will be seen: the others would hold them up. */
  let turns = $derived.by(() => (void page, untrack(() => (onwhole ? Math.max(1, page.made) : Infinity))));
  $effect(() => {
    if (!onwhole) later(() => (turns = Infinity));
  });
  /** The height of an article that has come may leave no room for the others. */
  async function whole() {
    await tick();
    if (!main || !onwhole) return;
    const missing = open.filter((d) => !come.has(d.id) && onScreen(d.id));
    if (!missing.length) onwhole();
    else turns = Math.max(turns, open.indexOf(missing[missing.length - 1]) + 1);
  }
  $effect(() => {
    // There may be nothing to wait for.
    if (found && onwhole && !open.length) untrack(onwhole);
  });
  function onscroll() {
    if (!active) return;
    const at = main.scrollTop;
    // The page finds its place by itself: that is no reading, and the bars stay.
    const alone = !!page.want || (!!held && Date.now() < held.until);
    if (Math.abs(at - page.want) < 2) page.want = 0;
    if (!page.want) page.scroll = at;
    if (Math.abs(at - lastTop) > 12) {
      onmove(alone ? 0 : at < 80 ? -1 : at - lastTop);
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
  function onScreen(id: string) {
    const c = card(id)?.getBoundingClientRect(), box = main.getBoundingClientRect();
    return !!c && c.top < box.bottom && c.bottom > box.top;
  }
  function free() {
    page.want = 0;
    pinned = '';
    if (held) held.until = 0;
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

<main class={{ active, led, veiled, beside: room > 0 }} style:--above={`${above}px`} style:--below={`${below}px`} style:--aside={room ? `${room}px` : null} style:opacity={veiled || (!active && aside !== room) ? 0 : dim ? 1 - dim : null} bind:this={main} {onscroll} onpointerdown={free} onwheel={free} aria-hidden={!active}>
  {#if found}
    <NoteCard word={found.word} onedit={onnote} />
    {#if found.dicts.length}
      {#if found.bases.length}
        {#each found.bases as b (b.word)}<p class="hint"><span><bdi>{page.word}</bdi> {arrow()}</span><button onclick={(e) => onopen(b.word, e)}>{b.word}</button><small>{t('formBy', b.form)}</small></p>{/each}
      {/if}
      {#each shown as d, i (seat(d.id))}
        <Card bind:this={() => cards[seat(d.id)], (card) => (cards[seat(d.id)] = card)} id={d.id} name={d.name} word={d.words.join('\n')} place={() => placeIn(d.id)} look={lookOf(d.id, looks)} scale={prefs.scale} zoom={prefs.views[d.id]?.scale} colored={prefs.colored} {dark} wait={open.indexOf(d) >= turns} eager={i < 3 || !!finding}
          {finding} mark={mark?.id === d.id ? mark.index : -1} bind:open={() => isOpen(d.id, i), (v) => toggle(d.id, i, v)} {active} unseen={!!onwhole} {swipes} onmessage={receive} width={late[d.id]} onsize={(line) => onsize(d.id, line)} onready={() => { come.add(d.id); whole(); }} onmenu={() => onmenu(d.id)} />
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
    overflow-x: hidden;
    overscroll-behavior: contain;
    visibility: hidden;
    pointer-events: none;
    background: var(--bg);
  }
  main.active {
    visibility: visible;
    pointer-events: auto;
  }
  main {
    transition: opacity 0.2s;
  }
  main.led {
    transition: none;
  }
  main.veiled {
    transition: opacity 0.08s;
  }
  main.beside {
    left: 0;
    right: var(--aside);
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
