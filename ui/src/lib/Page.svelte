<script lang="ts">
  // Everything the dictionaries have about one word.
  import { tick, untrack, type Snippet } from 'svelte';
  import type { Dict } from './backend';
  import Card, { type FrameMessage } from './Card.svelte';
  import { muted } from './groups.svelte';
  import { arrow, t } from './i18n';
  import { later } from './later';
  import NoteCard from './NoteCard.svelte';
  import { SEATS, type WordPage } from './page.svelte.ts';
  import { closed, lookOf, prefs, store, type Look } from './settings.svelte.ts';
  import Sites from './Sites.svelte';
  import type { Rules } from './swipe';

  let { page, active, dark, looks, tall, above, below, aside, dim, led, swipes, wordSwipe, finding, mark, onmessage, ontwice, onmove, onwhole, onopen, onall, onnote, onmenu, similar }: {
    page: WordPage;
    active: boolean;
    dark: boolean;
    looks: Omit<Look, 'scale'>;
    /** The height of the window. */
    tall: number;
    /** How much of the page the bars cover at both ends. */
    above: number;
    below: number;
    /** What the list of words takes from the width. */
    aside: number;
    /** How much paler it is, from 0 to 1, and whether a finger decides that. */
    dim: number;
    led: boolean;
    swipes?: Rules;
    wordSwipe: 1 | -1 | 0;
    finding: string;
    mark?: { id: string; index: number };
    onmessage: (m: FrameMessage) => void;
    /** Two taps on an empty place outside of the articles, which tell about theirs themselves. */
    ontwice: () => void;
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
  const isOpen = (id: string, i: number) => page.opened[id] ?? page.all ?? (!closed[id] && (!prefs.collapseAfter || i < prefs.collapseAfter));
  let open = $derived(shown.filter((d, i) => isOpen(d.id, i)));
  /** How high a card is before its article comes. */
  const height = (d: { id: string }, i: number) => (isOpen(d.id, i) ? 152 : 56);
  /**
   * How far down there are cards. A word may be in two hundred dictionaries, and a slow phone needs
   * a second for so many, so the others come when somebody gets near.
   */
  let depth = $derived.by(() => (void page, untrack(() => page.want + tall)));
  let placed = $derived.by(() => {
    const [all, far] = [shown, depth];
    return untrack(() => {
      let [n, at] = [0, 0];
      while (n < all.length && (n < SEATS || at < far)) at += height(all[n], n++);
      return all.slice(0, n);
    });
  });
  /** Brings more cards, so far below the first `n` ones. */
  const deepen = (n: number, by: number) => (depth = shown.slice(0, n).reduce((sum, d, i) => sum + height(d, i), by));
  /** What stands after the last card while there are more to come. */
  let end = $state<HTMLElement>();
  $effect(() => {
    const { length } = placed;
    // What is on the screen comes first.
    if (!end || turns < Infinity) return;
    const near = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && deepen(length, 300), { root: main, rootMargin: '2000px' });
    near.observe(end);
    return () => near.disconnect();
  });
  // The search on the page needs all of them. A few at a time, for the reader is typing.
  $effect(() => {
    const { length } = placed;
    if (!finding || length === shown.length) return;
    const next = setTimeout(() => deepen(length + 8, 0));
    return () => clearTimeout(next);
  });
  /** The card of a dictionary may have been there before the word was. */
  function seat(id: string) {
    const i = page.seats.indexOf(id);
    return i < 0 ? id : String(i);
  }
  let how: ScrollBehavior = $derived(prefs.reader ? 'auto' : 'smooth');

  /** Set by a jump: the last cards may be too short to reach the top. */
  let pinned = '';
  /** The same for the end of the page, 1, or its start, -1: articles on the way there are still to get their heights. */
  let bound = 0;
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
    page.view = { jump, turn, flip, edge, far, sweep, free, hold: stand, at, steady };
    return () => (page.view = undefined);
  });
  $effect(() => {
    if (found && page.want) void tick().then(() => main && settle());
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
        late = Object.fromEntries(placed.filter((d) => !onScreen(d.id)).map((d) => [d.id, card(d.id)!.clientWidth]));
        let next = placed.map((d) => d.id).filter((id) => !(id in late));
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
    const here = placed.findIndex((d) => !(d.id in late));
    const others = placed.map((d, i) => ({ id: d.id, far: Math.abs(i - here) })).filter((o) => o.id in late);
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
    if (main.scrollTop < 8 || page.want || pinned || bound) return;
    const c = [...main.querySelectorAll<HTMLElement>('[data-dict]')].find((c) => from(c) + c.offsetHeight > 0);
    if (!c) return;
    const id = c.dataset.dict!;
    const frame = c.querySelector('iframe');
    const top = frame ? from(frame) : 0;
    const line = top < 0 ? await cards[seat(id)]?.hold(8 - top) : undefined;
    // The page may be gone by now.
    if (main) held = { id, top: line === undefined ? from(c) : top + line, line, at: 0, until: 0 };
  }
  function at(y: number) {
    let [best, gap] = ['', Infinity];
    for (const { id } of open) {
      const c = card(id)?.getBoundingClientRect();
      const far = c ? Math.max(c.top - y, y - c.bottom, 0) : Infinity;
      if (far < gap) [best, gap] = [id, far];
    }
    return best;
  }
  async function steady(y?: number) {
    if (y === undefined) await hold();
    else {
      free();
      held = undefined;
      const id = at(y), c = card(id);
      const frame = c?.querySelector('iframe');
      const line = frame ? await cards[seat(id)]?.hold(y - frame.getBoundingClientRect().top) : undefined;
      if (main && c && frame) held = { id, top: line === undefined ? from(c) : from(frame) + line, line, at: main.scrollTop, until: 0 };
    }
    const mine = held;
    return () => {
      if (mine && held === mine) mine.until = Date.now() + 1200;
    };
  }
  /** Goes back to where the reader was, as far as that is known before the article at that place has come. */
  function seek() {
    const { spot } = page;
    const i = spot ? shown.findIndex((d) => d.id === spot.id) : -1;
    if (i >= placed.length) {
      deepen(i + 1, tall);
      return void tick().then(() => main && page.want && seek());
    }
    const c = spot && card(spot.id);
    if (c) page.want = Math.max(1, main.scrollTop + from(c) + Math.min(spot.into, c.clientHeight));
    main.scrollTop = page.want;
    arrive();
  }
  /** Whether the page has come there, and nothing will move it. */
  function arrive() {
    const { spot, want } = page;
    if (!want || Math.abs(main.scrollTop - want) >= 2) return;
    if (!spot || come.has(spot.id) || !open.some((d) => d.id === spot.id)) [page.want, page.scroll] = [0, main.scrollTop];
  }
  /** Goes where the page should be, once heights are known. */
  function settle() {
    const c = held && card(held.id);
    if (page.want) seek();
    else if (bound) rush('auto');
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

  /** When the page was last on its way somewhere, and what waits for the end of that. */
  let moved = 0;
  let calm = 0;
  function settleThen() {
    clearTimeout(calm);
    calm = window.setTimeout(() => {
      calm = 0;
      if (main) settle();
    }, 150);
  }
  /** The end of the page may have been taken for the last article while others were still short. */
  let again = 0;
  function lookAgain() {
    clearTimeout(again);
    again = window.setTimeout(() => {
      if (!main || !active) return;
      const was = page.current;
      look();
      if (page.reached === was) page.reached = page.current;
    }, 150);
  }
  // Frames report their heights one by one; keep trying until the place exists.
  function onsize(id: string, line?: number) {
    if (page.reached) lookAgain();
    if (held?.id === id && held.line !== undefined && line !== undefined) held.line = line;
    if (shaping) return;
    // Whoever interferes with a smooth way does not get to its end.
    if ((pinned || bound) && Date.now() - moved < 100) return settleThen();
    if (page.want || pinned || bound || (held && Date.now() < held.until)) return void tick().then(() => main && settle());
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
  /** The first two, or all down to the place that the reader will come back to. */
  const few = () => Math.max(2, page.spot ? open.findIndex((d) => d.id === page.spot!.id) + 1 : 0);
  /** How many cards may load. While somebody waits for the page, only those that will be seen: the others would hold them up. */
  let turns = $derived.by(() => (void page, untrack(() => (onwhole ? Math.max(1, page.made) : page.ahead && !active ? few() : Infinity))));
  $effect(() => {
    if (!onwhole && (active || !page.ahead)) later(() => (turns = Infinity));
  });
  function ready(id: string) {
    come.add(id);
    if (page.want && page.spot?.id === id) void tick().then(() => main && settle());
    void whole();
  }
  /** The height of an article that has come may leave no room for the others. */
  async function whole() {
    await tick();
    if (!main || !onwhole) return;
    // Below short articles there is room for more.
    const free = end ? main.getBoundingClientRect().bottom - end.getBoundingClientRect().top : 0;
    if (free > 0) {
      deepen(placed.length, free);
      return whole();
    }
    const missing = open.filter((d) => !come.has(d.id) && onScreen(d.id));
    if (!missing.length) onwhole();
    else turns = Math.max(turns, open.indexOf(missing[missing.length - 1]) + 1);
  }
  $effect(() => {
    // There may be nothing to wait for.
    if (found && onwhole && !open.length) untrack(onwhole);
  });
  function onscroll() {
    if (!active || !main) return;
    moved = Date.now();
    if (calm) settleThen();
    const at = main.scrollTop;
    // The page finds its place by itself: that is no reading, and the bars stay.
    const alone = !!page.want || (!!held && Date.now() < held.until);
    arrive();
    if (!page.want) page.scroll = at;
    const was = page.current;
    look();
    if (!alone && page.current !== was) page.reached = page.current;
    if (Math.abs(at - lastTop) > 12) {
      onmove(alone ? 0 : at < 80 ? -1 : at - lastTop);
      lastTop = at;
    }
  }
  function look() {
    // The last one that begins above this line. There may be two hundred, and this runs with every move.
    const all = main.querySelectorAll<HTMLElement>('[data-dict]');
    let [a, b] = [0, all.length - 1];
    while (a < b) {
      const m = (a + b + 1) >> 1;
      if (from(all[m]) > 80) b = m - 1; else a = m;
    }
    let id = all[a]?.dataset.dict ?? '';
    if (id && !page.want) {
      // The end of the one before it may still be there.
      const top = a && from(all[a - 1]) + all[a - 1].clientHeight > 0 ? all[a - 1] : all[a];
      page.spot = { id: top.dataset.dict!, into: Math.round(-from(top)) };
    }
    const at = main.scrollTop;
    if (pinned) id = pinned;
    else if (at > 0 && !end && at + main.clientHeight >= main.scrollHeight - 2) id = shown[shown.length - 1]?.id ?? id;
    page.current = id;
  }
  const card = (id: string) => main.querySelector(`[data-dict="${id}"]`);
  // A row more or less in the bars does not move what is being read. The very top moves with them, or it would be behind them.
  // svelte-ignore state_referenced_locally
  let covered = above;
  $effect(() => {
    const by = above - covered;
    covered = above;
    if (!by || !main || main.scrollTop < 1 || page.want || pinned || bound || (held && Date.now() < held.until)) return;
    main.scrollTop += by;
    lastTop = main.scrollTop;
    if (held) held.at += by;
  });
  /** How far below the bar at the top something is. */
  const from = (el: Element) => el.getBoundingClientRect().top - main.getBoundingClientRect().top - above;
  /** The height that is not behind the bars. */
  const seen = () => main.clientHeight - above - below;
  function bring(id: string, behavior: ScrollBehavior) {
    const c = card(id);
    if (!c) return;
    if (behavior === 'smooth') moved = Date.now();
    main.scrollBy({ top: from(c) - 8, behavior });
  }
  function onScreen(id: string) {
    const c = card(id)?.getBoundingClientRect(), box = main.getBoundingClientRect();
    return !!c && c.top < box.bottom && c.bottom > box.top;
  }
  function free() {
    page.want = 0;
    pinned = '';
    bound = 0;
    if (held) held.until = 0;
  }
  function jump(id: string, mine = false) {
    const i = shown.findIndex((d) => d.id === id);
    if (i < 0) return;
    if (!isOpen(id, i)) toggle(id, i, true);
    page.want = bound = 0;
    pinned = page.current = id;
    if (mine) page.reached = id;
    if (i < placed.length) return bring(id, how);
    deepen(i + 1, tall);
    void tick().then(() => main && bring(id, how));
  }
  function stand(id: string) {
    const c = card(id);
    const top = c ? from(c) : 0;
    return () => {
      const c = card(id);
      // Among the others it may be too far down to be there yet.
      if (!c) return jump(id);
      free();
      main.scrollTop += from(c) - top;
      // Bars do not come and go because of this.
      lastTop = main.scrollTop;
    };
  }
  function turn(by: number) {
    const i = shown.findIndex((d) => d.id === page.current);
    const c = card(page.current);
    // Up goes to the start of the dictionary being read first.
    const inside = by < 0 && !pinned && c && from(c) < 0;
    jump(shown[(i + (inside ? 0 : by) + shown.length) % shown.length]?.id, true);
  }
  function flip(by: number) {
    free();
    // A little of what was read stays, so that the eye finds its place.
    main.scrollBy({ top: by * Math.max(48, seen() - 48), behavior: how });
  }
  function rush(behavior: ScrollBehavior) {
    if (behavior === 'smooth') moved = Date.now();
    main.scrollTo({ top: bound < 0 ? 0 : main.scrollHeight, behavior });
  }
  function edge(by: number) {
    free();
    bound = by;
    if (by > 0 && placed.length < shown.length) deepen(shown.length, tall);
    void tick().then(() => main && bound && rush(how));
  }
  function far(by: number) {
    jump(shown[by < 0 ? 0 : shown.length - 1]?.id, true);
  }
  /** Folds every article, so that the page becomes a list of its dictionaries, or unfolds them all. */
  function sweep() {
    if (!main || !shown.length) return;
    const on = !open.length;
    free();
    held = undefined;
    // Nothing was scrolled or opened since they were folded: back into the article, to the same line.
    const back = on && page.folded && Math.abs(main.scrollTop - page.folded.at) < 2 ? page.folded : undefined;
    const top = [...main.querySelectorAll<HTMLElement>('[data-dict]')].find((c) => from(c) + c.clientHeight > 0)?.dataset.dict;
    const id = back?.id ?? ((!on && page.current) || top || shown[0].id);
    const c = card(id);
    const was = back?.top ?? (c ? from(c) : 8);
    page.folded = undefined;
    // While they were folded, many were near the screen. Now only those that will be there may load.
    if (on) for (const d of placed) cards[seat(d.id)]?.rest();
    page.opened = {};
    page.all = on;
    deepen(placed.length, tall);
    void tick().then(() => {
      const c = main && card(id);
      if (!c) return;
      // The heading of what was read stays on the screen, though its article began above it.
      const to = on ? was : Math.min(Math.max(8, was), seen() - c.clientHeight);
      main.scrollTop += from(c) - to;
      // Bars do not come and go because of this.
      lastTop = main.scrollTop;
      if (on) return;
      page.folded = { id, top: was, at: lastTop };
      // It is still the one being read, and not the next heading below it.
      page.current = id;
      if (was < 24) pinned = id;
    });
  }
  function toggle(id: string, i: number, on: boolean) {
    page.opened[id] = on;
    // In the list of dictionaries they are opened and closed only to look into them.
    if (page.all === false) return;
    // Remembered, unless the card was folded only for its place on the page.
    if (on) delete closed[id];
    else if (!prefs.collapseAfter || i < prefs.collapseAfter) closed[id] = true;
    store('closed', closed);
  }

  /** The same rules as in frame.js. */
  function twice(el: HTMLElement) {
    let last: MouseEvent | undefined;
    const click = (e: MouseEvent) => {
      const before = last;
      last = undefined;
      if ((e.target as Element).closest('button, a, input, [data-dict]')) return;
      if (before && e.timeStamp - before.timeStamp < 400 && Math.hypot(e.clientX - before.clientX, e.clientY - before.clientY) < 40) ontwice();
      else last = e;
    };
    el.addEventListener('click', click);
    return () => el.removeEventListener('click', click);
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

<main class={{ active, led, veiled, beside: room > 0 }} style:--above={`${above}px`} style:--below={`${below}px`} style:--aside={room ? `${room}px` : null} style:opacity={veiled || (!active && aside !== room) ? 0 : dim ? 1 - dim : null} bind:this={main} {@attach twice} {onscroll} onpointerdown={free} onwheel={free} aria-hidden={!active}>
  {#if found}
    <NoteCard word={found.word} onedit={onnote} />
    {#if found.dicts.length}
      {#if found.bases.length}
        {#each found.bases as b (b.word)}<p class="hint"><span><bdi>{page.word}</bdi> {arrow()}</span><button onclick={(e) => onopen(b.word, e)}>{b.word}</button><small>{t('formBy', b.form)}</small></p>{/each}
      {/if}
      {#each placed as d, i (seat(d.id))}
        <Card bind:this={() => cards[seat(d.id)], (card) => (cards[seat(d.id)] = card)} id={d.id} name={d.name} word={d.words.join('\n')} place={() => placeIn(d.id)} look={lookOf(d.id, looks)} scale={prefs.scale} zoom={prefs.views[d.id]?.scale} colored={prefs.colored} {dark} wait={open.indexOf(d) >= turns} eager={i < 3 || !!finding}
          {finding} mark={mark?.id === d.id ? mark.index : -1} bind:open={() => isOpen(d.id, i), (v) => toggle(d.id, i, v)} {active} unseen={!!onwhole} {swipes} {wordSwipe} onmessage={receive} width={late[d.id]} onsize={(line) => onsize(d.id, line)} onready={() => ready(d.id)} onmenu={() => onmenu(d.id)} />
      {/each}
      {#if placed.length < shown.length}
        <div class="end" bind:this={end}></div>
      {:else}
        {#if shown.length < found.dicts.length}
          <button class="plain rest" onclick={() => (page.everything = true)}>{t('showMore', String(found.dicts.length - shown.length))}</button>
        {/if}
        <Sites word={found.word} />
      {/if}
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
  /* Older browsers do not see what has no height. */
  .end {
    height: 1px;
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
