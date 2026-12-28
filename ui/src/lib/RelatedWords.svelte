<script lang="ts">
  // Words that belong together with the one being read, as one dictionary has them: what
  // its articles say, words of one root, phrases. See `related` in the core.
  import { tick, untrack, type Snippet } from 'svelte';
  import { backend, type Related } from './backend';
  import { number, t } from './i18n';
  import Icon from './Icon.svelte';
  import { failed, grown, leave, met, metApart, part, prepare, works } from './prepare.svelte.ts';
  import { cut, cutParts, FEW, groupNames, grow, PARTS, rootsFirst, type Shown } from './related.svelte.ts';
  import { prefs } from './settings.svelte.ts';
  import Variants from './Variants.svelte';

  let { dict, word, names, meant = false, along = $bindable(false), sizing = false, once = false, half = false, bases = [], corner, onname, onopen, onapart, onfail }: {
    dict: string;
    /** The one being read, as this dictionary writes it. */
    word: string;
    /** What else that may be in this dictionary, and the word itself: "machen" and "Macht" for "macht".
        Missing while it is looked up. */
    names?: string[];
    /** The reader has said which of them it is. */
    meant?: boolean;
    /** Another word of the list is read, not the one that it belongs to. */
    along?: boolean;
    /** A finger moves the edge of the panel. The list gets its new width after that. */
    sizing?: boolean;
    /** In the popup: words of one root come first, and the list goes away with the word that is chosen. */
    once?: boolean;
    /** With that: it is not out, at most a part of it under a finger. */
    half?: boolean;
    /** With that: what the word may be a form of, as the files with forms say. */
    bases?: string[];
    /** Something for the corner beside the first name. */
    corner?: Snippet;
    /** Another of `names` is meant. */
    onname?: (name: string) => void;
    onopen: (word: string) => void;
    /** In a tab of its own. */
    onapart: (word: string, e: Event) => void;
    onfail: (e: unknown) => void;
  } = $props();

  /** Words of one root are found in a moment, and the list waits for them to come once: so long
      with what is surely close to the word, and so long with the rest, in ms. */
  const HOLD = 600, HOLD_REST = 3000;
  /** The rest. It stands at the end of the list. */
  const REST = ['phrase', 'card', 'see', 'link'];

  // svelte-ignore state_referenced_locally
  if (!once) met();
  /** The dictionary is not ready, and is to be prepared as soon as the list is out. */
  let due = $state(false);
  /** A finger may bring the list in by a little and take it back: that is no wish for related words yet. */
  $effect(() => {
    if (!once || half) return;
    metApart();
    if (due) untrack(() => ((due = false), prepare(dict)));
  });

  let box = $state<HTMLElement>()!;
  /** The word that the list belongs to. It stays while words of the list are read one by one. */
  let centre = $state('');
  /** What it was chosen among. They stay with the list. */
  let others = $state.raw<string[]>([]);
  /** How their articles write them, where the list of the dictionary has small letters only. */
  let written = $state.raw<Record<string, string>>({});
  let got = $state.raw<Related>();
  let list = $state.raw<Shown[]>([]);
  const wished = (g: Shown) => !prefs.relatedOff.includes(g.kind);
  /** Parts and groups shown whole. */
  let whole = $state<string[]>([]);
  /** What is seen of them: long ones are cut. */
  let groups = $derived(list.filter(wished).map(({ kind, parts, fresh, late }) => {
    const some = cutParts(whole, kind, parts) ? parts.slice(0, PARTS) : parts;
    return {
      kind,
      fresh,
      late,
      more: parts.length - some.length,
      parts: some.map(({ by, words }) => {
        const few = cut(whole, kind, by, words) ? words.slice(0, FEW) : words;
        return { id: `${kind}\n${by}`, by, words: few, more: words.length - few.length };
      }),
    };
  }));
  /** Counts lists: each comes up softly. */
  let turn = $state(0);
  let work = $derived(works.get(dict));
  /** How the list has the word being read. Some dictionaries write "haus" in the list of all
      words and "Haus" in the article, and here words are as their articles have them. */
  let read = $derived.by(() => {
    const all = list.flatMap((g) => g.parts.flatMap((p) => p.words));
    return all.includes(word) ? word : (all.find((w) => w.toLowerCase() === word.toLowerCase()) ?? word);
  });
  $effect(() => void (along = list.length > 0 && read !== centre));
  let stands = '';
  /** The one of this list that was opened last. */
  let tapped = '';
  /** "Essen" and "essen" are two words, each with a list of its own. */
  const target = (w: string) => `${dict}\n${w}`;
  let asked = 0;
  /** The word that was asked for last, and whether its list is still to come to the screen. */
  let wanted = '';
  let among: string[] = [];
  let coming = false;

  async function show(to: string, anew: boolean, all = names?.includes(to) ? names : []) {
    const mine = ++asked;
    [wanted, coming, among] = [to, anew, all];
    let r = await backend.call('related', { id: dict, word: to }).catch(onfail);
    if (r && once) r = await mainOf(r, to);
    if (mine !== asked || !r) return;
    const small = (w: string) => w === w.toLowerCase();
    if (all.length > 1 && r.word && small(to) && !small(r.word)) {
      written = { ...written, [target(to)]: r.word };
      // "Macht" after all, and whoever reads "macht" wants the verb.
      const verb = !meant && to === word && all.find((w) => w !== to && small(w));
      if (anew && verb) {
        stands = target(verb);
        onname?.(verb);
        return void show(verb, true, [verb, ...all.filter((w) => w !== verb)]);
      }
    }
    if (!r.roots || !r.ties) {
      if (half) due = true;
      else prepare(dict);
    }
    if (anew && !r.roots && !failed.has(dict)) {
      await wait(HOLD);
      // The list with those words has come, or another word was tapped.
      if (mine !== asked) return;
      const sure = r.groups.filter((g) => !REST.includes(g.kind));
      // Where words of one root are what one looks for, others do not take their place.
      if (sure.length && !once) put(to, { ...r, groups: sure }, true);
      await wait(HOLD_REST - HOLD);
      if (mine !== asked) return;
    }
    put(to, r, coming);
  }
  /** "Ruft" with an article of its own: whoever reads "ruft … an" wants the words of "rufen". Files with forms
      take "Montage" for a form of "Montag" as well, so the dictionary has to put the two together too: one names
      the other, a word belongs to both, or both take the same beginning ("umgeht", "umgehen"). Where it has nothing for the form, or only for a noun with the same
      letters ("Macht" for "macht"), its main word is all there is. */
  async function mainOf(r: Related, word: string) {
    const small = word === word.toLowerCase() && !!r.word && r.word !== r.word.toLowerCase();
    const there = new Set(small ? [] : r.groups.flatMap((g) => g.parts.flatMap((p) => p.words)));
    for (const base of bases.filter((b) => b !== (r.word ?? word)).slice(0, 2)) {
      const main = await backend.call('related', { id: dict, word: base }).catch(() => undefined);
      const own = main?.groups.find((g) => g.kind === 'family');
      if (!main || !own) continue;
      const words = new Set(own.parts.flatMap((p) => p.words));
      const alike = (w: string) => w.length > word.length && w.endsWith(word) && words.has(w.slice(0, -word.length) + base);
      const agree = there.has(base) || [...there].some((w) => words.has(w) || alike(w));
      if (there.size && !agree) continue;
      const [first, ...rest] = own.parts;
      const parts = [{ ...first, words: [base, ...first.words.filter((w) => w !== base)] }, ...rest];
      return { ...main, word: main.word ?? base, groups: main.groups.map((g) => (g === own ? { ...g, parts } : g)) };
    }
    return r;
  }
  const wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms));
  /** Brings a list to the screen, or what was found since for the one that stands there. */
  function put(to: string, r: Related, anew: boolean) {
    coming = false;
    got = r;
    if (!anew) {
      // Below the edge of the screen all may be as it should be.
      const edge = box.scrollTop + box.clientHeight;
      const seen = [...box.querySelectorAll<HTMLElement>('section')].filter((s) => s.offsetTop < edge).map((s) => s.dataset.kind);
      return void (list = grow(list.filter((g) => seen.includes(g.kind)), r.groups, whole));
    }
    list = once ? rootsFirst(r.groups, r.word ?? to) : r.groups;
    [centre, others, tapped] = [to, among, ''];
    whole = once ? ['family\n'] : [];
    turn++;
    void tick().then(() => box && (box.scrollTop = 0));
  }
  /** Shows a group with what was found for it meanwhile. */
  function fill(kind: string) {
    const all = list.find((g) => g.kind === kind)?.all ?? [];
    whole = [...whole, kind, ...all.map((p) => `${kind}\n${p.by}`)];
    list = list.map((g) => (g.kind === kind ? { kind, parts: all } : g));
  }

  $effect(() => {
    const to = target(word), known = once || names;
    untrack(() => {
      // Opened from here: the list goes on. Or it is not known yet which word of the dictionary is read.
      if (to === stands || !known) return;
      stands = to;
      // The list of all words has "haus" for the "Haus" that was tapped.
      if (tapped && !names?.includes(tapped) && word.toLowerCase() === tapped.toLowerCase()) return;
      if (word) void show(word, true);
    });
  });
  /** What was found before the last list was asked for. */
  let found = { dict: '', times: 0 };
  $effect(() => {
    const now = { dict, times: grown.get(dict) ?? 0 };
    untrack(() => {
      if (now.dict === found.dict && now.times > found.times && wanted) void show(wanted, coming, among);
      found = now;
    });
  });
  $effect(() => {
    const id = dict;
    return () => leave(id);
  });
  // What is still on its way has nowhere to go once the list is closed.
  $effect(() => () => void asked++);

  function open(w: string) {
    if (once) return onopen(w);
    // A second tap goes on from this word.
    if (w === read) return void (w !== centre && show(word, true));
    [stands, tapped] = [target(w), w];
    onopen(w);
  }
  /** One tap, as nothing is opened: the articles of all of them are on the page. */
  function choose(name: string) {
    // The word being read may be another one by now, and that stays as it is.
    if (names?.includes(name)) {
      stands = target(name);
      onname?.(name);
    }
    void show(name, true, others);
  }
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
  /** By most of a screen. */
  export const flip = (by: number) => box.scrollBy({ top: by * Math.max(48, box.clientHeight * 0.6), behavior: prefs.reader ? 'auto' : 'smooth' });
  /** To the end of the list, or to its start. */
  export const edge = (by: number) => box.scrollTo({ top: by < 0 ? 0 : box.scrollHeight, behavior: prefs.reader ? 'auto' : 'smooth' });
  const minutes = (s: number) => t('relMinutes', number(Math.max(1, Math.round(s / 60))));
