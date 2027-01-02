<script lang="ts">
  // Dictionaries, their order and the groups they make up.
  import { tick } from 'svelte';
  import { backend, type Dict, type Folder } from './backend';
  import { changed, learnDates } from './dates.svelte.ts';
  import DictIcon from './DictIcon.svelte';
  import { favorites } from './favorites.svelte.ts';
  import GroupBuild from './GroupBuild.svelte';
  import { inLang, isLang, keepLang, langLabel, langsOf, lettersOf, newId, setMember, sizeOf, sortOut } from './groups.svelte';
  import { count, date, formatName, number, problem, t, type Key } from './i18n';
  import Icon from './Icon.svelte';
  import { KINDS, type Kind } from './kinds';
  import { languageName, pairCodes, pairName } from './lang';
  import { language } from './language.svelte';
  import { opened } from './opened';
  import { ask, isAsked, roomOf } from './prepare.svelte.ts';
  import Prepared from './Prepared.svelte';
  import { prefs, type Group } from './settings.svelte.ts';
  import Pull from './Pull.svelte';
  import { hasSound, learnSounds } from './recordings.svelte.ts';
  import Rows from './Rows.svelte';
  import { mainKind } from './rules';
  import Sortable from './Sortable.svelte';

  let { dicts = $bindable(), chosen = $bindable(), dark, working, busy, onadd, oninfo, onfolders, onrefresh, onindex, onsay, onuse }: {
    dicts: Dict[];
    /** Id of the group on the screen, or `lang:en` for a language; empty for all dictionaries. */
    chosen: string;
    dark: boolean;
    /** Ids of the dictionaries being indexed, with commas between them. */
    working: string;
    busy: string;
    onadd: (files?: File[]) => void;
    oninfo: (d: Dict) => void;
    /** A folder is no longer used. */
    onfolders: () => void;
    /** Looks for new and changed dictionaries. */
    onrefresh: () => Promise<void>;
    /** Indexes new dictionaries. */
    onindex: () => void;
    onsay: (text: string) => void;
    /** Searches in this group or in these languages from now on. */
    onuse: (id: string) => void;
  } = $props();

  let folderInput = $state<HTMLInputElement>();
  let fileInput = $state<HTMLInputElement>();
  let folders = $state<Folder[]>([]);
  let morphology = $state<{ path: string; words: number }[]>([]);
  $effect(() => {
    // Whenever the list changes.
    void dicts.length;
    void backend.folders().then((f) => (folders = f), () => {});
    void backend.call('morphology', {}).then((m) => (morphology = m), () => {});
  });
  async function forget(f: Folder) {
    if (!confirm(t('forgetAsk', f.name))) return;
    await backend.forgetFolder(f.id);
    onfolders();
  }

  let group = $derived(prefs.groups.find((g) => g.id === chosen));
  let langs = $derived(langsOf(dicts));
  /** Dictionaries whose languages the reader has to set by hand. When the last one has them, the whole list is back. */
  let unsure = $derived(dicts.filter((d) => inLang(d, 'lang:?')).length);
  /** A language is only a view of all dictionaries: they are turned off and moved as there. */
  let lang = $derived(isLang(chosen) && (chosen === 'lang:?' ? unsure > 0 : langs.some((l) => l.id === chosen || l.pairs.some((p) => p.id === chosen))) ? chosen : '');
  const langName = (id: string) => (id === 'lang:' ? t('langNone') : languageName(id.slice(5)));
  /** The one that the directions below belong to. After "En-Ru" was chosen under RU it stays RU. */
  let under = $state('');
  let whole = $derived(langs.find((l) => lang && (l.id === lang || (l.id === under && l.pairs.some((p) => p.id === lang)))) ?? langs.find((l) => l.pairs.some((p) => p.id === lang)));
  /** Conditions of a group are on the screen instead of the list. */
  let building = $state.raw<{ group?: Group }>();
  let filter = $state('');
  /** Only those with recordings. */
  let heard = $state(false);
  $effect(() => {
    // Whenever one was added, removed or indexed.
    void dicts.map((d) => d.state);
    learnSounds();
  });
  /** Those with recordings stay in the order that was chosen before, and are not remembered: next time all are there. */
  function show(how: string) {
    heard = how === 'sound';
    if (!heard) prefs.dictsBy = how as typeof by;
  }
  let someHeard = $derived(dicts.some((d) => hasSound(d.id)));
  const fits = (d: Dict) => (!heard || hasSound(d.id)) && named(d);
  /** "Ru–Ru", "ru → ru" and "ru-ru" are the same. */
  const plain = (s: string) => s.toLowerCase().replace(/\s*[-\u2010-\u2015\u2212\u2190-\u2194]\s*/g, '-');
  let wanted = $derived(plain(filter.trim()));
  /** Languages count too: many names do not tell them. So does the name that a renamed one had. */
  const named = (d: Dict) => !wanted || plain(`${d.name} ${d.format}\n${pairCodes(d.from, d.to)}\n${d.title ?? ''}`).includes(wanted);
  let members = $derived(group ? group.dicts.flatMap((id) => dicts.find((d) => d.id === id) ?? []) : lang ? dicts.filter((d) => inLang(d, lang)) : dicts);
  /** A browser keeps copies, and those do not have the dates of the files. */
  let by = $derived(backend.copies && prefs.dictsBy === 'date' ? '' : prefs.dictsBy);
  $effect(() => {
    if (by === 'date') void learnDates(dicts);
  });
  let names = $derived(new Intl.Collator(language.code, { numeric: true, sensitivity: 'base' }));
  const place = (d: Dict) => (KINDS.indexOf(mainKind(d)!) + KINDS.length + 1) % (KINDS.length + 1);
  /** Only for the eyes: the order of search stays. */
  function sorted(list: Dict[]) {
    if (!by) return list;
    const byName = (a: Dict, b: Dict) => names.compare(a.name, b.name) || names.compare(a.format, b.format);
    const places = by === 'kind' ? new Map(list.map((d) => [d.id, place(d)])) : undefined;
    return [...list].sort((a, b) => (places ? places.get(a.id)! - places.get(b.id)! : by === 'date' ? (changed(b) ?? 0) - (changed(a) ?? 0) : by === 'words' ? b.words - a.words : 0) || byName(a, b));
  }
  let shown = $derived(sorted(members.filter(fits)));
  /** The same list in parts with the names of kinds above them. */
  let parts = $derived.by(() => {
    if (by !== 'kind') return [{ kind: undefined as Kind | undefined, list: shown }];
    const all = new Map<Kind | undefined, Dict[]>();
    for (const d of shown) {
      const kind = mainKind(d), list = all.get(kind);
      if (list) list.push(d);
      else all.set(kind, [d]);
    }
    return [...all].map(([kind, list]) => ({ kind, list }));
  });
  let others = $derived(sorted(group ? dicts.filter((d) => !group.dicts.includes(d.id) && fits(d)) : []));

  /** Of all dictionaries or of the group on the screen. Being turned off means nothing in a group. Those not indexed yet have a line of their own. */
  let numbers = $derived.by(() => {
    const on = members.filter((d) => group || d.enabled);
    const failed = on.filter((d) => d.state === 'error').length;
    const off = members.length - on.length;
    return [
      t('dictsAll', number(members.length)),
      t('dictsReady', number(on.filter((d) => d.state === 'ready').length)),
      ...(off ? [t('dictsOff', number(off))] : []),
      ...(failed ? [t('dictsFailed', number(failed))] : []),
    ];
  });

  function save() {
    keepLang(dicts);
    return backend.call('arrange', { order: dicts.map((d) => d.id), off: dicts.filter((d) => !d.enabled).map((d) => d.id) });
  }
  function move(ids: string[], anchor: string, after: boolean) {
    const them = new Set(ids);
    // Those of other languages keep their places around.
    const list = (group ? members : dicts).filter((d) => !them.has(d.id));
    list.splice(list.findIndex((d) => d.id === anchor) + (after ? 1 : 0), 0, ...members.filter((d) => them.has(d.id)));
    if (!group) {
      dicts = list;
      return void save();
    }
    const order = list.map((d) => d.id);
    // Dictionaries that are missing now, say on a card that was taken out, stay in the group.
    group.dicts = [...order, ...group.dicts.filter((id) => !order.includes(id))];
  }

  /** Dictionaries selected to be moved together. They stay so in other groups and under a filter. */
  let selected = $state.raw<string[]>([]);
  let marked = $derived.by(() => {
    if (by || !selected.length) return [];
    const there = new Set(dicts.map((d) => d.id));
    return selected.filter((id) => there.has(id));
  });
  let picked = $derived(new Set(marked));
  let sortable = $state<ReturnType<typeof Sortable>>();
  let choosing = $derived(marked.length > 0);
  $effect(() => {
    if (!choosing) return;
    const close = () => void (selected = []);
    opened.push(close);
    return () => {
      const i = opened.indexOf(close);
      if (i >= 0) opened.splice(i, 1);
    };
  });
  const steps = [['top', 'moveTop'], ['up', 'moveUp'], ['down', 'moveDown'], ['bottom', 'moveBottom']] as const;
  let seen = $derived(shown.filter((d) => picked.has(d.id)).length);
  /** Those in the group on the screen, hidden by the filter or not. Only they can be moved here. */
  let here = $derived(members.filter((d) => picked.has(d.id)).length);
  /** "3 / 74": three of them are in this group. */
  let tally = $derived(here === marked.length ? number(here) : `${number(here)} / ${number(marked.length)}`);
  let everyone = $derived(shown.length > 0 && seen === shown.length);
  function markAll() {
    const them = new Set(shown.map((d) => d.id));
    selected = everyone ? marked.filter((id) => !them.has(id)) : [...marked, ...shown.flatMap((d) => (picked.has(d.id) ? [] : d.id))];
  }
  /** One place up or down is counted among the rows on the screen; the ends are those of the whole list. */
  const stuck = (where: string) => !here || here === members.length || ((where === 'up' || where === 'down') && (!seen || everyone));
  async function go(where: (typeof steps)[number][0]) {
    if (!seen || everyone) {
      // Nothing on the screen would change: the whole list shows where they went.
      filter = '';
      heard = false;
      await tick();
    }
    sortable?.go(where);
  }

  function toggle(d: Dict, on: boolean) {
    if (!group) {
      d.enabled = on;
      void save();
    } else setMember(group, d.id, on);
  }

  let naming = $state(false);
  const focus = (el: HTMLInputElement) => el.focus();
  function built(g: Group) {
    const i = prefs.groups.findIndex((x) => x.id === g.id);
    if (i < 0) prefs.groups.push(g);
    else prefs.groups[i] = g;
    choose(g.id);
    leave();
  }
  let title = $state<HTMLElement>();
  /** The list may be longer than the conditions were. */
  function leave() {
    building = undefined;
    void tick().then(() => title?.scrollIntoView({ block: 'end' }));
  }
  /** One that is chosen by hand. */
  function create() {
    const g: Group = { id: newId(), name: '', dicts: [] };
    prefs.groups.push(g);
    choose(g.id);
    naming = true;
  }
  function choose(id: string) {
    tidy();
    chosen = id;
    naming = false;
  }
  /** Groups left without a name. */
  function tidy() {
    if (!group || group.name.trim()) return;
    if (group.dicts.length) group.name = t('groupUnnamed');
    else prefs.groups = prefs.groups.filter((g) => g !== group);
  }
  $effect(() => () => tidy());
  function remove(g: Group) {
    if (g.dicts.length && !confirm(t('groupRemoveAsk', g.name))) return;
    prefs.groups = prefs.groups.filter((x) => x.id !== g.id);
    if (prefs.group === g.id) prefs.group = '';
    chosen = '';
  }
  async function pin() {
    const name = group ? group.name.trim() || t('groupUnnamed') : langLabel(lang);
    if (!(await backend.pin!(chosen, name, lettersOf(chosen, group)).catch(() => false))) onsay(t('groupPinNo'));
  }
  // Also when this screen is left right after a change. Backups bring groups too, and the next visit sees to them.
  let wait = 0;
  $effect(() => {
    const names = Object.fromEntries(prefs.groups.map((g) => [g.id, [g.name.trim() || t('groupUnnamed'), lettersOf(g.id, g)] as [string, string]])), gone = t('groupGone');
    clearTimeout(wait);
    wait = window.setTimeout(() => backend.keepPins?.(names, gone), 700);
  });
  function removeAll() {
    if (!confirm(t('groupsRemoveAsk', number(prefs.groups.length)))) return;
    prefs.groups = [];
    if (!isLang(prefs.group)) prefs.group = '';
    chosen = '';
  }
  /** The chosen one may be far to the side. */
  const seenIn = (el: HTMLElement) => {
    void chosen;
    void tick().then(() => {
      const on = el.querySelector<HTMLElement>('[aria-selected=true]');
      if (!on) return;
      const a = el.getBoundingClientRect(), b = on.getBoundingClientRect();
      if (b.left < a.left || b.right > a.right) el.scrollLeft += b.left - a.left - (a.width - b.width) / 2;
    });
  };
  function auto(by: 'folders' | 'languages') {
    const n = sortOut(dicts, by);
    onsay(n ? count('groupsMade', n) : t('groupsSame'));
  }

  let looking = $state(false);
  // From then on the row being indexed shows the work.
  let turning = $derived(looking && !working);
  async function look() {
    if (looking) return;
    looking = true;
    await onrefresh().finally(() => (looking = false));
  }

  /** Dictionaries on the screen that the search in articles can use. */
  let readable = $derived(members.filter((d) => d.state === 'ready' && (group || d.enabled)));
  let unread = $derived(readable.filter((d) => !d.texts));
  function readTexts() {
    const again = !unread.length;
    const them = again ? readable : unread;
    // Doing it anew takes no more space than before.
    if (confirm(again ? t('textsAgain') : `${count('textsMissing', them.length)}\n\n${t('textsWhy', roomOf(them))}`)) ask(them.map((d) => d.id), again);
  }

  const taken = (e: Event) => {
    const input = e.currentTarget as HTMLInputElement;
    onadd([...(input.files ?? [])]);
    input.value = '';
  };
  let atWork = $derived(new Set(working.split(',')));
  const status = (d: Dict) =>
    atWork.has(d.id) ? t('indexing') : d.state === 'new' ? t(working ? 'waiting' : 'notIndexed') : d.state === 'error' ? problem(d.error) : count('words', d.words);
  let fresh = $derived(dicts.filter((d) => d.state === 'new' && d.enabled).length);
