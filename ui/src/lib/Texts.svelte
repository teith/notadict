<script lang="ts">
  // Search in the text of articles.
  import { backend, type Dict, type TextHit, type Within } from './backend';
  import { count, t } from './i18n';
  import { now } from './prepare.svelte.ts';
  import { prefs } from './settings.svelte.ts';

  let { query, dicts, within, onopen, onbuild, ontry }: {
    query: string;
    dicts: Dict[];
    within: Within;
    onopen: (hit: TextHit, e?: Event) => void;
    onbuild: (ids: string[]) => void;
    /** Puts an example into the search field. */
    ontry: (query: string) => void;
  } = $props();

  let hits = $state.raw<TextHit[]>([]);
  let next = $state.raw<[number, number] | null>(null);
  let missing = $state.raw<string[]>([]);
  let searched = $state(false);
  let error = $state('');
  let end = $state<HTMLElement>();
  let asked = 0;

  async function more(fresh = false) {
    const mine = ++asked;
    try {
      const r = await backend.call('texts', { query, from: fresh ? null : next, ...within });
      if (mine !== asked) return;
      hits = fresh ? r.hits : [...hits, ...r.hits];
      next = r.next;
      missing = r.missing;
      searched = true;
      error = '';
    } catch (e) {
      if (mine === asked) error = t('error', String(e));
    }
  }
  $effect(() => {
    // Again when another dictionary is ready.
    void [query, within, dicts.filter((d) => d.texts).length];
    void more(true);
  });
  $effect(() => {
    if (!end || !next) return;
    const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void more(), { root: end.closest('main'), rootMargin: '800px' });
    seen.observe(end);
    return () => seen.disconnect();
  });
  /** Without those that the reader did not want. */
  let lacking = $derived(missing.filter((id) => !prefs.textsNot.includes(id)));
  let bytes = $derived(dicts.filter((d) => lacking.includes(d.id)).reduce((n, d) => n + d.size, 0));
</script>

<p class="about">{query ? t('textsAbout', query) : t('textsHow')}</p>
{#if error}<p class="about">{error}</p>{/if}

{#if now.kind === 'texts'}
  <div class="box">
    <b>{t('textsBuilding', dicts.find((d) => d.id === now.id)?.name)}</b>
    <span class="bar"><i style:width={`${Math.round(now.part * 100)}%`}></i></span>
  </div>
{:else if lacking.length}
  <div class="box">
    <b>{count('textsMissing', lacking.length)}</b>
    <span>{t('textsWhy', String(Math.max(1, Math.round(bytes / 2e6))))}</span>
    <button class="primary" onclick={() => onbuild(lacking)}>{t('textsBuild')}</button>
  </div>
{/if}

{#if !query}
  <div class="box tips">
    <!-- A tap tries the example. -->
    {#each [['make decision', 'textsAny'], ['"make a decision"', 'textsPhrase'], ['decid*', 'textsEnding']] as const as [example, about] (example)}
      <button onclick={() => ontry(example)}><b dir="ltr">{example}</b><span>{t(about)}</span></button>
    {/each}
  </div>
{/if}
{#each hits as h, i (i)}
  <button class="hit" onclick={(e) => onopen(h, e)} oncontextmenu={(e) => onopen(h, e)} onauxclick={(e) => e.button === 1 && onopen(h, e)}>
    <b>{h.word}</b><small>{h.name}</small>
    <span>{#each h.text as piece, k (k)}{#if k % 2}<mark>{piece}</mark>{:else}{piece}{/if}{/each}</span>
  </button>
{/each}
{#if query && searched && !hits.length && !next && missing.length < dicts.length}<p class="about">{t('nothing')}</p>{/if}
<div bind:this={end}></div>

<style>
  .about {
    margin: 6px 24px 14px;
    color: var(--dim);
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .box,
  .hit {
    margin: 0 12px 10px;
    border-radius: 18px;
    background: var(--card);
    box-shadow: var(--shadow);
  }
  .box {
    padding: 16px 20px;
    line-height: 1.45;
  }
  .box b,
  .box span {
    display: block;
    overflow-wrap: anywhere;
  }
  .box span {
    color: var(--dim);
    font-size: 14px;
  }
  .box.tips {
    padding: 8px 0;
  }
  .tips button {
    display: block;
    width: 100%;
    padding: 8px 20px;
    text-align: inherit;
  }
  .tips button:active {
    background: var(--soft);
  }
  .tips b {
    color: var(--accent);
    font-size: 16px;
    font-weight: 600;
  }
  .box .primary {
    margin-top: 12px;
  }
  .box .bar {
    height: 4px;
    margin: 12px 0 4px;
    border-radius: 2px;
    background: var(--soft);
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.2s;
  }
  .hit {
    display: block;
    width: calc(100% - 24px);
    padding: 12px 20px;
    text-align: left;
  }
  .hit:active {
    background: var(--soft);
  }
  .hit b {
    font-size: 17px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  small {
    margin-left: 10px;
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
  }
  .hit span {
    display: block;
    margin-top: 3px;
    color: var(--dim);
    font-size: 15px;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }
  mark {
    background: none;
    color: var(--fg);
    font-weight: 700;
  }
</style>
