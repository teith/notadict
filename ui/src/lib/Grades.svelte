<script module lang="ts">
  /** What the reader has compared with last, for the next word. */
  let last = '';
</script>

<script lang="ts">
  // How roots change in a language, as the reader's dictionaries show it: "ie" and "u" in "fließen" and "Fluss", and how
  // many roots do the same. Or what answers to what in words of one origin of two languages: "z" and "t" in "zehn" and
  // "ten". See `related_grades` and `related_sounds` in the core.
  import { backend, type Answer, type Grade } from './backend';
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

  /** So many pairs stand in a line that is closed, and so many letters in the one that hides those of two scripts. */
  const SOME = 4;
  const LETTERS = 12;
  /** For what one of two languages has lost. */
  const NOTHING = '∅';

  /** A line of the table. */
  interface Row { key: string; turn: string; pairs: [string, string][]; sure: number; roots: string }
  interface Part { name: string; rows: Row[]; usual: Row[] }

  // svelte-ignore state_referenced_locally
  let lang = $state(langs[0]);
  /** The languages that this one may be compared with, and the chosen one. */
  let others = $state.raw<string[]>([]);
  let other = $state('');
  let all = $state.raw<Part[]>();
  /** The lines that show what is in them: one with its pairs, and that one with the letters of two scripts. */
  let opened = $state('');
  let unfolded = $state('');
  $effect(() => {
    const of = lang;
    [others, other] = [[], ''];
    void backend.call('sound_langs', { lang: of, dicts: among }).then((r) => {
      if (of === lang) [others, other] = [r, r.includes(last) ? last : ''];
    }).catch(onfail);
  });
  $effect(() => {
    const [of, by] = [lang, other];
    [all, opened, unfolded] = [undefined, '', ''];
    void (by ? sounds(of, by) : grades(of)).then((r) => {
      if (of === lang && by === other) all = r.filter((p) => p.rows.length || p.usual.length);
    }).catch(onfail);
  });

  async function grades(of: string): Promise<Part[]> {
    const found = await backend.call('related_grades', { lang: of, dicts: among });
    const row = (g: Grade): Row => ({ key: g.vowels + g.turn.join(), turn: g.turn.join(' ~ '), pairs: g.pairs, sure: g.sure, roots: number(g.roots) });
    return ([['gradesVowels', true], ['gradesConsonants', false]] as const).map(([name, vowels]) => ({ name: t(name), rows: found.filter((g) => g.vowels === vowels).map(row), usual: [] }));
  }
  async function sounds(of: string, by: string): Promise<Part[]> {
    const found = await backend.call('related_sounds', { lang: of, other: by, dicts: among });
    const row = (a: Answer): Row => ({ key: a.place + a.two.join(), turn: a.two.map((x) => x || NOTHING).join(' ~ '), pairs: a.pairs, sure: a.sure, roots: `${number(a.roots)}/${number(a.of)}` });
    return (['soundsBefore', 'soundsVowel', 'soundsAfter'] as const).map((name, place) => {
      const [rows, usual] = [false, true].map((u) => found.filter((a) => a.place === place && a.usual === u).map(row));
      return { name: t(name), rows, usual };
    });
  }
</script>

{#snippet line(g: Row)}
  {const open = $derived(opened === g.key)}
  <div class={['row', { open }]}>
    <button aria-expanded={open} onclick={() => (opened = open ? '' : g.key)}>
      <b dir="auto">{g.turn}</b>
      {#if !open}<span dir="auto">{g.pairs.slice(0, SOME).map((p) => p.join(' ~ ')).join(', ')}</span>{/if}
      <small>{g.roots}</small>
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
{/snippet}

<div class="all">
  {#if langs.length > 1}<Variants names={langs} chosen={lang} label={languageName} onchoose={(l) => (lang = l)} />{/if}
  {#if others.length}
    <label>{t('soundsWith')}
      <select value={other} onchange={(e) => (other = last = e.currentTarget.value)}>
        <option value="">{t('soundsInside')}</option>
        {#each others as l (l)}<option value={l}>{languageName(l)}</option>{/each}
      </select>
    </label>
  {/if}
  <p>{t(other ? (all ? (all.length ? 'soundsAbout' : 'soundsNone') : 'soundsBusy') : all ? (all.length ? 'gradesAbout' : 'gradesNone') : 'gradesBusy')}</p>
  {#each all as { name, rows, usual } (name)}
    <h3>{name}</h3>
    {#each rows as g (g.key)}{@render line(g)}{/each}
    {#if usual.length}
      {const open = $derived(unfolded === name)}
      <div class="row">
        <button aria-expanded={open} onclick={() => (unfolded = open ? '' : name)}>
          <b class="usual">{t('soundsUsual')}</b>
          {#if !open}<span dir="auto">{usual.slice(0, LETTERS).map((g) => g.turn).join(', ')}</span>{/if}
          <small>{number(usual.length)}</small>
        </button>
      </div>
      {#if open}{#each usual as g (g.key)}{@render line(g)}{/each}{/if}
    {/if}
  {/each}
</div>

<style>
  .all {
    padding: 0 12px;
  }
  .all > :global(div:first-child) {
    margin-left: 12px;
  }
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    margin: 0 12px 12px;
    font-size: 15px;
  }
  select {
    flex: 1;
    min-width: 160px;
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
  .usual {
    color: var(--dim);
    font-size: 15px;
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
