<script lang="ts" generics="T extends { id: string }">
  // Rows that change places: dragged by the handle or after a long press, or
  // with arrow keys. A long press or a tap on the handle selects a row, and
  // selected ones go together; `go` is for the buttons that move them.
  import type { Snippet } from 'svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { rows } from './lists.svelte';
  import { prefs } from './settings.svelte.ts';

  let { items, row, marked = $bindable(), onmove }: {
    items: T[];
    /** `on`: is it selected; nothing while no row is. */
    row: Snippet<[T, boolean | undefined]>;
    /** Ids of the selected rows, which go together. A filter may hide some of them. */
    marked: string[];
    /** Rows with these ids go before the row `anchor`, or after it, one below the other. */
    onmove: (ids: string[], anchor: string, after: boolean) => void;
  } = $props();

  // Whoever drags one may want to go anywhere.
  const ready = rows(() => items.length, true);
  let list: HTMLElement;
  let picked = $derived(new Set(marked));
  /** While rows are carried the list itself waits, only their pictures move. This one is under the finger. */
  let from = $state(-1);
  /** All that go with it, itself included. */
  let block = $state.raw<number[]>([]);
  /** How many of the other rows are above them. */
  let to = $state(-1);
  let shift = $state(0);
  /** Where each row stands meanwhile. */
  let places = $state.raw<number[]>([]);
  let moved = $state(false);
  /** Rows from other places are still on their way to the finger. */
  let gathering = $state(false);
  let landing = $state(false);
  /** Back in the list: this change is not to be animated. */
  let still = $state(false);

  let tops: number[] = [], heights: number[] = [], others: number[] = [];
  let gap = 0, startY = 0, startScroll = 0, lastY = 0;
  /** From the top of the block to the row under the finger. */
  let within = 0;
  let box: HTMLElement | undefined;
  let frame = 0;

  // A finger that rests on a row selects it, and can go on to carry it.
  let timer = 0, downY = 0, downX = 0;
  /** The same touch has begun the selection. */
  let begun = false;
  /** The click after a long press means nothing. */
  let swallow = false;

  function toggle(id: string) {
    marked = picked.has(id) ? marked.filter((x) => x !== id) : [...marked, id];
  }
  function scroller() {
    let el = list.parentElement;
    while (el && !/auto|scroll/.test(getComputedStyle(el).overflowY)) el = el.parentElement;
    return el ?? undefined;
  }
  /** From now on the row follows the finger. */
  function hold(i: number, y: number) {
    const rows = [...list.children] as HTMLElement[];
    tops = rows.map((r) => r.offsetTop);
    heights = rows.map((r) => r.offsetHeight);
    gap = rows.length > 1 ? tops[1] - tops[0] - heights[0] : 0;
    block = picked.has(items[i].id) ? tops.flatMap((_, n) => (picked.has(items[n].id) ? n : [])) : [i];
    others = tops.flatMap((_, n) => (block.includes(n) ? [] : n));
    within = tall(block.slice(0, block.indexOf(i)));
    box = scroller();
    startY = lastY = y;
    startScroll = box?.scrollTop ?? 0;
    moved = false;
    from = i;
    to = -1;
    shift = 0;
  }
  const tall = (rows: number[]) => rows.reduce((sum, n) => sum + heights[n] + gap, 0);
  function move(e: PointerEvent) {
    if (timer && Math.hypot(e.clientX - downX, e.clientY - downY) > 8) rest();
    if (from < 0 || landing) return;
    lastY = e.clientY;
    if (!moved && Math.abs(lastY - startY) < 6) return;
    if (!moved) {
      moved = true;
      if (block.length > 1) {
        gathering = true;
        setTimeout(() => (gathering = false), 160);
      }
      if (!swallow) navigator.vibrate?.(10);
      frame = requestAnimationFrame(creep);
    }
    place();
  }
  function place() {
    const min = tops[0] + within - tops[from], max = min + tall(others);
    shift = Math.max(min - 8, Math.min(max + 8, lastY - startY + (box?.scrollTop ?? 0) - startScroll));
    // The nearest of the places between the other rows.
    const top = tops[from] + shift - within;
    let n = 0, at = tops[0];
    for (const o of others) {
      const next = at + heights[o] + gap;
      if (top < (at + next) / 2) break;
      at = next;
      n++;
    }
    if (n === to) return;
    to = n;
    const now: number[] = [];
    let y = tops[0];
    for (const r of [...others.slice(0, n), ...block, ...others.slice(n)]) {
      now[r] = y;
      y += heights[r] + gap;
    }
    places = now;
  }
  /** Near an edge of the screen the list goes on by itself. */
  function creep() {
    if (from < 0 || landing) return;
    if (box) {
      const b = box.getBoundingClientRect();
      // Bars lie over the ends of a page, where it has room for them, and so does that of a selection.
      const { paddingTop, paddingBottom } = getComputedStyle(box);
      const top = b.top + parseFloat(paddingTop) + 48, bottom = b.bottom - parseFloat(paddingBottom) - (marked.length ? 104 : 48);
      const by = lastY < top ? lastY - top : lastY > bottom ? lastY - bottom : 0;
      if (by) {
        box.scrollTop += by / 5;
        place();
      }
    }
    frame = requestAnimationFrame(creep);
  }
  function up(e: PointerEvent) {
    rest();
    if (from < 0 || landing) return;
    cancelAnimationFrame(frame);
    if (!moved) {
      // A tap on the handle.
      if (e.type === 'pointerup' && !swallow) toggle(items[from].id);
      // The bar that has come may lie over it.
      const row = list.children[from];
      setTimeout(() => row.scrollIntoView({ block: 'nearest', behavior: prefs.reader ? 'auto' : 'smooth' }));
      from = -1;
      return;
    }
    if (e.type === 'pointercancel') {
      to = -1;
      places = tops;
    }
    // They glide to their place, and then the list changes under the picture.
    gathering = false;
    landing = true;
    setTimeout(land, prefs.reader ? 0 : 160);
  }
  function land() {
    const same = to < 0 || places.every((y, i) => y === tops[i]);
    const ids = block.map((n) => items[n].id);
    const [first, n, all] = [block[0], to, from >= 0 && picked.has(items[from].id)];
    still = true;
    from = -1;
    landing = moved = false;
    if (!same) put(all ? marked : ids, others.map((o) => items[o].id), n, others.filter((o) => o < first).length);
    // Carried by the touch that has selected it, a single row needs nothing more.
    if (begun && !same) marked = [];
    requestAnimationFrame(() => requestAnimationFrame(() => (still = false)));
  }
  const slide = (i: number) => {
    if (from < 0 || !moved || !(i in places)) return null;
    const at = landing || !block.includes(i) ? places[i] : tops[from] + shift - within + tall(block.slice(0, block.indexOf(i)));
    return at === tops[i] ? null : `translateY(${at - tops[i]}px)`;
  };
  /** `n` of the other rows are to be above, `was` of them are now. Rows that a filter hides stay beyond the one that is passed. */
  function put(ids: string[], rest: string[], n: number, was: number) {
    if (n > was || n === rest.length) onmove(ids, rest[n - 1], true);
    else onmove(ids, rest[n], false);
  }

  function press(e: PointerEvent, i: number) {
    swallow = begun = false;
    rest();
    if (e.button || !e.isPrimary || from >= 0 || (e.target as Element).closest('.grip, input')) return;
    const row = e.currentTarget as HTMLElement;
    [downX, downY] = [e.clientX, e.clientY];
    timer = window.setTimeout(() => {
      timer = 0;
      swallow = true;
      begun = !marked.length;
      const { id } = items[i];
      if (!picked.has(id)) marked = [...marked, id];
      navigator.vibrate?.(10);
      row.setPointerCapture(e.pointerId);
      hold(i, downY);
    }, 400);
  }
  function rest() {
    clearTimeout(timer);
    timer = 0;
  }
  function grip(e: PointerEvent, i: number) {
    if (e.button || from >= 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    swallow = begun = false;
    hold(i, e.clientY);
  }
  /** While something is selected, a tap anywhere in a row is about that. */
  function click(e: MouseEvent) {
    const row = (e.target as Element).closest<HTMLElement>('[data-row]');
    if (!row || (!swallow && (!marked.length || (e.target as Element).closest('.grip')))) return;
    e.preventDefault();
    e.stopPropagation();
    if (!swallow) toggle(row.dataset.row!);
    swallow = false;
  }
  /** The page must not scroll under a row that is carried, nor be pulled down. The browser asks only listeners that are not passive. */
  function keep(el: HTMLElement) {
    const stop = (e: TouchEvent) => {
      if (from < 0) return;
      if (e.cancelable) e.preventDefault();
      e.stopPropagation();
    };
    el.addEventListener('touchmove', stop, { passive: false });
    return () => {
      rest();
      cancelAnimationFrame(frame);
      el.removeEventListener('touchmove', stop);
    };
  }

  /** Selected rows gather and go one place up or down, or to an end. The rows trade places before the eyes. */
  export function go(where: 'top' | 'up' | 'down' | 'bottom', ids = marked) {
    const mine = new Set(ids);
    const rest = items.filter((x) => !mine.has(x.id)).map((x) => x.id);
    const seen = items.flatMap((x, i) => (mine.has(x.id) ? i : []));
    if (!rest.length || landing || from >= 0) return;
    /** How many of the others are above the first and above the last. */
    const first = seen.length ? seen[0] : 0, last = seen.length ? seen[seen.length - 1] - seen.length + 1 : 0;
    const n = where === 'top' ? 0 : where === 'bottom' ? rest.length : where === 'up' ? Math.max(0, first - 1) : Math.min(rest.length, last + 1);
    const before = new Map([...list.children].map((r) => [(r as HTMLElement).dataset.row, (r as HTMLElement).offsetTop]));
    put(ids, rest, n, first);
    setTimeout(() => {
      const rows = [...list.children] as HTMLElement[];
      // First of all: a row that moves counts as being where it is seen.
      const them = rows.filter((r) => mine.has(r.dataset.row!));
      them[where === 'down' || where === 'bottom' ? them.length - 1 : 0]?.scrollIntoView({ block: 'nearest' });
      for (const r of rows) {
        const was = before.get(r.dataset.row);
        const by = was === undefined ? 0 : was - r.offsetTop;
        if (by && !prefs.reader) r.animate([{ transform: `translateY(${by}px)` }, { transform: 'none' }], { duration: 170, easing: 'ease-out' });
      }
    });
  }
  function key(e: KeyboardEvent, id: string) {
    const where = e.key === 'ArrowUp' ? 'up' : e.key === 'ArrowDown' ? 'down' : undefined;
    if (e.key === 'Enter' || e.key === ' ') toggle(id);
    else if (where) go(where, picked.has(id) ? marked : [id]);
    else return;
    e.preventDefault();
  }
</script>

<ul bind:this={list} {@attach keep} class={{ grouped: true, still, carrying: from >= 0, choosing: marked.length > 0 }} onclickcapture={click}>
  {#each items.slice(0, ready()) as item, i (item.id)}
    {const carried = $derived(from >= 0 && moved && block.includes(i))}
    <li data-row={item.id} class={{ dragged: carried, held: carried && i === from, gathering: carried && gathering && i !== from, landing: carried && landing, picked: picked.has(item.id) }} style:transform={slide(i)}
      onpointerdown={(e) => press(e, i)} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <button class="grip" aria-label={t('drag')} aria-pressed={picked.has(item.id)} onpointerdown={(e) => grip(e, i)} onkeydown={(e) => key(e, item.id)}><Icon name="drag" /></button>
      {@render row(item, marked.length ? picked.has(item.id) : undefined)}
    </li>
  {/each}
</ul>

<style>
  ul {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
    list-style: none;
    margin: 0 12px;
    padding: 0;
  }
  ul.carrying {
    user-select: none;
  }
  li {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 54px;
    border-radius: var(--group-inner);
    background: var(--m3-surface-high);
    transition: transform 0.16s ease-out, box-shadow 0.16s, background-color 0.18s ease;
  }
  .still li {
    transition: none;
  }
  li:first-child {
    border-top-left-radius: var(--group-outer);
    border-top-right-radius: var(--group-outer);
  }
  li:last-child {
    border-bottom-left-radius: var(--group-outer);
    border-bottom-right-radius: var(--group-outer);
  }
  li:only-child {
    border-radius: var(--group-outer);
  }
  li.dragged {
    z-index: 2;
    border-radius: 16px;
    box-shadow: 0 6px 22px rgba(0, 0, 0, 0.25), 0 0 0 2px var(--m3-primary);
    transition: box-shadow 0.16s;
  }
  li.held {
    z-index: 3;
  }
  li.gathering,
  li.landing {
    transition: transform 0.16s ease-out;
  }
  li.picked {
    background: var(--m3-primary-container);
    color: var(--m3-on-primary-container);
  }
  /* The bar of the selection covers the last row that is seen. */
  .choosing li {
    scroll-margin-bottom: 68px;
  }
  .grip {
    flex: none;
    width: 38px;
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--dim);
    touch-action: none;
    cursor: grab;
  }
  .grip :global(svg) {
    width: 20px;
    height: 20px;
  }
  .picked .grip {
    color: var(--m3-on-primary-container);
  }
</style>
