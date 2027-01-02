<script lang="ts">
  // Words that belong together with a word, as all dictionaries that have it see them: one list,
  // where the groups are folded and a word stands once. See `related_all` in the core, and
  // RelatedWords.svelte for the list of one dictionary.
  import { tick, untrack, type Snippet } from 'svelte';
  import { backend, type Abroad, type All, type Beside, type Book, type Nested, type Related, type Two, type Why } from './backend';
  import { csv, type Cell } from './csv';
  import { number, percent, reads, t } from './i18n';
  import Icon from './Icon.svelte';
  import { languageName, languageNames } from './lang';
  import { language } from './language.svelte.ts';
  import { grown, met } from './prepare.svelte.ts';
  import { ABROAD, abroadBy, compared, groupNames, made, MAYBE, ownWord, PARTED, reasons, TOLD, variants, verdict } from './related.svelte.ts';
  import { prefs, webOn } from './settings.svelte.ts';
  import Variants from './Variants.svelte';

  let { of, among, names, chosen, read, goes, nameOf, sizing = false, onname, onopen, ongrades, onapart, onsay, onfail }: {
    /** The dictionaries, and how each writes the word that the list belongs to. */
    of: Book[];
    /** All that the reader searches in. */
    among: string[];
    /** What the word may be, and which of them the list is for. */
    names: string[];
    chosen: string;
    /** The word being read. */
    read: string;
    /** It leads on to a list of its own. */
    goes: boolean;
    /** How a dictionary with this id is called. */
    nameOf: (id: string) => string;
    /** A finger moves the edge of the panel. The list gets its new width after that. */
    sizing?: boolean;
    onname: (name: string) => void;
    onopen: (word: string) => void;
    /** How roots change in these languages. */
    ongrades: (langs: string[]) => void;
    /** In a tab of its own. */
    onapart: (word: string, e: Event) => void;
    onsay: (text: string) => void;
    onfail: (e: unknown) => void;
  } = $props();

  /** So many words of a group are seen at first, and then so many more with each tap. */
  const SOME = 40;
  /** Dictionaries get ready one after another, and the list is not asked for with each of them, in ms. */
  const PAUSE = 1500;

  met();

  let box = $state<HTMLElement>()!;
  let got = $state.raw<All>();
  /** They come and go with the list. */
  let others = $state.raw<string[]>([]);
  /** What was found since, for the list that stands there. It waits for a tap: nothing moves by itself. */
  let fresh = $state.raw<All>();
  /** How many words of a group are seen, where it is more than at first. */
  let more = $state<Record<string, number>>({});
  /** Counts lists: each comes up softly. */
  let turn = $state(0);
  let busy = $state(false);
  let asked = 0;
  /** What speaks for the words that the reader wants to know it of, and how many of them are asked about at once: the first
      ones are there soon, and the rest while they are read. */
  let whys = $state.raw<Record<string, Why>>({});
  const TOGETHER = 10;

  const isOpen = (kind: string) => prefs.panelOpened.includes(kind);
  type Part = Related['groups'][number]['parts'][number] & { nest?: Nested[] };
  /** The main lists of the family as nests, by their languages. The word that they belong to is one of them there. */
  let nests = $state.raw<Record<string, Nested[]>>({});
  /** The word that the list is for: "Gift" and "gift" where it belongs to two languages. */
  const isOwn = (w: string) => w === got?.word || !!got?.langs.some((l) => l.word === w);
  /** Steps to the right that a narrow panel has room for. */
  const DEEP = 7;
  const langOf = (p: Part) => p.lang ?? got?.langs[0]?.lang ?? '';
  const grows = (kind: string, p: Part) => prefs.relatedTree && kind === 'family' && !p.by;
  function nested(kind: string, p: Part): Part {
    const nest = grows(kind, p) ? nests[langOf(p)] : undefined;
    return nest?.length ? { ...p, words: nest.map((n) => n.word), nest } : p;
  }
  $effect(() => {
    const list = got;
    if (!list?.word || !webOn() || !isOpen('family')) return;
    for (const p of list.groups.find((g) => g.kind === 'family')?.parts.filter((p) => grows('family', p)) ?? []) {
      const lang = langOf(p), own = list.langs.find((l) => l.lang === lang)?.word ?? list.word;
      if (untrack(() => nests[lang])) continue;
      void backend.call('related_nest', { lang, words: [...new Set([own, ...p.words])] }).then((r) => {
        if (list === got) nests = { ...nests, [lang]: r };
      }).catch(onfail);
    }
  });
  /** A line of ours goes our way, also below a word that goes the other one. */
  let way = $derived<'ltr' | 'rtl'>(language.rtl ? 'rtl' : 'ltr');
  const size = (parts: Part[]) => parts.reduce((n, p) => n + p.words.length, 0);
  const total = (all?: All) => (all ? all.groups.reduce((n, g) => n + size(g.parts), 0) : 0);
  let groups = $derived((got?.groups ?? []).filter((g) => !prefs.relatedOff.includes(g.kind)).map(({ kind, parts: all }) => {
    const known = all.filter((p) => p.by !== MAYBE || !prefs.relatedOff.includes('maybe'));
    const parts = known.map((p) => nested(kind, p));
    const count = size(parts), open = isOpen(kind);
    let room = open ? (more[kind] ?? SOME) : 0;
    // One or two more rather than a button for them.
    if (open && count - room <= 2) room = count;
    const seen: Part[] = [];
    const langs = [...new Set(parts.map((p) => p.lang))];
    langs.forEach((lang, i) => {
      // Each language gets a share of it, and what one does not need is for the next ones.
      let some = Math.ceil(room / (langs.length - i));
      for (const p of parts) {
        if (p.lang !== lang || some <= 0) continue;
        const words = p.words.slice(0, some);
        seen.push({ ...p, words, nest: p.nest?.slice(0, some) });
        some -= words.length;
        room -= words.length;
      }
    });
    return { kind, count: size(known), open, parts: seen, rest: open ? count - size(seen) : 0 };
  }).filter((g) => g.count));
  const kindOf = (kind: string, by: string) => (kind === 'maybe' && by && by !== MAYBE ? by : kind);
  /** A word may be in two groups, and for each there are other reasons. */
  const NONE: Why = { likely: null, own: null, said: [], named: [], like: [], by: null, from: null };
  const whyOf = (kind: string, word: string): Why | undefined => (isOwn(word) ? NONE : whys[`${kind === 'near'} ${word}`]);
  /** Nobody can be entirely sure of either. */
  const likely = (p: number) => percent(Math.min(Math.max(p, 0.01), 0.99));
  let untold = $derived.by(() => {
    if (!prefs.relatedWhy) return;
    for (const g of groups.filter((g) => TOLD.includes(g.kind))) for (const p of g.parts) {
      const kind = kindOf(g.kind, p.by), words = p.words.filter((w) => !whyOf(kind, w)).slice(0, TOGETHER);
      if (words.length) return { words, meaning: kind === 'near' };
    }
  });
  $effect(() => {
    const [ask, list] = [untold, got];
    if (!ask) return;
    void backend.call('related_why', { of, dicts: among, ...ask }).then((r) => {
      if (list === got) whys = { ...whys, ...Object.fromEntries(ask.words.map((w) => [`${ask.meaning} ${w}`, r[w] ?? NONE])) };
    }).catch(onfail);
  });
  /** The reader says himself what is akin: a tap does not open a word then, it parts it from this one, and another one joins the two. What he
      has said so far, by the language and the word. The list keeps to it from the next time on: nothing moves while he is at it. */
  let marking = $state(false);
  let marks = $state.raw<Record<string, boolean | undefined>>({});
  let marked = false;
  let telling = Promise.resolve();
  let parted = $derived((got?.langs ?? []).flatMap(({ lang, apart = [] }) => apart.map((word) => ({ lang, word }))));
  const markOf = (lang: string | null | undefined, word: string) => (lang ? marks[`${lang} ${word}`] : undefined);
  function mark() {
    marking = !marking;
    if (!marking && marked) void telling.then(show);
  }
  function judge(lang: string, other: string) {
    const [list, was] = [got!, markOf(lang, other)], akin = was === undefined ? false : was ? undefined : true;
    const set = (to?: boolean) => void (list === got && (marks = { ...marks, [`${lang} ${other}`]: to }));
    const word = list.langs.find((l) => l.lang === lang)?.word ?? list.word!;
    marked = true;
    set(akin);
    // One after another: whoever taps quickly means the last one.
    telling = telling.then(() => backend.call('related_judge', { lang, word, other, akin: akin ?? null })).then(() => {}, (e) => {
      set(was);
      onfail(e);
    });
  }
  /** For a spreadsheet: the words of the family, how likely each of them belongs there, what it is made of and what speaks for it. */
  let saving = $state(false);
  const MANY = 40;
  async function save() {
    const list = got!, rows: Cell[][] = [];
    const plain = (text: string) => text.replace(/[\u2068\u2069]/g, '');
    saving = true;
    try {
      // Those that are only possible stand in a group of their own where the others are many.
      const all = list.groups.flatMap((g) => g.parts.filter((p) => g.kind === 'family' || kindOf(g.kind, p.by) === 'family').map((p) => ({ ...p, sure: g.kind === 'family' && p.by !== MAYBE })));
      for (const p of all.filter((p) => p.sure || !prefs.relatedOff.includes('maybe'))) {
        const lang = langOf(p), own = list.langs.find((l) => l.lang === lang)?.word ?? list.word!, words = p.words.filter((w) => !isOwn(w));
        const nest = webOn() && p.sure ? await backend.call('related_nest', { lang, words: [...new Set([own, ...words])] }) : [];
        for (let i = 0; i < words.length; i += MANY) {
          const some = words.slice(i, i + MANY), said = await backend.call('related_why', { of, dicts: among, words: some, meaning: false });
          if (list !== got) return;
          for (const w of some) {
            const why = said[w] ?? NONE, mark = markOf(lang, w), at = nest.findIndex((n) => n.word === w), one = nest[at];
            const above = one && nest.slice(0, at).reverse().find((n) => n.deep < one.deep)?.word;
            rows.push([lang, own, w, why.likely === null ? undefined : +why.likely.toFixed(3), +p.sure, mark === undefined ? mark : +mark, above, one?.by ? plain(made(one.by)) : undefined, plain(reasons(why, own, w, 'family', nameOf).join('; '))]);
          }
        }
      }
      if (await backend.save(`${list.word}.csv`, csv(['language', 'word', 'related', 'likely', 'sure', 'marked', 'made_of', 'change', 'reasons'], rows))) onsay(t('saved'));
    } catch (e) {
      onfail(e);
    } finally {
      saving = false;
    }
  }
  /** Words that the reader compares with this one, the last one first, and the field for them. */
  let pairs = $state.raw<{ word: string; two: Two | null; beside?: Beside[] }[]>([]);
  let comparing = $state(false);
  let typed = $state('');
  const focus = (el: HTMLInputElement) => el.focus();
  async function compare(e: SubmitEvent) {
    e.preventDefault();
    const [list, query] = [got, typed.trim()], field = (e.currentTarget as HTMLFormElement).querySelector('input')!;
    if (!query || !list) return;
    try {
      const all = variants((await backend.call('lookup', { word: query })).dicts);
      // "Leaves" are "leaf" for whoever reads of "leave".
      const other = all.find((v) => v.name.toLowerCase() !== (list.word ?? chosen).toLowerCase()) ?? all[0], word = other?.name ?? query;
      const two = other ? await backend.call('related_two', { of, with: other.books, dicts: among, typed: query }) : null;
      if (list !== got) return;
      pairs = [{ word, two }, ...pairs.filter((p) => p.word !== word)];
      if (two?.lang && two.own !== null) marks = { ...marks, [`${two.lang} ${word}`]: two.own };
      typed = '';
      // The keyboard would cover it.
      field.blur();
      if (!other || !two?.lang || two.same) return;
      const beside = await backend.call('related_beside', { of, with: other.books, lang: two.lang });
      if (list === got) pairs = pairs.map((p) => (p.two === two ? { ...p, beside } : p));
    } catch (e) {
      onfail(e);
    }
  }
  /** Words of other languages. They come after the list and stand at its end, so that nothing moves. */
  let abroad = $state.raw<Abroad[]>([]);
  let far = $derived(abroad.reduce((n, a) => n + a.words.length, 0));
  $effect(() => {
    const list = got;
    if (!list?.word || !webOn() || prefs.relatedOff.includes(ABROAD)) return;
    void backend.call('related_abroad', untrack(() => ({ of, dicts: among }))).then((r) => {
      if (list === got) abroad = r;
    }).catch(onfail);
  });
  /** Whether a word is in the main list of the family. */
  const listed = (word: string) => !!got?.groups.some((g) => g.kind === 'family' && g.parts.some((p) => p.by !== MAYBE && p.words.includes(word)));
  /** Nothing but some room tells that another meaning begins. */
  const isNext = (parts: Part[], i: number) => i > 0 && !parts[i].by && parts[i].lang === parts[i - 1].lang;
  /** Languages that nobody could name begin like this. */
  const OWN = 'x-';
  const nameIn = (lang: string) => languageName(lang.startsWith(OWN) ? '' : lang);
  /** What stands above the words of a part. */
  const title = (kind: string, by: string) => (by === MAYBE ? t('relMaybe') : kind === 'maybe' && groupNames[by] ? t(groupNames[by]) : by);

  const ask = () => backend.call('related_all', { of, dicts: among, web: webOn(), reads: reads() }).catch(onfail);
  async function show() {
    const mine = ++asked;
    fresh = undefined;
    busy = true;
    const r = of.length ? await ask() : { word: null, groups: [], langs: [], left: 0 };
    if (mine !== asked) return;
    busy = false;
    if (r) put(r);
  }
  function put(r: All) {
    [got, fresh, more, others, whys, pairs, comparing, abroad, nests] = [r, undefined, {}, names, {}, [], false, [], {}];
    const said = r.langs.flatMap(({ lang, akin = [], apart = [] }) => [...akin.map((w) => [`${lang} ${w}`, true] as const), ...apart.map((w) => [`${lang} ${w}`, false] as const)]);
    [marking, marks, marked] = [false, Object.fromEntries(said), false];
    turn++;
    void tick().then(() => box && (box.scrollTop = 0));
  }
  $effect(() => {
    void [of, webOn()];
    untrack(() => void show());
  });
  // A dictionary has been read meanwhile, and knows more than before.
  let times = $derived(of.reduce((n, d) => n + (grown.get(d.id) ?? 0), 0));
  let before = untrack(() => times);
  $effect(() => {
    const [now, list] = [times, got];
    if (!list || now === before) return;
    const later = setTimeout(async () => {
      before = now;
      const mine = asked;
      const r = await ask();
      if (mine === asked && r && total(r) > total(list)) fresh = r;
    }, PAUSE);
    return () => clearTimeout(later);
  });
  // What is still on its way has nowhere to go once the list is closed.
  $effect(() => () => void asked++);

  /** Those that are open stay so for the next words. */
  const flip = (kind: string) => (prefs.panelOpened = isOpen(kind) ? prefs.panelOpened.filter((k) => k !== kind) : [...prefs.panelOpened, kind]);
  const same = (w: string) => w.toLowerCase() === read.toLowerCase();

  /** The word at the top and how high it is: another width puts words into other lines. */
  let top: { el: HTMLElement; y: number } | undefined;
  const high = (el: HTMLElement) => el.getBoundingClientRect().top - box.getBoundingClientRect().top;
  $effect(() => {
    const on = sizing;
    untrack(() => {
      if (on) {
        const el = box.scrollTop > 8 ? [...box.querySelectorAll<HTMLElement>('h2, [data-word]')].find((el) => high(el) >= 0) : undefined;
        top = el && { el, y: high(el) };
        return;
      }
      if (top?.el.isConnected) box.scrollTop += high(top.el) - top.y;
      top = undefined;
    });
  });
