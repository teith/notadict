<script lang="ts">
  // A group by its conditions: what is chosen above, and at once what comes of it below.
  import { onMount } from 'svelte';
  import type { Dict } from './backend';
  import { langLabel, newId, pairOf } from './groups.svelte';
  import { count, formatName, number, t, type Key } from './i18n';
  import Icon from './Icon.svelte';
  import { KINDS, type Kind } from './kinds';
  import { languageName, pairName } from './lang';
  import { opened } from './opened';
  import { hasSound } from './recordings.svelte.ts';
  import Rows from './Rows.svelte';
  import { asksNothing, kindsOf, meets, noRule, sidesOf, sift } from './rules';
  import type { Group, Rule } from './settings.svelte.ts';

  let { dicts: listed, group, ondone, onclose, onhand }: {
    dicts: Dict[];
    /** The one being changed; none for a new one. */
    group?: Group;
    ondone: (g: Group) => void;
    onclose: () => void;
    /** The reader would rather choose the dictionaries one by one. */
    onhand: () => void;
  } = $props();

  /** Plain ones: every condition goes through all of them. */
  let dicts = $derived<Dict[]>($state.snapshot(listed));
  const copy = <T,>(x: T): T => JSON.parse(JSON.stringify(x));
  // What is changed here counts only when it is done.
  // svelte-ignore state_referenced_locally
  const was: Group | undefined = group && (copy($state.snapshot(group)) as Group);
  /** A group that the reader has chosen by hand keeps its dictionaries, one by languages becomes these conditions. */
  function begin(): Rule {
    if (was?.rule) return was.rule;
    if (was?.auto?.by !== 'languages') return noRule();
    const [a, b = a] = was.auto.of.split(',');
    return { ...noRule(), from: [a], to: [b], both: a !== b };
  }
  let rule = $state(begin());
  let name = $state(was?.name ?? '');
  let own = $state.raw<string[]>(was?.own ?? (was && !was.rule && !was.auto ? was.dicts : []));
  let out = $state.raw<string[]>(was?.out ?? []);
  let has = $state(''), not = $state('');

  const wordsOf = (s: string) => s.toLowerCase().split(/[,;]/).map((w) => w.trim()).filter(Boolean);
  const together = (list: string[], typed: string) => [...new Set([...list, ...wordsOf(typed)])];
  /** Words count while they are typed: nobody has to find the button first. */
  let asked = $derived<Rule>({ ...rule, has: together(rule.has, has), not: together(rule.not, not) });
  let empty = $derived(asksNothing(asked));
  const many = (change: Partial<Rule>) => dicts.reduce((n, d) => n + +meets({ ...asked, ...change }, d, hasSound), 0);

  /** Values that dictionaries have, the most frequent first. */
  function values(of: (d: Dict) => readonly string[]) {
    const all = new Map<string, number>();
    for (const d of dicts) for (const v of of(d)) if (v) all.set(v, (all.get(v) ?? 0) + 1);
    return [...all].sort((a, b) => b[1] - a[1]).map(([v]) => v);
  }
  let froms = $derived(values((d) => [sidesOf(d)[0]]));
  let tos = $derived(values((d) => [sidesOf(d)[1]]));
  let kinds = $derived.by(() => {
    const there = new Set(dicts.flatMap(kindsOf));
    return KINDS.filter((k) => there.has(k) || rule.kinds.includes(k));
  });
  let formats = $derived(values((d) => [d.format]));
  /** Dozens of languages would hide everything else. */
  const FEW = 8;
  let whole = $state({ from: false, to: false });

  type List = 'from' | 'to' | 'kinds' | 'formats' | 'has' | 'not';
  const flip = (key: List, v: string) => (rule[key] = rule[key].includes(v) ? rule[key].filter((x) => x !== v) : [...rule[key], v]);
  function take(e: SubmitEvent, key: 'has' | 'not') {
    e.preventDefault();
    rule[key] = asked[key];
    if (key === 'has') has = '';
    else not = '';
  }

  let result = $derived.by(() => {
    if (empty && !own.length) return [];
    const all = new Map(dicts.map((d) => [d.id, d]));
    // Nothing asked for would be everything.
    const ids = empty ? own : sift({ dicts: was?.dicts ?? [], rule: asked, own, out }, dicts.map((d) => ({ ...d, state: 'ready' })), hasSound);
    return ids.flatMap((id) => all.get(id) ?? []);
  });
  /** Taken out by hand, although they would fit. */
  let gone = $derived(empty ? 0 : dicts.filter((d) => out.includes(d.id) && meets(asked, d, hasSound)).length);
  function drop(id: string) {
    own = own.filter((x) => x !== id);
    out = [...out, id];
  }

  /** "En-Ru: slang, idioms" */
  let suggested = $derived.by(() => {
    const { from, to } = asked;
    const langs = from.length === 1 && to.length === 1 ? langLabel(`lang:${from[0]}-${to[0]}`) : [...new Set([...from, ...to])].map(languageName).join(', ');
    const rest = [...asked.kinds.map((k) => t(`kind_${k}` as Key).toLowerCase()), ...asked.has, ...asked.formats.map(formatName), ...(asked.sound ? [t('hasSound').toLowerCase()] : [])].join(', ');
    const all = langs && rest ? `${langs}: ${rest}` : langs || (rest && rest[0].toUpperCase() + rest.slice(1));
    return all.length > 40 ? `${all.slice(0, 39).trimEnd()}…` : all;
  });
  function done() {
    const g: Group = { ...(was ?? { id: newId() }), name: name.trim() || suggested || t('groupUnnamed'), dicts: [] };
    delete g.auto;
    delete g.rule;
    delete g.own;
    delete g.out;
    // Those that are missing now keep their places, see sift().
    if (empty) g.dicts = own;
    else Object.assign(g, { rule: copy($state.snapshot(asked)), own, out, dicts: sift({ dicts: was?.dicts ?? [], rule: asked, own, out }, dicts, hasSound) });
    ondone(g);
  }

  let top: HTMLElement;
  onMount(() => {
    top.scrollIntoView();
    const close = () => onclose();
    opened.push(close);
    return () => {
      const i = opened.indexOf(close);
      if (i >= 0) opened.splice(i, 1);
    };
  });
