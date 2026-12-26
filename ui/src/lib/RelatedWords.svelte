<script lang="ts">
  // Words that belong together with the one being read, as one dictionary has them: what
  // its articles say, words of one root, phrases. See `related` in the core.
  import { tick, untrack } from 'svelte';
  import { backend, type Related } from './backend';
  import { number, t } from './i18n';
  import Icon from './Icon.svelte';
  import { groupNames, grown, leave, prepare, works } from './related.svelte.ts';
  import { prefs } from './settings.svelte.ts';

  let { dict, word, onopen, onapart, onfail }: {
    dict: string;
    /** The one being read, as this dictionary writes it. */
    word: string;
    onopen: (word: string) => void;
    /** In a tab of its own. */
    onapart: (word: string, e: Event) => void;
    onfail: (e: unknown) => void;
  } = $props();

  /** So many words of a part are seen at first, and one or two more rather than a button for them. */
  const FEW = 12;
  /** So many parts of a group. */
  const PARTS = 6;

  let box = $state<HTMLElement>()!;
  /** The word that the list belongs to. It stays while words of the list are read one by one. */
  let centre = $state('');
  let got = $state.raw<Related>();
  /** Parts and groups shown whole. */
  let whole = $state<string[]>([]);
  /** What is seen of them: long ones are cut. */
  let groups = $derived((got?.groups ?? []).filter((g) => !prefs.relatedOff.includes(g.kind)).map(({ kind, parts }) => {
    const some = !whole.includes(kind) && parts.length > PARTS + 1 ? parts.slice(0, PARTS) : parts;
    return {
      kind,
      more: parts.length - some.length,
      parts: some.map(({ by, words }) => {
        const id = `${kind}\n${by}`;
        const few = !whole.includes(id) && words.length > FEW + 2 ? words.slice(0, FEW) : words;
        return { id, by, words: few, more: words.length - few.length };
      }),
    };
  }));
  /** Counts lists: each comes up softly. */
  let turn = $state(0);
  let work = $derived(works.get(dict));
  /** How the list has the word being read. Some dictionaries write "haus" in the list of all
      words and "Haus" in the article, and here words are as their articles have them. */
  let read = $derived.by(() => {
    const all = (got?.groups ?? []).flatMap((g) => g.parts.flatMap((p) => p.words));
    return all.includes(word) ? word : (all.find((w) => w.toLowerCase() === word.toLowerCase()) ?? word);
  });
  let stands = '';
  const target = (w: string) => `${dict}\n${w.toLowerCase()}`;
  let asked = 0;

  async function show(to: string, anew: boolean) {
    const mine = ++asked;
    const r = await backend.call('related', { id: dict, word: to }).catch(onfail);
    if (mine !== asked || !r) return;
    // More was found for the same word: what the reader looks at stays where it is.
    const kept = anew ? undefined : anchor();
    got = r;
    centre = to;
    if (anew) {
      turn++;
      whole = [];
    }
    await tick();
    if (mine !== asked) return;
    if (kept) kept();
    else box.scrollTop = 0;
    if (!r.roots || !r.ties) prepare(dict);
  }
  /** Remembers the first word that is seen, and brings it back to the same height. */
  function anchor() {
    if (!box || box.scrollTop < 8) return;
    const top = box.scrollTop;
    const el = [...box.querySelectorAll<HTMLElement>('[data-word]')].find((x) => x.offsetTop >= top);
    if (!el) return;
    const by = el.offsetTop - top, name = el.dataset.word;
    return () => {
      const now = [...box.querySelectorAll<HTMLElement>('[data-word]')].find((x) => x.dataset.word === name);
      if (now) box.scrollTop = now.offsetTop - by;
    };
  }

  $effect(() => {
    const to = target(word);
    untrack(() => {
      // Opened from here: the list goes on.
      if (to === stands) return;
      stands = to;
      if (word) void show(word, true);
    });
  });
  $effect(() => {
    if (grown.get(dict)) untrack(() => centre && void show(centre, false));
  });
  $effect(() => {
    const id = dict;
    return () => leave(id);
  });
  // What is still on its way has nowhere to go once the list is closed.
  $effect(() => () => void asked++);

  function open(w: string) {
    // A second tap goes on from this word.
    if (w === read) return void (w !== centre && show(w, true));
    stands = target(w);
    onopen(w);
  }
  const minutes = (s: number) => t('relMinutes', number(Math.max(1, Math.round(s / 60))));
</script>

<div class={['box', { waits: work?.waits }]} bind:this={box}>
  {#key turn}
    <div class={['all', { still: prefs.reader }]}>
      {#if got && centre}
        {#each groups as g (g.kind)}
          <section>
            <h2>{t(groupNames[g.kind])}</h2>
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
{:else if work}<i class="line"><i style:transform={`scaleX(${work.stage === 'list' ? 0.1 * work.done : 0.1 + 0.9 * work.done})`}></i></i>{/if}

<style>
  .box {
    position: absolute;
    top: 98px;
    right: 0;
    bottom: 0;
    left: 0;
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
  .still {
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
    margin: 0 -9px 0 -5px;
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
    font-size: 16px;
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
    background: var(--m3-secondary-container);
    box-shadow: 4px 0 var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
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
  p {
    margin: 8px 4px;
    color: var(--dim);
    font-size: 14px;
    line-height: 1.4;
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
    top: 95px;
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