</script>

{#snippet line(d: Dict, on: boolean, mark?: boolean)}
  <button class={['text', { off: !d.enabled }]} onclick={() => oninfo(d)}>
    <DictIcon id={d.id} name={d.name} {dark} ready={d.state === 'ready'} size={26} />
    <span><b dir="auto">{d.name}</b><small class={{ bad: d.state === 'error' }}>{#if by === 'date' && changed(d)}{date(new Date(changed(d)!), { day: 'numeric', month: 'short', year: 'numeric' })}&ensp;{/if}{formatName(d.format)}{#if d.from || d.to}&ensp;{pairName(d.from, d.to, '?')}{/if}&ensp;{status(d)}</small></span>
  </button>
  {#if hasSound(d.id)}<span class={['sound', { off: !d.enabled }]} role="img" aria-label={t('hasSound')} title={t('hasSound')}><Icon name="speak" /></span>{/if}
  {#if atWork.has(d.id)}<span class="bar"></span>{/if}
  {#if mark !== undefined}<span class={['mark', { on: mark }]}>{#if mark}<Icon name="check" />{/if}</span>
  {:else}<input type="checkbox" role="switch" aria-label={d.name} checked={on} onchange={(e) => toggle(d, e.currentTarget.checked)} />{/if}
{/snippet}

{#if building}
  <GroupBuild {dicts} group={building.group} ondone={built} onclose={leave} onhand={() => { leave(); create(); }} />
{:else}
<Pull busy={turning} onpull={look} />
{#if dicts.length === 0}
  <div class="welcome">
    <img src="./icon.svg" alt="" />
    <h2>{t('welcome')}</h2>
    <p>{backend.copies ? t('welcomeWeb') : t('welcomeApp')}</p>
    <p class="dim">{t('formats')}</p>
  </div>
{:else}
  <div class="title" bind:this={title}>
    <h1>{t('dicts')}</h1>
    <button class="icon" aria-label={t('refresh')} title={t('refresh')} disabled={looking || !!working || !!busy} onclick={look}><span class={{ spin: turning }}><Icon name="refresh" /></span></button>
  </div>
  {#if langs.length}
    <div class="groups line langs" role="tablist" aria-label={t('ruleLangs')} {@attach seenIn}>
      <button role="tab" aria-selected={!group && !lang} onclick={() => choose('')}>{t('groupEvery')}<small>{number(dicts.length)}</small></button>
      {#each langs as l (l.id)}
        <button class={{ none: l.id === 'lang:' }} role="tab" aria-selected={whole === l && !!lang} aria-label={langName(l.id)} title={langName(l.id)} onclick={() => { under = l.id; choose(l.id); }}>{langLabel(l.id)}<small>{number(l.size)}</small></button>
      {/each}
    </div>
    {#if lang && whole?.pairs.length}
      <div class="groups line" role="group" aria-label={langLabel(whole.id)} {@attach seenIn}>
        {#each whole.pairs as p (p.id)}<button aria-pressed={lang === p.id} onclick={() => { under = whole!.id; choose(lang === p.id ? whole!.id : p.id); }}>{langLabel(p.id)}<small>{number(p.size)}</small></button>{/each}
      </div>
    {/if}
    <h2 class="mine">{t('groupsMine')}</h2>
  {/if}
  <div class={['groups', { line: langs.length }]} role="tablist" aria-label={t('groups')} {@attach seenIn}>
    {#if langs.length}<button class="first" onclick={() => (building = {})}><Icon name="plus" />{t('ruleNew')}</button>
    {:else}<button role="tab" aria-selected={!group} onclick={() => choose('')}>{t('groupEvery')}<small>{dicts.length}</small></button>{/if}
    {#each prefs.groups as g (g.id)}
      <button role="tab" aria-selected={group === g} onclick={() => choose(g.id)}>{g.name || t('groupNew')}<small>{sizeOf(g, dicts)}</small></button>
    {/each}
    {#if langs.length}<!-- Its place is before them all: the end of a long line is far. -->
    {:else if prefs.groups.length}<button class="plus" aria-label={t('groupNew')} onclick={() => (building = {})}><Icon name="plus" /></button>
    {:else}<button class="first" onclick={() => (building = {})}><Icon name="plus" />{t('groupNew')}</button>{/if}
  </div>
  {#if members.length}<p class="numbers">{#each numbers as n (n)}<span>{n}</span>{/each}
    {#if unsure && !group && (!lang || lang === 'lang:?')}<button aria-pressed={!!lang} onclick={() => choose(lang ? '' : 'lang:?')}>{t('dictsUnsure', number(unsure))}{#if lang}<Icon name="close" />{/if}</button>{/if}</p>{/if}
  {#if lang === 'lang:?'}<p class="numbers">{t('dictsUnsureHint')}</p>{/if}
  {#if group}
    <div class="about">
      {#if naming}
        <input bind:value={group.name} {@attach focus} type="text" maxlength="40" autocomplete="off" aria-label={t('groupName')} placeholder={t('groupNameSample')}
          onblur={() => (naming = !group?.name.trim())} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
      {:else}
        <button class="do" onclick={() => (naming = true)}><Icon name="pencil" />{t('rename')}</button>
        {#if group.auto?.by !== 'folders'}<button class="do" onclick={() => (building = { group })}><Icon name="gear" />{t('ruleTitle')}</button>{/if}
      {/if}
      {#if favorites.folders.length > 1}
        <select aria-label={t('groupFolder')} title={t('groupFolder')} value={group.folder ?? ''} onchange={(e) => (group!.folder = e.currentTarget.value || undefined)}>
          <option value="">★ {t('folderAny')}</option>
          {#each favorites.folders as f (f.id)}<option value={f.id}>★ {f.name}</option>{/each}
        </select>
      {/if}
      {#if backend.pin && !naming}<button class="do" onclick={pin}><Icon name="phone" />{t('groupPin')}</button>{/if}
      <button class="do bad" onclick={() => remove(group!)}><Icon name="trash" />{t('remove')}</button>
    </div>
  {/if}
  {#if lang && lang !== 'lang:' && lang !== 'lang:?'}
    <div class="about"><button class={['do', { used: prefs.group === lang }]} aria-pressed={prefs.group === lang} onclick={() => onuse(prefs.group === lang ? '' : lang)}><Icon name={prefs.group === lang ? 'check' : 'search'} />{t('langUse', langLabel(lang))}</button>
      {#if backend.pin}<button class="do" onclick={pin}><Icon name="phone" />{t('groupPin')}</button>{/if}</div>
  {/if}
  {#if fresh}
    <div class="fresh">
      <span>{count('unindexed', fresh)}</span>
      {#if working}<span class="bar"></span>{:else}<button class="primary" onclick={onindex}>{t('index')}</button>{/if}
    </div>
  {/if}
  {#if !group && !lang && dicts.some((d) => d.enabled && d.state === 'ready')}<Prepared {dicts} {onsay} />{/if}
  {#if dicts.length > 1}
    <div class="find">
      {#if dicts.length > 9}<input class="filter" bind:value={filter} type="text" placeholder={t('dictsFilter')} aria-label={t('dictsFilter')} autocomplete="off" autocapitalize="off" spellcheck="false" />{/if}
      <select aria-label={t('sort')} title={t('sort')} value={heard ? 'sound' : by} onchange={(e) => show(e.currentTarget.value)}>
        <option value="">{t('sortOwn')}</option>
        <option value="name">{t('sortName')}</option>
        {#if !backend.copies}<option value="date">{t('sortDate')}</option>{/if}
        <option value="words">{t('sortWords')}</option>
        <option value="kind">{t('sortKind')}</option>
        {#if someHeard || heard}<option value="sound">{t('onlySound')}</option>{/if}
      </select>
    </div>
  {/if}
  {#if shown.length && by}
    {#each parts as p (p.kind ?? '')}
      {#if by === 'kind'}<h2 class="rest">{p.kind ? t(`kind_${p.kind}` as Key) : t('kindNone')}<small>{number(p.list.length)}</small></h2>{/if}
      <ul class="grouped"><Rows items={p.list} id={(d) => d.id}>{#snippet row(d)}<li>{@render line(d, group ? true : d.enabled)}</li>{/snippet}</Rows></ul>
    {/each}
  {:else if shown.length}
    <Sortable bind:this={sortable} items={shown} bind:marked={() => marked, (ids) => (selected = ids)} onmove={move}>
      {#snippet row(d, mark)}{@render line(d, group ? true : d.enabled, mark)}{/snippet}
    </Sortable>
  {/if}
  {#if group && others.length}
    <h2 class="rest">{t(members.length ? 'groupOthers' : 'groupChoose')}</h2>
    <ul class="grouped"><Rows items={others} id={(d) => d.id}>{#snippet row(d)}<li>{@render line(d, false)}</li>{/snippet}</Rows></ul>
  {/if}
  {#if !shown.length && !others.length}<p class="busy">{t('nothing')}</p>{/if}
{/if}

{#if busy}<p class="busy">{busy}</p>{/if}

<div class="actions">
  {#if backend.copies}
    <button class="primary" disabled={!!busy} onclick={() => fileInput?.click()}>{t('addFiles')}</button>
    <button class="plain" disabled={!!busy} onclick={() => folderInput?.click()}>{t('addFolder')}</button>
    <input bind:this={fileInput} type="file" multiple hidden onchange={taken} />
    <input bind:this={folderInput} type="file" webkitdirectory hidden onchange={taken} />
  {:else}
    <button class={dicts.length ? 'plain' : 'primary'} disabled={!!busy} onclick={() => onadd()}>{t(folders.length ? 'addMore' : 'addFolder')}</button>
  {/if}
</div>
{#if readable.length && (group || !unread.length)}
  <p class="auto"><button disabled={readable.some((d) => isAsked(d.id)) || !!working} onclick={readTexts}>{t(unread.length ? 'textsBuildOne' : 'textsAgain')}</button></p>
{/if}
{#if dicts.length > 1}
  <p class="auto">{t('groupsAuto')}{#if !langs.length}<button onclick={() => auto('languages')}>{t('groupsLanguages')}</button>{/if}<button onclick={() => auto('folders')}>{t('groupsFolders')}</button></p>
  {#if prefs.groups.length > 5}<p class="auto"><button onclick={removeAll}>{t('groupsRemove')}</button></p>{/if}
{/if}

{#if folders.length || morphology.length}
  <div class="extra">
    {#each folders as f (f.id)}
      <p><Icon name="folder" /><span>{f.name}</span>
        <button class="icon" aria-label={t('forget', f.name)} onclick={() => forget(f)}><Icon name="close" /></button></p>
    {/each}
    {#if morphology.length}<p class="morph">{t('morphology', morphology.map((m) => m.path.split('/').pop()!.replace(/\.aff$/i, '') + (m.words ? '' : ` (${t('morphologyBad')})`)).join(', '))}</p>{/if}
  </div>
{/if}

{#if choosing}
  <div class="chosen" role="toolbar">
    <button aria-label={t('close')} onclick={() => (selected = [])}><Icon name="close" /></button>
    <span role="status" aria-label={t('marked', tally)} title={t('marked', tally)}>{tally}</span>
    <button aria-label={t('markAll')} title={t('markAll')} aria-pressed={everyone} disabled={!shown.length} onclick={markAll}><Icon name="checkAll" /></button>
    {#each steps as [where, name] (where)}
      <button aria-label={t(name)} title={t(name)} disabled={stuck(where)} onclick={() => go(where)}><Icon name={where} /></button>
    {/each}
  </div>
{/if}
{/if}

<style>
  .title {
    display: flex;
    align-items: center;
    margin: 4px 12px 6px 24px;
  }
  h1 {
    flex: 1;
    min-width: 0;
    font-size: 26px;
    margin: 0;
  }
  .title .icon {
    color: var(--dim);
  }
  .title :global(svg) {
    width: 22px;
    height: 22px;
  }
  .groups {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0 12px 12px;
  }
  .groups button {
    height: 36px;
    max-width: 100%;
    padding: 0 13px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-on-surface-variant);
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: background-color 0.18s ease, color 0.18s ease, border-color 0.18s ease;
  }
  /* One line that goes to the side, so that dozens of them take no more room than two. */
  .groups.line {
    flex-wrap: nowrap;
    margin: 0 0 8px;
    padding: 0 12px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .groups.line::-webkit-scrollbar {
    display: none;
  }
  .groups.line button {
    flex: none;
    max-width: 260px;
  }
  .groups.line .first {
    padding: 0 13px 0 9px;
  }
  .groups .none {
    border-style: dashed;
  }
  .mine {
    margin: 2px 24px 6px;
    color: var(--dim);
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0;
  }
  .groups small {
    margin-left: 6px;
    color: inherit;
    opacity: 0.72;
  }
  .groups [aria-selected='true'],
  .groups [aria-pressed='true'] {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .groups .plus {
    width: 44px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
  }
  .groups .first {
    display: flex;
    align-items: center;
  }
  .groups .first :global(svg) {
    margin-right: 4px;
  }
  .groups .first :global(svg),
  .groups .plus :global(svg) {
    width: 20px;
    height: 20px;
  }
  .rest small {
    margin-inline-start: 8px;
    color: var(--dim);
    font-weight: 400;
  }
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    margin: 0 24px 12px;
    color: var(--dim);
    font-size: 13px;
    line-height: 18px;
  }
  .numbers button {
    display: inline-flex;
    align-items: center;
    /* Easy to hit, and the line stays as low as it was. */
    margin: -13px -8px;
    padding: 13px 8px;
    color: var(--accent);
    font: inherit;
    font-weight: 600;
  }
  .numbers :global(svg) {
    width: 16px;
    height: 16px;
    margin-left: 2px;
  }
  .about {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    margin: 0 10px 8px;
  }
  .do.used {
    color: var(--accent);
    font-weight: 600;
  }
  .about input {
    flex: 1;
    min-width: 180px;
    height: 40px;
    margin-right: 6px;
  }
  .about select {
    max-width: 180px;
    height: 36px;
    font-size: 14px;
  }
  .do {
    display: flex;
    align-items: center;
    height: 40px;
    padding: 0 12px 0 8px;
    font-size: 14px;
    color: var(--dim);
  }
  .do :global(svg) {
    width: 18px;
    height: 18px;
    margin-right: 6px;
  }
  .about input,
  .filter {
    padding: 0 18px;
    border: 0;
    border-radius: 22px;
    background: var(--m3-surface-high);
    color: var(--fg);
    font: inherit;
  }
  .find {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    margin: 0 12px 10px;
  }
  .filter {
    flex: 1;
    min-width: 0;
    height: 44px;
  }
  .find select {
    flex: none;
    max-width: 50%;
    height: 44px;
  }
  .sound {
    flex: none;
    display: flex;
    margin: 0 8px 0 2px;
    color: var(--dim);
  }
  .sound :global(svg) {
    width: 18px;
    height: 18px;
  }
  .rest {
    margin: 18px 24px 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--m3-primary);
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
    list-style: none;
    margin: 0 12px;
    padding: 0;
  }
  li {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 54px;
    padding-left: 14px;
    border-radius: var(--group-inner);
    background: var(--m3-surface-high);
    transition: background-color 0.18s ease;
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
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    min-height: 46px;
    text-align: left;
  }
  .text > span {
    flex: 1;
    min-width: 0;
    padding: 4px 6px 4px 10px;
  }
  .off {
    opacity: 0.5;
  }
  b,
  .text small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-size: 15px;
    line-height: 19px;
    font-weight: 550;
  }
  .text small {
    color: var(--dim);
    font-size: 12px;
    line-height: 16px;
  }
  .text .bad,
  .bad {
    color: var(--bad);
  }
  input[role='switch'] {
    margin: 0 12px 0 4px;
  }
  .mark {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    margin: 0 26px 0 18px;
    border: 2px solid var(--m3-outline);
    border-radius: 12px;
  }
  .mark.on {
    border-color: var(--m3-primary);
    background: var(--m3-primary);
    color: var(--m3-on-primary);
  }
  .mark :global(svg) {
    width: 16px;
    height: 16px;
  }
  .chosen {
    /* Above the bar at the bottom: the padding of the page is counted already. */
    position: sticky;
    bottom: 0;
    z-index: 4;
    display: flex;
    align-items: center;
    height: 56px;
    margin: 8px 12px 0;
    padding: 0 4px;
    border-radius: 28px;
    background: var(--m3-primary);
    color: var(--m3-on-primary);
  }
  .chosen span {
    flex: 1 0 auto;
    max-width: 40%;
    padding: 0 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 15px;
    font-weight: 600;
  }
  .chosen button {
    flex: 0 1 46px;
    min-width: 0;
    height: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: inherit;
  }
  .chosen button:disabled {
    opacity: 0.4;
  }
  .fresh {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 60px;
    margin: 0 12px 10px;
    padding: 0 8px 0 18px;
    border-radius: var(--group-outer);
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-size: 15px;
  }
  .fresh span:first-child {
    flex: 1;
    min-width: 0;
    padding: 8px 10px 8px 0;
  }
  .fresh button {
    min-height: 44px;
  }
  .fresh .bar {
    left: 18px;
    right: 18px;
  }
  .bar {
    position: absolute;
    left: 48px;
    right: 12px;
    bottom: 0;
    height: 2px;
    background: linear-gradient(90deg, transparent, var(--accent), transparent) 0 / 40% 100% no-repeat;
    animation: run 1.1s linear infinite;
  }
  @keyframes run {
    from {
      background-position-x: -60%;
    }
    to {
      background-position-x: 160%;
    }
  }
  .welcome {
    text-align: center;
    padding: 12vh 32px 8px;
    max-width: 420px;
    margin: auto;
  }
  .welcome img {
    width: 84px;
  }
  h2 {
    margin: 20px 0 8px;
    font-size: 22px;
  }
  .welcome p {
    margin: 8px 0;
    line-height: 1.5;
  }
  .dim {
    color: var(--dim);
    font-size: 14px;
  }
  .busy {
    text-align: center;
    color: var(--dim);
    margin: 16px 24px 0;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    padding: 14px 16px 6px;
  }
  .actions button {
    margin: 5px;
  }
  .auto {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    margin: 0;
    padding: 0 16px 14px;
    color: var(--dim);
    font-size: 14px;
  }
  .auto button {
    height: 40px;
    padding: 0 0 0 10px;
    color: var(--accent);
    font-weight: 600;
  }
  .extra {
    margin: 6px 12px 24px;
    padding: 4px 4px 4px 16px;
    border-radius: var(--group-outer);
    background: var(--m3-surface-high);
  }
  .extra p {
    display: flex;
    align-items: center;
    margin: 0;
    min-height: 44px;
    color: var(--dim);
    font-size: 14px;
  }
  .extra span {
    flex: 1;
    min-width: 0;
    margin-left: 12px;
    overflow-wrap: anywhere;
    color: var(--fg);
  }
</style>
