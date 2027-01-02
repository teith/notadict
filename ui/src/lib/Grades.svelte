<script lang="ts">
  // How roots change in a language, as the reader's dictionaries show it: "ie" and "u" in "fließen" and "Fluss", and how
  // many roots do the same. See `related_grades` in the core.
  import { backend, type Grade } from './backend';
  import { number, t } from './i18n';
  import { languageName } from './lang';
  import Variants from './Variants.svelte';

  let { langs, among, onopen, onfail }: {
    /** Of the word that the list was opened from, the likeliest one first. */
    langs: string[];
    /** The dictionaries that the reader searches in. */
    among: string[];
    onopen: (word: string, e: Event) => void;
    onfail: (e: unknown) => void;
  } = $props();

  /** So many pairs stand in a line that is closed. */
  const SOME = 4;

  // svelte-ignore state_referenced_locally
  let lang = $state(langs[0]);
  let all = $state.raw<Grade[]>();
  /** The line that shows all its pairs. */
  let opened = $state('');
  $effect(() => {
    const of = lang;
    [all, opened] = [undefined, ''];
    void backend.call('related_grades', { lang: of, dicts: among }).then((r) => {
      if (of === lang) all = r;
    }).catch(onfail);
  });
  let parts = $derived([['gradesVowels', true], ['gradesConsonants', false]].map(([name, vowels]) => ({ name: name as 'gradesVowels' | 'gradesConsonants', rows: (all ?? []).filter((g) => g.vowels === vowels) })).filter((p) => p.rows.length));
</script>

<div class="all">
  {#if langs.length > 1}<Variants names={langs} chosen={lang} label={languageName} onchoose={(l) => (lang = l)} />{/if}
  <p>{all && !all.length ? t('gradesNone') : all ? t('gradesAbout') : t('gradesBusy')}</p>
  {#each parts as { name, rows } (name)}
    <h3>{t(name)}</h3>
    {#each rows as g (g.turn.join())}
      {const key = $derived(name + g.turn.join())}
      {const open = $derived(opened === key)}
      <div class={['row', { open }]}>
        <button aria-expanded={open} onclick={() => (opened = open ? '' : key)}>
          <b dir="auto">{g.turn.join(' ~ ')}</b>
          {#if !open}<span dir="auto">{g.pairs.slice(0, SOME).map((p) => p.join(' ~ ')).join(', ')}</span>{/if}
          <small>{number(g.roots)}</small>
        </button>
        {#if open}
          {#each [g.pairs.slice(0, g.sure), g.pairs.slice(g.sure)] as pairs, maybe (maybe)}{#if pairs.length}
          {#if maybe}<h4>{t('relMaybe')}</h4>{/if}
          <div class="pairs">
            {#each pairs as pair, n (n)}
              <div dir="auto">{#each pair as w, i (i)}{#if i}<i>~</i>{/if}<button onclick={(e) => onopen(w, e)} oncontextmenu={(e) => onopen(w, e)}>{w}</button>{/each}</div>
            {/each}
          </div>
          {/if}{/each}
        {/if}
      </div>
    {/each}
  {/each}
</div>

<style>
  .all {
    padding: 0 12px;
  }
  .all > :global(div:first-child) {
    margin-left: 12px;
  }
  p {
    margin: 0 12px 6px;
    color: var(--dim);
    font-size: 14px;
    line-height: 1.4;
  }
  h3 {
    margin: 16px 12px 4px;
    color: var(--accent);
    font-size: 14px;
    font-weight: 600;
    line-height: 1.3;
  }
  .row {
    border-radius: 16px;
  }
  .open {
    background: var(--soft);
  }
  .row > button {
    display: flex;
    align-items: baseline;
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border-radius: inherit;
    line-height: 1.35;
    text-align: left;
  }
  .row > button:active {
    background: var(--soft);
  }
  b {
    flex: none;
    min-width: 84px;
    margin-right: 10px;
    font-size: 17px;
    font-weight: 600;
  }
  span {
    flex: 1;
    min-width: 0;
    color: var(--dim);
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  small {
    margin-left: auto;
    padding-left: 10px;
    color: var(--dim);
    font-size: 13px;
  }
  h4 {
    margin: 2px 12px 0;
    color: var(--dim);
    font-size: 13px;
    font-weight: 400;
  }
  .pairs {
    display: flex;
    flex-wrap: wrap;
    padding: 0 6px 8px;
  }
  .pairs > div {
    display: flex;
    align-items: center;
    max-width: 100%;
    margin-right: 8px;
  }
  .pairs button {
    min-width: 0;
    min-height: 36px;
    padding: 4px 6px;
    border-radius: 10px;
    font-size: 16px;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .pairs button:active {
    background: var(--m3-secondary-container);
  }
  .pairs i {
    color: var(--dim);
    font-style: normal;
  }
</style>