</script>

<div class={['box', { waits: work?.waits, cornered: corner }]} bind:this={box}>
  {@render corner?.()}
  {#if others.length > 1}<Variants names={others} chosen={centre} label={(name) => written[target(name)] ?? name} onchoose={choose} />{/if}
  {#key turn}
    <div class={['all', { still: prefs.reader }]}>
      {#if got && centre}
        {#each groups as g (g.kind)}
          <section class={{ late: g.late }} data-kind={g.kind}>
            <h2>{t(groupNames[g.kind])}{#if g.fresh}<button class="fresh" aria-label={t('relMore', number(g.fresh))} onclick={() => fill(g.kind)}><i>+{number(g.fresh)}</i></button>{/if}</h2>
            {#each g.parts as p (p.id)}
              {#if p.by}<h3 dir="auto">{p.by}</h3>{/if}
              <div class="words">
                {#each p.words as w (w)}<button data-word={w} class={{ on: w === read }} aria-current={w === read || undefined} dir="auto" onclick={() => open(w)}
                    oncontextmenu={(e) => onapart(w, e)}>{w}{#if w === read && w !== centre}<Icon name="forward" />{/if}</button>{/each}{#if p.more}<button
                    class="more" onclick={() => (whole = [...whole, p.id])}>{t('relMore', number(p.more))}</button>{/if}
              </div>
            {/each}
            {#if g.more}<button class="more" onclick={() => (whole = [...whole, g.kind])}>{t('relMoreParts', number(g.more))}</button>{/if}
          </section>
        {:else}
          {#if !got.word}<p>{t('relAbsent')}</p>{:else if got.groups.length}<p>{t('relHidden')}</p>{:else if got.ties}<p>{t('relNothing')}</p>{/if}
        {/each}
      {/if}
    </div>
  {/key}
  {#if work && !work.waits && got}<p class="reading">{t('relReading')}</p>{/if}
</div>
{#if work?.waits}
  <button class="wait" onclick={() => prepare(dict, true)}>{t('relRead')}<small>{minutes(work.left!)}</small></button>
{:else if work}<i class="line"><i style:transform={`scaleX(${part(work)})`}></i></i>{/if}

<style>
  .box {
    position: absolute;
    top: calc(var(--head) + 2px);
    bottom: 0;
    left: 0;
    width: var(--laid, 100%);
    padding: 8px 10px calc(var(--below) + 24px) 14px;
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    overflow-anchor: none;
    scrollbar-width: none;
  }
  .box::-webkit-scrollbar {
    display: none;
  }
  .all {
    animation: come 0.16s ease-out;
  }
  .late {
    animation: come 0.3s ease-out;
  }
  .still,
  .still .late {
    animation: none;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  section {
    margin: 0 0 18px;
  }
  h2 {
    position: relative;
    margin: 0 0 6px 4px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.3;
  }
  h3 {
    margin: 10px 4px 5px;
    color: var(--dim);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  h2 + h3 {
    margin-top: 0;
  }
  /* They stand like the words of a printed thesaurus: more of them are seen at once. */
  .words {
    display: flex;
    flex-wrap: wrap;
    /* The word being read is a little wider than it was, and has to end before the edge. */
    margin: 0 0 0 -5px;
  }
  .words button,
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
  .more:active {
    background: var(--soft);
  }
  /* Neither bolder nor wider than before: the other words must not move under the finger.
     The arrow takes a little of the gap to the next word. */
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
  .words .more,
  .more {
    color: var(--accent);
    font-size: 14px;
    font-weight: 500;
  }
  /* The line is as high as without it. */
  .fresh {
    position: absolute;
    top: 50%;
    right: -10px;
    height: 34px;
    margin-top: -17px;
    padding: 0 0 0 6px;
    animation: come 0.3s ease-out;
  }
  .fresh i {
    display: block;
    padding: 0 5px;
    border-radius: 10px;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-size: 12px;
    font-style: normal;
    font-weight: 600;
    line-height: 20px;
  }
  p {
    margin: 8px 4px;
    color: var(--dim);
    font-size: 14px;
    line-height: 1.4;
  }
  .cornered .all p {
    margin-top: 34px;
  }
  .reading {
    font-size: 13px;
  }
  /* Over the list, so that nothing moves when it comes; the end of the list can still be
     brought above it. */
  .wait {
    position: absolute;
    right: 8px;
    bottom: calc(var(--below) + 10px);
    left: 10px;
    padding: 9px 12px;
    border-radius: 18px;
    background: var(--m3-secondary-container);
    box-shadow: var(--bar-shadow);
    color: var(--m3-on-secondary-container);
    font-size: 15px;
    font-weight: 600;
    line-height: 1.25;
    text-align: center;
    animation: come 0.2s ease-out;
  }
  .waits {
    padding-bottom: calc(var(--below) + 96px);
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    font-weight: 400;
  }
  /* Work goes on: a thin line under the switch, in nobody's way. */
  .line {
    position: absolute;
    top: calc(var(--head) - 1px);
    right: 14px;
    left: 14px;
    height: 2px;
    border-radius: 1px;
    background: var(--soft);
    overflow: hidden;
    animation: come 0.3s 0.4s ease-out backwards;
  }
  .line i {
    display: block;
    height: 100%;
    background: var(--accent);
    transform-origin: left;
    transition: transform 0.3s linear;
  }
</style>
