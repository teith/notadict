<script lang="ts">
  // Everything about one dictionary.
  import { backend, type Dict } from './backend';
  import { changed, learnDates } from './dates.svelte.ts';
  import DictLook from './DictLook.svelte';
  import { arrow, date, formatName, number, problem, size, t, type Key } from './i18n';
  import Icon from './Icon.svelte';
  import IconPick from './IconPick.svelte';
  import { guessKinds, KINDS, type Kind } from './kinds';
  import { languageName } from './lang';
  import { language } from './language.svelte';
  import { ask, isAsked, now, refuse } from './prepare.svelte.ts';
  import { keepRules, kindsOf } from './rules';
  import { prefs } from './settings.svelte.ts';

  let { dict, dicts, onchange, onreindex, onremove, onwords, onsay }: {
    dict: Dict;
    /** All of them: groups with conditions depend on what each is about. */
    dicts: Dict[];
    onchange: (all: Dict[]) => void;
    onreindex: () => void;
    onremove: () => void;
    onwords: () => void;
    onsay: (text: string) => void;
  } = $props();

  let codes = $state<string[]>([]);
  void backend.call('codes', {}).then((c) => (codes = c.sort((a, b) => languageName(a).localeCompare(languageName(b)))));

  /** The path that file managers know. */
  let place = $derived(dict.path);
  /** Whether it lies where a file manager can get. */
  let near = $state(false);
  /** What the dictionary tells about itself: null for nothing, undefined while nobody knows yet. */
  let about = $state<string | null>();
  $effect(() => {
    let gone = false;
    const { id, path } = dict;
    void backend.place(path).then((p) => {
      if (gone) return;
      near = !!p;
      if (p) place = p;
    }, () => {});
    void backend.call('about', { id, lang: language.code }).catch(() => null).then((text) => !gone && (about = text));
    if (!backend.copies) void learnDates([dict]);
    return () => (gone = true);
  });
  async function show() {
    try {
      if (!(await backend.openFolder(dict.path))) onsay(t('openFolderNobody'));
    } catch (e) {
      onsay(t('error', problem(e)));
    }
  }
  let copied = $state(false);
  async function copy() {
    try {
      await backend.copy(place);
    } catch (e) {
      return onsay(t('error', problem(e)));
    }
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  let naming = $state(false);
  let name = $state('');
  const focus = (el: HTMLInputElement) => (el.focus(), el.select());
  async function rename(to: string) {
    try {
      onchange(await backend.call('rename', { id: dict.id, name: to }));
      naming = false;
    } catch (e) {
      onsay(t('error', problem(e)));
    }
  }

  async function set(from?: string, to?: string) {
    onchange(await backend.call('languages', { id: dict.id, from, to }));
  }

  let kinds = $derived(kindsOf(dict));
  const kindName = (k: Kind) => t(`kind_${k}` as Key);
  /** Without any it goes back to what the name tells. */
  function setKinds(to?: Kind[]) {
    if (to) prefs.kinds[dict.id] = to;
    else delete prefs.kinds[dict.id];
    void keepRules(dicts);
  }
  const flip = (k: Kind) => setKinds(KINDS.filter((x) => kinds.includes(x) !== (x === k)));
</script>

{#if naming}
  <form onsubmit={(e) => { e.preventDefault(); void rename(name); }}>
    <input bind:value={name} {@attach focus} type="text" dir="auto" maxlength="200" autocomplete="off" enterkeyhint="done" aria-label={t('rename')} placeholder={dict.title ?? dict.name} />
    <button class="primary">{t('save')}</button>
  </form>
{:else}
  <button class="item name" onclick={() => { name = dict.name; naming = true; }}><Icon name="pencil" />{t('rename')}</button>
{/if}
{#if dict.title}<button class="item" onclick={() => rename('')}>{t('nameOwn', dict.title)}</button>{/if}
<dl>
  <dt>{t('infoFormat')}</dt><dd>{formatName(dict.format) || '?'}, {size(dict.body || dict.size)}</dd>
  {#if dict.state === 'ready'}<dt>{t('infoWords')}</dt><dd>{number(dict.words)}</dd>{/if}
  <dt>{t('infoFile')}</dt><dd class="file"><span dir="ltr">{place}</span>{#if near}<button class="icon" aria-label={t('openFolder')} title={t('openFolder')} onclick={show}><Icon name="folder" /></button>{/if}<button class="icon" aria-label={t('copyPath')} title={t('copyPath')} onclick={copy}><Icon name={copied ? 'check' : 'copy'} /></button></dd>
  {#if !backend.copies}<dt>{t('infoDate')}</dt><dd>{changed(dict) ? date(new Date(changed(dict)!), { day: 'numeric', month: 'long', year: 'numeric' }) : '—'}</dd>{/if}
  {#if dict.error}<dt>{t('infoError')}</dt><dd class="bad">{problem(dict.error)}{#if problem(dict.error) !== dict.error}<small dir="ltr">{dict.error}</small>{/if}</dd>{/if}
</dl>
{#if about}
  <details>
    <summary>{t('infoAbout')}</summary>
    <p dir="auto">{about}</p>
  </details>
{:else}<p class="none">{about === null ? t('infoNoAbout') : ''}</p>{/if}
<div class="langs">
  {#each [['from', 'langFrom'], ['to', 'langTo']] as const as [key, title] (key)}
    <label>{t(title)}
      <select value={dict[key]} onchange={(e) => (key === 'from' ? set(e.currentTarget.value, dict.to) : set(dict.from, e.currentTarget.value))}>
        <option value="">{t('langUnknown')}</option>
        {#each codes as c (c)}<option value={c}>{languageName(c)}</option>{/each}
      </select>
    </label>
  {/each}
</div>
{#if dict.own}
  <button class="item" onclick={() => set()}>{t('langOwn', `${languageName(dict.own[0])} ${arrow()} ${languageName(dict.own[1])}`)}</button>
{/if}
<div class="kinds" role="group" aria-labelledby="dict-kind">
  <p id="dict-kind">{t('ruleKind')}</p>
  {#each KINDS as k (k)}<button class={{ on: kinds.includes(k) }} aria-pressed={kinds.includes(k)} onclick={() => flip(k)}>{kindName(k)}</button>{/each}
</div>
{#if prefs.kinds[dict.id]}
  <button class="item" onclick={() => setKinds()}>{t('kindOwn', guessKinds(dict).map(kindName).join(', ') || '—')}</button>
{/if}
<IconPick {dict} {onsay} />
{#if dict.state === 'ready'}
  <DictLook id={dict.id} />
  <button class="item" onclick={onwords}>{t('allWords')}</button>
  {#if dict.texts}<button class="item" onclick={async () => { refuse(dict.id); onchange(await backend.call('forget_text', { id: dict.id })); }}>{t('textsForget')}</button>
  {:else}<button class="item" disabled={isAsked(dict.id)} onclick={() => ask([dict.id])}>{t('textsBuildOne')}{#if isAsked(dict.id)}<small>{now.kind === 'texts' && now.id === dict.id ? `${Math.round(now.part * 100)}%` : t('prepWaits')}</small>{/if}</button>{/if}
{/if}
<button class="item" onclick={onreindex}>{t('reindex')}</button>
<button class="item bad" onclick={onremove}>{t(backend.copies ? 'remove' : 'deleteFiles')}</button>

<style>
  form {
    display: flex;
    gap: 10px;
    padding: 0 20px 12px;
  }
  form input {
    flex: 1;
    min-width: 0;
    padding: 11px 14px;
    border: 0;
    border-radius: 14px;
    background: var(--soft);
    color: var(--fg);
    font: inherit;
    font-size: 16px;
  }
  .item.name {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 16px;
    margin: 0 24px 16px;
    font-size: 15px;
  }
  dt {
    color: var(--dim);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .file {
    display: flex;
    align-items: center;
    min-height: 20px;
  }
  .file span {
    flex: 1;
    min-width: 0;
  }
  .file .icon {
    flex: none;
    margin: -8px -12px -8px 4px;
    color: var(--dim);
  }
  .file .icon:not(:last-child) {
    margin-right: -4px;
  }
  summary,
  .none {
    min-height: 50px;
    margin: 0;
    padding: 14px 24px;
  }
  summary {
    cursor: pointer;
  }
  .none {
    color: var(--dim);
  }
  details p {
    margin: 0 24px 16px;
    font-size: 15px;
    line-height: 1.45;
    white-space: pre-line;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }
  .langs {
    display: flex;
    gap: 12px;
    padding: 0 24px 12px;
  }
  .langs label {
    flex: 1;
    min-width: 0;
    color: var(--dim);
    font-size: 13px;
  }
  .langs select {
    width: 100%;
    margin-top: 4px;
  }
  .kinds {
    display: flex;
    flex-wrap: wrap;
    padding: 0 16px 4px 24px;
  }
  .kinds p {
    width: 100%;
    margin: 0 0 6px;
    color: var(--dim);
    font-size: 13px;
  }
  .kinds button {
    min-height: 40px;
    margin: 0 8px 8px 0;
    padding: 4px 13px;
    border: 1px solid var(--m3-outline-variant);
    border-radius: 12px;
    font-size: 14px;
    font-weight: 500;
  }
  .kinds .on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .item {
    display: block;
    width: 100%;
    min-height: 50px;
    padding: 8px 24px;
    text-align: left;
  }
  small {
    margin-inline-start: 8px;
  }
  .item:active {
    background: var(--soft);
  }
  .bad small {
    display: block;
    opacity: 0.8;
  }
  .bad {
    color: var(--bad);
  }
</style>