</script>

{#snippet head(kind: string, count: number, open: boolean)}
  <h2><button aria-expanded={open} onclick={() => flip(kind)}><span>{t(kind === PARTED ? 'relParted' : groupNames[kind])}</span> <small>{number(count)}<i class={{ open }}><Icon name="down" /></i></small></button></h2>
{/snippet}
{#snippet why()}
  <button class="why" aria-pressed={prefs.relatedWhy} onclick={() => (prefs.relatedWhy = !prefs.relatedWhy)}>{t('relWhy')}</button>
{/snippet}
{#snippet tree()}
  {#if webOn()}<button class="why" aria-pressed={prefs.relatedTree} onclick={() => (prefs.relatedTree = !prefs.relatedTree)}>{t('relTree')}</button>{/if}
{/snippet}
{#snippet asks()}
  {#if webOn()}<button class="why" aria-expanded={comparing} onclick={() => (comparing = !comparing)}>{t('relTwo')}</button>{/if}
{/snippet}
{#snippet grades()}
  {#if webOn() && got?.langs.length}<button class="why" onclick={() => ongrades(got!.langs.map((l) => l.lang))}>{t('grades')}</button>{/if}
{/snippet}
{#snippet judges()}
  {#if webOn() && got?.langs.length}<button class="why" aria-pressed={marking} onclick={mark}>{t('relMark')}</button>{/if}
{/snippet}
{#snippet field()}
  {#if comparing}
    <form onsubmit={compare}><input bind:value={typed} {@attach focus} type="text" dir="auto" enterkeyhint="search" placeholder={t('relTwoWith')} aria-label={t('relTwoWith')} autocomplete="off" autocapitalize="off" spellcheck="false" /></form>
    <div class="words told" aria-live="polite">
      {#each pairs as { word, two, beside = [] } (word)}
        {const { is, likely: p } = $derived(verdict(two, listed(word), markOf(two?.lang, word)))}
        {#snippet reason()}
          <small class="is">{t(is)}{#if two?.lang && two.langs[0] !== two.langs[1]}{` (${languageName(two.lang)})`}{/if}{#if p !== undefined}{' '}<em>{likely(p)}</em>{/if}</small>{#each two && !two.same ? compared(two, beside, got?.word ?? chosen, word, nameOf) : [] as line (line)}<small dir={way}>{line}</small>{/each}
        {/snippet}
        {@render button(word, reason, two?.same ? null : two?.lang)}
      {/each}
    </div>
  {/if}
{/snippet}
<!-- `lang`: the language that it is of, if the reader may say whether it is akin. -->
{#snippet button(w: string, more?: Snippet, lang?: string | null)}
  {const said = $derived(markOf(lang, w))}
  <button data-word={w} class={{ on: same(w), akin: said, apart: said === false }} aria-current={same(w) || undefined} dir="auto" onclick={() => (marking && lang && !isOwn(w) ? judge(lang, w) : onopen(w))} oncontextmenu={(e) => onapart(w, e)}><span>{w}</span>{#if said !== undefined && !more}<i class="said">{t(ownWord(said))}</i>{/if}{@render more?.()}{#if goes && same(w)}<Icon name="forward" />{/if}</button>
{/snippet}
<div class={['box', { waits: fresh }]} bind:this={box}>
  {#if others.length > 1}<Variants names={others} {chosen} onchoose={onname} />{/if}
  {#key turn}
    <div class={['all', { still: prefs.reader }]}>
      {#each groups as g (g.kind)}
        <section data-kind={g.kind}>
          {@render head(g.kind, g.count, g.open)}
          {#if g.open && TOLD.includes(g.kind)}
            <div class="asks">{@render why()}{#if g.kind === 'family'}{@render tree()}{@render asks()}{@render judges()}{@render grades()}{/if}</div>
            {#if g.kind === 'family'}{#if marking}<p class="how">{t('relMarkAbout')}</p>{/if}{@render field()}{/if}
          {/if}
          {#each g.parts as p, i (i)}
            {const kind = $derived(kindOf(g.kind, p.by))}
            {const lang = $derived(['family', 'maybe'].includes(kind) && webOn() ? langOf(p) : null)}
            <!-- From the first word on, so that nothing moves but what stands below. -->
            {const told = $derived(prefs.relatedWhy && TOLD.includes(g.kind) ? (p.words.findIndex((w) => !whyOf(kind, w)) + 1 || p.words.length + 1) - 1 : 0)}
            {#if p.lang && p.lang !== g.parts[i - 1]?.lang}<h3 class="lang">{nameIn(p.lang)}</h3>{/if}
            {#if p.by}<h3 dir="auto">{title(g.kind, p.by)}</h3>{/if}
            {#snippet reason(w: string, by?: Nested['by'])}
              {const why = $derived(whyOf(kind, w) ?? NONE)}
              {const said = $derived(markOf(lang, w))}
              {#if said !== undefined}<small class="is">{t(ownWord(said))}</small>{:else if why.likely !== null && kind !== 'near'}{' '}<em>{likely(why.likely)}</em>{/if}{#if by}<small dir={way}>{made(by)}</small>{/if}{#if !isOwn(w)}{#each reasons(why, got?.word ?? chosen, w, kind, nameOf) as line (line)}<small dir={way}>{line}</small>{/each}{/if}
            {/snippet}
            {#if p.nest}
              <div class="words told">
                {#each p.nest as { word, deep, by }, i (word)}
                  {#snippet more()}{@render reason(word, by)}{/snippet}
                  <div class={['step', { own: isOwn(word) }]} style:--deep={Math.min(deep, DEEP)}>{@render button(word, i < told ? more : undefined, lang)}</div>
                {/each}
              </div>
            {:else if told}
              <div class={['words', 'told', { next: isNext(g.parts, i) }]}>
                {#each p.words.slice(0, told) as w (w)}
                  {#snippet more()}{@render reason(w)}{/snippet}
                  {@render button(w, more, lang)}
                {/each}
              </div>
            {/if}
            {#if !p.nest && told < p.words.length}
              <div class={['words', { next: isNext(g.parts, i) && !told }]}>
                {#each p.words.slice(told) as w (w)}{@render button(w, undefined, lang)}{/each}
              </div>
            {/if}
          {/each}
          {#if g.rest}<button class="more" onclick={() => (more[g.kind] = (more[g.kind] ?? SOME) + 3 * SOME)}>{t('relMore', number(g.rest))}</button>{/if}
          {#if g.open && g.kind === 'family'}<div class="asks"><button class="why" disabled={saving} onclick={save}>{t('statsSave')}</button></div>{/if}
        </section>
      {:else}
        {#if got}<p>{!got.word ? t('notIn') : got.groups.length ? t('relHidden') : t('relNothingAll')}</p>{/if}
      {/each}
      {#if got?.word && !groups.some((g) => g.kind === 'family')}<div class="asks">{@render asks()}{@render judges()}</div>{#if marking}<p class="how">{t('relMarkAbout')}</p>{/if}{@render field()}{/if}
      {#if parted.length}
        <section data-kind={PARTED}>
          {@render head(PARTED, parted.length, isOpen(PARTED))}
          {#if isOpen(PARTED)}<div class="words">{#each parted as { lang, word } (`${lang} ${word}`)}{@render button(word, undefined, lang)}{/each}</div>{/if}
        </section>
      {/if}
      {#if far}
        <section data-kind={ABROAD}>
          {@render head(ABROAD, far, isOpen(ABROAD))}
          {#if isOpen(ABROAD)}
            <div class="asks">{@render why()}</div>
            {#each abroad.filter((a) => a.words.length) as { lang, words } (lang)}
              {#if abroad.length > 1}<h3 class="lang">{nameIn(lang)}</h3>{/if}
              <div class="words told">
                {#each words as w (w.word)}
                  {#snippet reason()}
                    {#if prefs.relatedWhy}{' '}<em>{likely(w.likely)}</em>{/if}<small>{languageNames(w.langs)}</small>{#if prefs.relatedWhy}{#each abroadBy(w, nameOf) as line (line)}<small dir={way}>{line}</small>{/each}{/if}
                  {/snippet}
                  {#if w.open}{@render button(w.word, reason)}{:else}<div class="lone" dir="auto">{w.word}{@render reason()}</div>{/if}
                {/each}
              </div>
            {/each}
          {/if}
        </section>
      {/if}
      {#if got?.left}<p class="left">{t('relLeft', number(got.left))}</p>{/if}
    </div>
  {/key}
</div>
{#if fresh}<button class="fresh" onclick={() => put(fresh!)}>{t('relFresh')}</button>{/if}
{#if busy || saving}<i class={['line', { still: prefs.reader }]}></i>{/if}

<style>
  .box {
    --indent: 6px;
    position: absolute;
    top: calc(var(--head) + 2px);
    bottom: 0;
    left: 0;
    width: var(--laid, 100%);
    padding: 2px 10px calc(var(--below) + 24px) 6px;
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    overflow-anchor: none;
    scrollbar-width: none;
  }
  .box::-webkit-scrollbar {
    display: none;
  }
  .waits {
    padding-bottom: calc(var(--below) + 84px);
  }
  .all {
    animation: come 0.16s ease-out;
  }
  .still {
    animation: none;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  h2 {
    margin: 0;
    font-size: inherit;
  }
  h2 button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 44px;
    padding: 6px 4px 6px 12px;
    border-radius: 14px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.25;
    text-align: left;
  }
  h2 button:active {
    background: var(--soft);
  }
  h2 span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  h2 small {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: 4px;
    color: var(--dim);
    font-size: 12px;
    font-weight: 400;
  }
  h2 i {
    display: flex;
    color: var(--dim);
    transition: transform 0.18s;
  }
  h2 i :global(svg) {
    width: 16px;
    height: 16px;
  }
  h2 .open {
    transform: rotate(180deg);
  }
  /* A narrow panel has no room beside the name, and the number follows its last word. */
  :global(.narrow) h2 button {
    display: block;
    padding: 9px 0 9px 12px;
  }
  :global(.narrow) h2 small {
    display: inline-flex;
    margin-left: 0;
    vertical-align: bottom;
  }
  h3 {
    margin: 8px 6px 4px 12px;
    color: var(--dim);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  .lang {
    margin-top: 10px;
    color: inherit;
    font-weight: 500;
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    /* The word being read is a little wider than it was, and has to end before the edge. */
    margin: 0 0 4px 3px;
  }
  /* Another meaning that has no name. */
  .next {
    padding-top: 8px;
  }
  .words button,
  .words .lone,
  .more {
    position: relative;
    display: flex;
    align-items: center;
    max-width: 100%;
    min-height: 34px;
    padding: 4px 9px;
    border-radius: 12px;
    font-size: var(--letters);
    line-height: 1.25;
    text-align: left;
    overflow-wrap: anywhere;
    word-break: break-word;
  }
  .words button:active,
  .more:active,
  .why:active {
    background: var(--soft);
  }
  /* One under another, each with what speaks for it. */
  .told {
    flex-direction: column;
  }
  .told button,
  .told .lone {
    display: block;
    padding: 6px 9px;
  }
  /* Below the word that it is made of, with a line for each of those above it. */
  .step {
    --step: 12px;
    max-width: 100%;
    padding-left: calc(var(--deep) * var(--step));
    background: repeating-linear-gradient(to right, var(--line) 0 1px, transparent 1px var(--step)) left 13px top 0 / calc(var(--deep) * var(--step)) 100% no-repeat;
  }
  .own button {
    font-weight: 600;
  }
  .own small,
  .own em {
    font-weight: 400;
  }
  .told em {
    margin-left: 6px;
    color: var(--dim);
    font-size: 12px;
    font-style: normal;
  }
  .told small {
    display: block;
    margin-top: 1px;
    color: var(--dim);
    font-size: 12px;
    line-height: 1.35;
  }
  .told .on em,
  .told .on small {
    color: inherit;
  }
  .told .is {
    color: inherit;
    font-weight: 500;
  }
  .told .is em {
    margin: 0;
    font-weight: 400;
  }
  /* What the reader has said himself. The words keep their width. */
  .apart > span {
    color: var(--dim);
    text-decoration: line-through;
  }
  .akin > span {
    text-decoration: underline;
    text-decoration-color: var(--accent);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
  .said {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .how {
    margin: 2px 6px 8px 12px;
    font-size: 13px;
  }
  input {
    width: calc(100% - 8px);
    height: 40px;
    margin: 4px 4px 6px;
    padding: 0 14px;
    border: 0;
    border-radius: 20px;
    background: var(--soft);
    color: var(--fg);
    font: inherit;
    font-size: 15px;
  }
  .asks {
    display: flex;
    flex-wrap: wrap;
    margin: 0 0 2px 3px;
  }
  .why {
    min-height: 32px;
    padding: 4px 9px;
    border-radius: 10px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.25;
    text-align: left;
  }
  .why[aria-pressed='true'],
  .why[aria-expanded='true'] {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
  }
  /* Neither bolder nor wider than before: the other words must not move under the finger. */
  .words .on {
    isolation: isolate;
    background: none;
    color: var(--m3-on-secondary-container);
  }
  /* One surface under the word and its arrow, also while a finger is on it. */
  .words .on::before {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 0 -4px 0 0;
    border-radius: inherit;
    background: var(--m3-secondary-container);
  }
  .words .on:active::before {
    background: var(--soft);
  }
  .words .on :global(svg) {
    position: absolute;
    top: 50%;
    right: -5px;
    width: 15px;
    height: 15px;
    margin-top: -7px;
  }
  .more {
    margin: 0 0 6px 3px;
    color: var(--accent);
    font-size: 14px;
    font-weight: 500;
  }
  p {
    margin: 10px 6px 8px 12px;
    color: var(--dim);
    font-size: 14px;
    line-height: 1.4;
  }
  .left {
    font-size: 13px;
  }
  /* Over the list, so that nothing moves when it comes. */
  .fresh {
    position: absolute;
    right: 8px;
    bottom: calc(var(--below) + 10px);
    left: 10px;
    min-height: 44px;
    padding: 9px 12px;
    border-radius: 18px;
    background: var(--m3-secondary-container);
    box-shadow: var(--bar-shadow);
    color: var(--m3-on-secondary-container);
    font-size: 14px;
    font-weight: 600;
    line-height: 1.25;
    text-align: center;
    animation: come 0.2s ease-out;
  }
  /* Seen only when the answer takes its time. */
  .line {
    position: absolute;
    top: calc(var(--head) - 1px);
    right: 14px;
    left: 14px;
    height: 2px;
    border-radius: 1px;
    background: var(--accent);
    opacity: 0.6;
    animation: come 0.3s 0.4s ease-out backwards;
  }
</style>
