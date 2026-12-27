<script lang="ts">
  // All words of one dictionary.
  import { untrack } from 'svelte';
  import { backend, type Dict } from './backend';
  import type { WordList } from './headwords.svelte.ts';
  import { problem, t } from './i18n';

  let { dict, list, depth, onopen, onsay }: {
    dict: Dict;
    /** What was read of it before, if anything. */
    list: WordList;
    /** How far down it is to be opened, in pixels. */
    depth: number;
    onopen: (word: string, e?: Event) => void;
    onsay: (text: string) => void;
  } = $props();

  /** How far from the screen words are drawn. */
  const NEAR = 1500;
  /** The pieces that are drawn: one may have gone through a whole dictionary. Of the others there is only the height. */
  let drawn = $state(untrack(() => {
    let top = 0;
    return list.pieces.map((_, i) => {
      const from = top;
      top += list.heights[i] ?? 0;
      return !list.heights[i] || (top > depth - NEAR && from < depth + screen.height + NEAR);
    });
  }));
  let box = $state<HTMLElement>();
  let saving = $state(false);
  let end = $state<HTMLElement>();
  let asked = 0;

  async function more(fresh = false) {
    if (!fresh && list.next === null) return;
    const mine = ++asked;
    const { filter } = list;
    const from = fresh ? 0 : list.next!;
    const r = await backend.call('headwords', { id: dict.id, filter, from, limit: 200 }).catch((e) => void onsay(t('error', problem(e))));
    if (!r || mine !== asked) return;
    if (fresh) {
      [list.pieces, list.heights, drawn] = [[], [], []];
      box?.closest('main')?.scrollTo(0, 0);
    }
    if (r.words.length) {
      list.pieces = [...list.pieces, r.words];
      drawn.push(true);
    }
    list.next = r.next;
    list.asked = filter;
  }
  let kept = untrack(() => list.asked === list.filter);
  $effect(() => {
    void list.filter;
    // Come back to: the words are here.
    if (kept) return void (kept = false);
    const wait = setTimeout(() => void more(true), 150);
    return () => clearTimeout(wait);
  });
  $effect(() => {
    // Seen again after every piece, while its end is still on the screen.
    if (!end || !list.pieces.length || list.next === null) return;
    const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void more(), { root: end.closest('main'), rootMargin: '600px' });
    seen.observe(end);
    return () => seen.disconnect();
  });
  $effect(() => {
    if (!box || !list.pieces.length) return;
    const near = new IntersectionObserver((all) => {
      for (const x of all) drawn[+(x.target as HTMLElement).dataset.i!] = x.isIntersecting;
    }, { root: box.closest('main'), rootMargin: `${NEAR}px` });
    for (const piece of box.children) near.observe(piece);
    return () => near.disconnect();
  });

  async function save() {
    saving = true;
    try {
      const all: string[] = [];
      for (let from: number | null = 0; from !== null; ) {
        const r: { words: string[]; next: number | null } = await backend.call('headwords', { id: dict.id, filter: list.filter, from, limit: 50_000 });
        for (const w of r.words) all.push(w);
        from = r.next;
      }
      if (await backend.save(`${dict.name}.txt`, all.join('\n') + '\n')) onsay(t('saved'));
    } catch (e) {
      onsay(t('error', problem(e)));
    }
    saving = false;
  }
</script>

<div class="tools">
  <input bind:value={list.filter} type="text" placeholder={t('filter')} aria-label={t('filter')} autocomplete="off" autocapitalize="off" spellcheck="false" />
  <button class="plain" disabled={saving || !list.pieces.length} onclick={save}>{t('save')}</button>
</div>
<div bind:this={box}>
  {#each list.pieces as words, i (words)}
    <div data-i={i} style:height={drawn[i] ? null : `${list.heights[i]}px`} bind:contentRect={null, (r: DOMRectReadOnly | undefined) => { if (r?.height) list.heights[i] = r.height; }}>
      {#if drawn[i]}{#each words as w, n (n)}<button class="word" onclick={(e) => onopen(w, e)}>{w}</button>{/each}{/if}
    </div>
  {/each}
</div>
{#if list.next === null && !list.pieces.length}<p>{t('nothing')}</p>{/if}
<div bind:this={end}></div>

<style>
  .tools {
    position: sticky;
    /* The room for the bars, a padding of the page, is counted already. */
    top: 0;
    z-index: 1;
    display: flex;
    gap: 8px;
    padding: 2px 12px 10px;
    background: linear-gradient(var(--bg) 85%, transparent);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 48px;
    padding: 0 18px;
    border: 0;
    border-radius: 24px;
    background: var(--card);
    box-shadow: var(--shadow);
    color: var(--fg);
    font: inherit;
  }
  .word {
    display: block;
    width: 100%;
    min-height: 46px;
    padding: 6px 24px;
    text-align: left;
    font-size: 17px;
    overflow-wrap: anywhere;
  }
  .word:active {
    background: var(--soft);
  }
  p {
    padding: 0 24px;
    color: var(--dim);
  }
</style>