</script>

{#snippet chip(on: boolean, name: string, n: number, act: () => void)}
  <button class={['chip', { on, none: !n && !on }]} aria-pressed={on} onclick={act}>{name}<small>{number(n)}</small></button>
{/snippet}
{#snippet langs(key: 'from' | 'to', all: string[])}
  <p>{t(key === 'from' ? 'langFrom' : 'langTo')}</p>
  <div class="chips">
    {#each all.filter((c, i) => whole[key] || i < FEW || rule[key].includes(c)) as c (c)}{@render chip(rule[key].includes(c), languageName(c), many({ [key]: [c] }), () => flip(key, c))}{/each}
    {#if all.length > FEW && !whole[key]}<button class="chip more" onclick={() => (whole[key] = true)}>{t('ruleMore')}</button>{/if}
  </div>
{/snippet}
{#snippet words(key: 'has' | 'not')}
  <p id="rule-{key}">{t(key === 'has' ? 'ruleHas' : 'ruleNot')}</p>
  {#if rule[key].length}
    <div class="chips">{#each rule[key] as w (w)}<button class="chip on" aria-label={t('ruleDrop', w)} onclick={() => flip(key, w)}>{w}<Icon name="close" /></button>{/each}</div>
  {/if}
  <form onsubmit={(e) => take(e, key)}>
    {#if key === 'has'}<input bind:value={has} type="text" placeholder="oxford, collins" aria-labelledby="rule-has" autocomplete="off" autocapitalize="off" spellcheck="false" />
    {:else}<input bind:value={not} type="text" placeholder="medical" aria-labelledby="rule-not" autocomplete="off" autocapitalize="off" spellcheck="false" />{/if}
    <button class="chip" disabled={!wordsOf(key === 'has' ? has : not).length}>{t('ruleAdd')}</button>
  </form>
{/snippet}

<div class="head" bind:this={top}>
  <button class="icon" aria-label={t('back')} onclick={onclose}><Icon name="back" /></button>
  <h1>{t(was ? 'ruleTitle' : 'groupNew')}</h1>
  {#if !empty}<button class="link" onclick={() => { rule = noRule(); has = not = ''; }}>{t('clear')}</button>{/if}
</div>
<input class="name" bind:value={name} type="text" maxlength="40" autocomplete="off" aria-label={t('groupName')} placeholder={suggested || t('groupName')} />

<section>
  <h2>{t('ruleLangs')}</h2>
  {@render langs('from', froms)}
  {@render langs('to', tos)}
  {#if (rule.from.length && rule.to.length) || rule.both}
    <div class="chips both">{@render chip(rule.both, t('ruleBoth'), many({ both: true }), () => (rule.both = !rule.both))}</div>
  {/if}
</section>
<section>
  <h2>{t('ruleKind')}</h2>
  <div class="chips">{#each kinds as k (k)}{@render chip(rule.kinds.includes(k), t(`kind_${k}` as Key), many({ kinds: [k] }), () => flip('kinds', k))}{/each}</div>
</section>
<section>
  <h2>{t('ruleName')}</h2>
  {@render words('has')}
  {@render words('not')}
</section>
<section>
  <h2>{t('ruleElse')}</h2>
  <div class="chips">
    {@render chip(rule.sound, t('hasSound'), many({ sound: true }), () => (rule.sound = !rule.sound))}
    {#each formats as f (f)}{@render chip(rule.formats.includes(f), formatName(f), many({ formats: [f] }), () => flip('formats', f))}{/each}
  </div>
</section>

{#if empty && !result.length}
  <p class="hint">{t('ruleEmpty')}</p>
  {#if !was}<p class="hint"><button class="link" onclick={onhand}>{t('ruleHand')}</button></p>{/if}
{:else}
  <div class="found"><h2>{t('ruleFound')}</h2>{#if gone}<button class="link" onclick={() => (out = [])}>{t('ruleReturn', number(gone))}</button>{/if}</div>
  {#if !result.length}<p class="hint">{t('ruleNothing')}</p>{/if}
  <ul>
    <Rows items={result} id={(d) => d.id}>
      {#snippet row(d)}
        <li>
          <span><b dir="auto">{d.name}</b><small>{formatName(d.format)}{#if pairOf(d)}&ensp;{pairName(d.from, d.to, '?')}{/if}{#if kindsOf(d).length}&ensp;{kindsOf(d).map((k: Kind) => t(`kind_${k}` as Key).toLowerCase()).join(', ')}{/if}</small></span>
          <button class="icon" aria-label={t('ruleDrop', d.name)} title={t('ruleDrop', d.name)} onclick={() => drop(d.id)}><Icon name="close" /></button>
        </li>
      {/snippet}
    </Rows>
  </ul>
{/if}
<div class="total">
  <span role="status"><b>{count('dictsCount', result.length)}</b>{#if !empty}<small>{t('ruleJoin')}</small>{/if}</span>
  <button class="primary" disabled={empty && !result.length} onclick={done}>{t('ruleDone')}</button>
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    margin: 0 12px 6px 6px;
  }
  h1 {
    flex: 1;
    min-width: 0;
    margin: 0 6px;
    font-size: 22px;
  }
  .link {
    min-height: 44px;
    padding: 0 12px;
    color: var(--accent);
    font-size: 14px;
    font-weight: 600;
  }
  input {
    min-width: 0;
    height: 44px;
    padding: 0 18px;
    border: 0;
    border-radius: 22px;
    font-size: 15px;
  }
  .name {
    display: block;
    width: calc(100% - 24px);
    height: 50px;
    margin: 0 12px 12px;
    border-radius: 25px;
    background: var(--m3-surface-high);
    color: var(--m3-primary);
    font-size: 17px;
    font-weight: 600;
  }
  section {
    margin: 0 12px var(--group-gap);
    padding: 14px;
    border-radius: var(--group-inner);
    background: var(--card);
  }
  .name + section {
    border-top-left-radius: var(--group-outer);
    border-top-right-radius: var(--group-outer);
  }
  section:last-of-type {
    margin-bottom: 12px;
    border-bottom-left-radius: var(--group-outer);
    border-bottom-right-radius: var(--group-outer);
  }
  h2 {
    margin: 0 0 8px;
    color: var(--accent);
    font-size: 14px;
    letter-spacing: 0;
  }
  section p {
    margin: 0 0 6px;
    color: var(--dim);
    font-size: 13px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    margin: 0 -8px 4px 0;
  }
  .chip {
    display: flex;
    align-items: center;
    min-height: 40px;
    max-width: 100%;
    margin: 0 8px 8px 0;
    padding: 4px 13px;
    border: 1px solid var(--m3-outline-variant);
    border-radius: 12px;
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .chip small {
    margin-left: 6px;
    color: var(--dim);
    font-size: 13px;
  }
  .chip :global(svg) {
    width: 16px;
    height: 16px;
    margin-left: 6px;
  }
  .chip.on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .chip.on small {
    color: inherit;
  }
  .chip.none {
    border-color: transparent;
    color: var(--dim);
  }
  .chip.more {
    color: var(--accent);
  }
  .chip:disabled {
    opacity: 0.5;
  }
  form {
    display: flex;
    margin-bottom: 10px;
  }
  form input {
    flex: 1;
    margin-right: 8px;
    background: var(--bg);
  }
  form .chip {
    min-height: 44px;
    margin: 0;
  }
  .found {
    display: flex;
    align-items: center;
    min-height: 44px;
    margin: 0 12px 0 24px;
  }
  .found h2 {
    flex: 1;
    margin: 0;
  }
  .hint {
    margin: 4px 24px 8px;
    color: var(--dim);
  }
  .hint .link {
    padding: 0;
  }
  ul {
    display: flex;
    flex-direction: column;
    list-style: none;
    margin: 0 12px 12px;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    min-height: 54px;
    margin-bottom: var(--group-gap);
    padding-left: 18px;
    border-radius: var(--group-inner);
    background: var(--m3-surface-high);
  }
  li:first-child {
    border-top-left-radius: var(--group-outer);
    border-top-right-radius: var(--group-outer);
  }
  li:last-child {
    border-bottom-left-radius: var(--group-outer);
    border-bottom-right-radius: var(--group-outer);
  }
  li > span,
  .total span {
    flex: 1;
    min-width: 0;
  }
  li b,
  small {
    display: block;
  }
  li b,
  li small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li b {
    font-size: 15px;
    font-weight: 550;
  }
  li small,
  .total small {
    color: var(--dim);
    font-size: 12px;
  }
  li .icon {
    color: var(--dim);
  }
  li :global(svg) {
    width: 20px;
    height: 20px;
  }
  .total {
    /* Above the bar at the bottom: the padding of the page is counted already. */
    position: sticky;
    bottom: 0;
    z-index: 4;
    display: flex;
    align-items: center;
    min-height: 64px;
    margin: 8px 12px 0;
    padding: 6px 8px 6px 20px;
    border-radius: 32px;
    background: var(--m3-surface-highest);
    box-shadow: var(--bar-shadow);
  }
  .total b {
    font-size: 17px;
  }
</style>
