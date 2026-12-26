<script lang="ts">
  // All words of one dictionary.
  import { backend, type Dict } from './backend';
  import { t } from './i18n';

  let { dict, onopen, onsay }: { dict: Dict; onopen: (word: string, e?: Event) => void; onsay: (text: string) => void } = $props();

  let filter = $state('');
  let words = $state<string[]>([]);
  let next = $state<number | null>(0);
  let saving = $state(false);
  let end = $state<HTMLElement>();
  let asked = 0;

  async function more(fresh = false) {
    if (!fresh && next === null) return;
    const mine = ++asked;
    const from = fresh ? 0 : next!;
    const r = await backend.call('headwords', { id: dict.id, filter, from, limit: 200 }).catch((e) => void onsay(t('error', String(e))));
    if (!r || mine !== asked) return;
    words = fresh ? r.words : [...words, ...r.words];
    next = r.next;
  }
  $effect(() => {
    void filter;
    void dict.id;
    const wait = setTimeout(() => void more(true), 150);
    return () => clearTimeout(wait);
  });
  $effect(() => {
    // Seen again after every piece, while its end is still on the screen.
    if (!end || !words.length || next === null) return;
    const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void more(), { rootMargin: '600px' });
    seen.observe(end);
    return () => seen.disconnect();
  });

  async function save() {
    saving = true;
    try {
      const all: string[] = [];
      for (let from: number | null = 0; from !== null; ) {
        const r: { words: string[]; next: number | null } = await backend.call('headwords', { id: dict.id, filter, from, limit: 50_000 });
        for (const w of r.words) all.push(w);
        from = r.next;
      }
      if (await backend.save(`${dict.name}.txt`, all.join('\n') + '\n')) onsay(t('saved'));
    } catch (e) {
      onsay(t('error', String(e)));
    }
    saving = false;
  }
</script>

<div class="tools">
  <input bind:value={filter} type="text" placeholder={t('filter')} aria-label={t('filter')} autocomplete="off" autocapitalize="off" spellcheck="false" />
  <button class="plain" disabled={saving || !words.length} onclick={save}>{t('save')}</button>
</div>
{#each words as w, i (i)}<button class="word" onclick={(e) => onopen(w, e)}>{w}</button>{/each}
{#if next === null && !words.length}<p>{t('nothing')}</p>{/if}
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
