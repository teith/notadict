<script lang="ts" generics="T extends { id: string }">
  // Rows that change places: dragged by the handle, or with buttons that a tap
  // on the handle brings, or with arrow keys.
  import type { Snippet } from 'svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { rows } from './lists.svelte';
  import { prefs } from './settings.svelte.ts';

  let { items, row, onmove, ondone }: {
    items: T[];
    row: Snippet<[T]>;
    onmove: (from: number, to: number) => void;
    /** The row was put down. */
    ondone?: () => void;
  } = $props();

  // Whoever drags one may want to go anywhere.
  const ready = rows(() => items.length, true);
  let list: HTMLElement;
  /** The row with buttons. */
  let picked = $state('');
  /** While a row is carried the list itself waits, only its picture moves. */
  let from = $state(-1);
  let to = $state(-1);
  let shift = $state(0);
  /** Back in the list: this change is not to be animated. */
  let still = $state(false);
  let landing = $state(false);

  let tops: number[] = [], high = 0, gap = 0, startY = 0, startScroll = 0, lastY = 0;
  let moved = $state(false);
  let box: HTMLElement | undefined;
  let frame = 0;

  function scroller() {
    let el = list.parentElement;
    while (el && !/auto|scroll/.test(getComputedStyle(el).overflowY)) el = el.parentElement;
    return el ?? undefined;
  }
  function down(e: PointerEvent, i: number) {
    if (e.button || landing) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const rows = [...list.children] as HTMLElement[];
    tops = rows.map((r) => r.offsetTop + r.offsetHeight / 2);
    high = rows[i].offsetHeight;
    gap = rows.length > 1 ? rows[1].offsetTop - rows[0].offsetTop - rows[0].offsetHeight : 0;
    box = scroller();
    startY = lastY = e.clientY;
    startScroll = box?.scrollTop ?? 0;
    moved = false;
    from = to = i;
    shift = 0;
  }
  function move(e: PointerEvent) {
    if (from < 0 || landing) return;
    lastY = e.clientY;
    if (!moved && Math.abs(lastY - startY) < 6) return;
    if (!moved) {
      moved = true;
      picked = '';
      navigator.vibrate?.(10);
      frame = requestAnimationFrame(creep);
    }
    place();
  }
  function place() {
    const min = tops[0] - tops[from], max = tops[tops.length - 1] - tops[from];
    shift = Math.max(min - 8, Math.min(max + 8, lastY - startY + (box?.scrollTop ?? 0) - startScroll));
    const at = tops[from] + shift;
    let n = from;
    while (n > 0 && at < tops[n - 1]) n--;
    while (n < tops.length - 1 && at > tops[n + 1]) n++;
    to = n;
  }
  /** Near an edge of the screen the list goes on by itself. */
  function creep() {
    if (from < 0 || landing) return;
    if (box) {
      const b = box.getBoundingClientRect();
      // Bars lie over the ends of a page, where it has room for them.
      const { paddingTop, paddingBottom } = getComputedStyle(box);
      const top = b.top + parseFloat(paddingTop) + 48, bottom = b.bottom - parseFloat(paddingBottom) - 48;
      const by = lastY < top ? lastY - top : lastY > bottom ? lastY - bottom : 0;
      if (by) {
        box.scrollTop += by / 5;
        place();
      }
    }
    frame = requestAnimationFrame(creep);
  }
  function up(e: PointerEvent, id: string) {
    if (from < 0 || landing) return;
    cancelAnimationFrame(frame);
    if (!moved) {
      from = to = -1;
      if (e.type === 'pointerup') picked = picked === id ? '' : id;
      return;
    }
    if (e.type === 'pointercancel') to = from;
    // It glides to its place, and then the list changes under the picture.
    landing = true;
    shift = offset(to);
    setTimeout(land, prefs.reader ? 0 : 160);
  }
  const offset = (n: number) => tops[n] - tops[from] + (heightAt(n) - high) / 2 * (n > from ? 1 : -1);
  const heightAt = (n: number) => (list.children[n] as HTMLElement).offsetHeight;
  function land() {
    const [a, b] = [from, to];
    still = true;
    from = to = -1;
    shift = 0;
    landing = false;
    if (a !== b) {
      onmove(a, b);
      ondone?.();
    }
    requestAnimationFrame(() => requestAnimationFrame(() => (still = false)));
  }
  const slide = (i: number) => {
    if (from < 0 || !moved) return null;
    if (i === from) return `translateY(${shift}px)`;
    if (i > from && i <= to) return `translateY(${-high - gap}px)`;
    if (i < from && i >= to) return `translateY(${high + gap}px)`;
    return null;
  };

  /** One place up or down, or to an end. The rows trade places before the eyes. */
  function go(i: number, target: number) {
    if (target < 0 || target >= items.length || target === i) return;
    const before = new Map([...list.children].map((r) => [(r as HTMLElement).dataset.row, (r as HTMLElement).offsetTop]));
    const id = items[i].id;
    onmove(i, target);
    ondone?.();
    setTimeout(() => {
      for (const r of list.children as Iterable<Element> as HTMLElement[]) {
        const was = before.get(r.dataset.row);
        const by = was === undefined ? 0 : was - r.offsetTop;
        if (by && !prefs.reader) r.animate([{ transform: `translateY(${by}px)` }, { transform: 'none' }], { duration: 170, easing: 'ease-out' });
      }
      const mine = [...list.children].find((r) => (r as HTMLElement).dataset.row === id);
      mine?.scrollIntoView({ block: 'nearest' });
    });
  }
  function key(e: KeyboardEvent, i: number) {
    const by = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (e.key === 'Enter' || e.key === ' ') picked = picked === items[i].id ? '' : items[i].id;
    else if (by) go(i, i + by);
    else return;
    e.preventDefault();
  }
</script>

<ul bind:this={list} class={{ grouped: true, still, carrying: from >= 0 && moved }}>
  {#each items.slice(0, ready()) as item, i (item.id)}
    <li data-row={item.id} class={{ dragged: i === from && moved, landing: i === from && landing, picked: picked === item.id }} style:transform={slide(i)}>
      <button class="grip" aria-label={t('drag')} aria-expanded={picked === item.id} onpointerdown={(e) => down(e, i)} onpointermove={move}
        onpointerup={(e) => up(e, item.id)} onpointercancel={(e) => up(e, item.id)} onkeydown={(e) => key(e, i)}><Icon name="drag" /></button>
      {@render row(item)}
      {#if picked === item.id}
        <div class="steps">
          <button aria-label={t('moveTop')} disabled={!i} onclick={() => go(i, 0)}><Icon name="top" /></button>
          <button aria-label={t('moveUp')} disabled={!i} onclick={() => go(i, i - 1)}><Icon name="up" /></button>
          <button aria-label={t('moveDown')} disabled={i === items.length - 1} onclick={() => go(i, i + 1)}><Icon name="down" /></button>
        </div>
      {/if}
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
  li.landing {
    transition: transform 0.16s ease-out;
  }
  li.picked {
    background: var(--m3-primary-container);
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
  .steps {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    display: flex;
    padding-left: 24px;
    border-radius: inherit;
    background: linear-gradient(90deg, transparent, var(--m3-primary-container) 24px);
  }
  .steps button {
    width: 46px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--m3-on-primary-container);
  }
</style>
