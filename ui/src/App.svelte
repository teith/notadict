<script lang="ts">
  import { flushSync, setContext, tick, untrack } from 'svelte';
  import { backend, native, type Dict, type Found, type Start, type Suggestions, type TextHit } from './lib/backend';
  import { over, turn as inTurn } from './lib/away';
  import { readable, textOf, type Article } from './lib/article';
  import type { FrameMessage } from './lib/Card.svelte';
  import { bar, buttons, places, type ButtonId, type Place } from './lib/bars.svelte';
  import DictIcon, { learn } from './lib/DictIcon.svelte';
  import DictStrip from './lib/DictStrip.svelte';
  import { drop, favorites, keep, kept } from './lib/favorites.svelte.ts';
  import { fit } from './lib/fit';
  import Grip from './lib/Grip.svelte';
  import { group, inLang, isLang, joinGroups, muted, unmute, useLang, within } from './lib/groups.svelte';
  import { count, problem, t } from './lib/i18n';
  import { language } from './lib/language.svelte';
  import { WordList } from './lib/headwords.svelte.ts';
  import Icon from './lib/Icon.svelte';
  import { learnNames } from './lib/lang';
  import { idle, later } from './lib/later';
  import { loadPictures } from './lib/pictures';
  import { noted, noteOf } from './lib/notes.svelte';
  import { asked, parts, type PartId } from './lib/options/parts.svelte.ts';
  import Page from './lib/Page.svelte';
  import { SEATS, WordPage } from './lib/page.svelte.ts';
  import { lookedThrough } from './lib/recordings.svelte.ts';
  import { onscroll, whole as wholeList } from './lib/lists.svelte';
  import Rows from './lib/Rows.svelte';
  import { dueCount } from './lib/learn.svelte';
  import SideArrows from './lib/SideArrows.svelte';
  import { opened } from './lib/opened';
  import { cache, load, look, paint, painted, panelOn, prefs, setSystemDynamic, setSystemFont, setView, sizeNear, sizeOf, store, tiedMay, tiedOn } from './lib/settings.svelte.ts';
  import { film } from './lib/film.svelte.ts';
  import { play, whySilent } from './lib/sound';
  import { countDict, countWord, dayOf, stats } from './lib/stats.svelte';
  import { reopen, step, turn, type Tab } from './lib/tabs';
  import TabStrip from './lib/TabStrip.svelte';
  import { edges, keyboard, setEdges } from './lib/edges.svelte.ts';
  import { tall } from './lib/tall';
  import { sideways, type Rules, type Swipe } from './lib/swipe';

  type Section = 'home' | 'favorites' | 'progress' | 'dicts' | 'settings';
  type Screen =
    | { at: Section | 'tabs' | 'word' | 'review' | 'bars' }
    | { at: 'search'; query?: string }
    | { at: 'headwords'; id: string; list: WordList }
    | { at: 'setting'; part: PartId }
    | { at: 'texts'; query: string }
    | { at: 'reading'; text: string };
  type Overlay = '' | 'menu' | 'toc' | 'find' | 'groups' | 'dict' | 'folders' | 'note' | 'help' | 'article' | 'copy' | 'share' | 'whose' | 'close';

  /**
   * All that the first frame does without. The browser reads it after that, or when somebody is
   * quicker; until then nothing is where these belong.
   */
  let more = $state.raw<Partial<typeof import('./lib/more')>>({});
  let { ArticleMenu, ArticlePick, ask, attend, BarsEdit, CloseTabs, DictInfo, Dicts, Ends, Favorites, Film, getSeen, goOn, GroupPick, Headwords, Help, lookDaily, NoteEdit,
    Progress, Reading, RelatedWords, Review, Settings, Sheet, TabCards, TabPeek, Texts, wish, WordPanel } = $derived(more);
  const read = () => import('./lib/more').then((all) => void (more = all), () => {});

  /** What has come with the page; for one that waits for its word, see Spare.kt, once more with that. */
  let first = $state.raw(backend.first);
  let waits = $derived(!!first?.start.waits);

  let screen = $state.raw<Screen>({ at: 'home' });
  /**
   * Screens that "back" leads to, the nearest one last. A word takes one place
   * here however many of them were read: they have an arrow of their own.
   */
  let under = $state.raw<{ screen: Screen; scroll: number }[]>([]);
  let overlay = $state<Overlay>('');
  let query = $state('');
  /** Missing until they are known. */
  let suggestions = $state.raw<Suggestions & { query: string }>();
  let dicts = $state<Dict[]>([]);
  $effect.pre(() => learn(dicts));
  let loaded = $state(false);
  /** Ids of the dictionaries being indexed, with commas between them. */
  let working = $state('');
  let busy = $state('');
  interface Action { label: string; run: () => void }
  let notice = $state<{ text: string; action?: Action }>();
  /** Selected in an article, and how to let go of it there. */
  let selection = $state('');
  let unselect = () => {};
  let recent = $state.raw<string[]>(load('recent', []));
  /** How many words were found, up to as many as make the hint on the empty screen needless. */
  const ENOUGH = 3;
  let tried = $state(load('tried', 0));
  // Those who used the app before this was counted. Statistics are read only until there are enough.
  // svelte-ignore state_referenced_locally
  if (tried < ENOUGH && Math.max(recent.length, Object.keys(stats.now.words).length) >= ENOUGH) store('tried', (tried = ENOUGH));
  /** The group open on the screen of dictionaries. */
  let managed = $state('');
  /** The word whose note is being written. */
  let noting = $state('');
  /** A small window over another app. */
  let popup = $state(false);
  let side = $state<Start['side']>();
  /** The list of words beside the article is open. Other screens cover it, and it is there again after them. */
  let unfolded = $state(false);
  let panel = $derived(unfolded && panelOn());
  let leafing = $derived(panel && screen.at === 'word' && !popup);

  const system = matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(system.matches);
  // Old browsers have no addEventListener here.
  system.onchange = () => (systemDark = system.matches);
  if (!system.matches && load('night', false)) systemDark = true;
  backend.onNight((night) => {
    systemDark = night;
    store('night', night);
  });
  backend.onSystemColors((colors) => {
    setSystemDynamic(colors);
  });
  backend.onSystemFont((font) => {
    setSystemFont(font, backend.fontBase);
  });
  let dark = $derived(prefs.theme ? prefs.theme === 'dark' : systemDark);
  // Before anything is drawn, or it would fade in from other colours.
  untrack(() => paint(dark));
  $effect(() => {
    const [night, color] = [dark, paint(dark)];
    // The system still has those of the last time.
    if (!waits) later(() => backend.theme(night, color));
  });
  let looks = $derived(look(dark));
  const flip = () => (prefs.theme = dark ? 'light' : 'dark');

  /** Absent on screens that have nothing to search in. */
  let input = $state<HTMLInputElement>();
  let main = $state<HTMLElement>();
  let list = $state<HTMLElement>();

  let here = $derived(within(dicts));

  // ---- tabs

  let tabs = $state<Tab[]>(load('tabs', []));
  /** The tab words open in; 0 when they need a new one. */
  // After a start they go on in the one that was read last.
  let tab = $state(0);
  // svelte-ignore state_referenced_locally
  tab = tabs.find((x) => x.id === load('tab', 0))?.id ?? 0;
  let now = $derived(tabs.find((x) => x.id === tab));
  let writing: ReturnType<typeof setTimeout>;
  $effect(() => {
    if (popup) return;
    const all = JSON.stringify(tabs);
    const at = tab;
    // Every movement of a page changes them.
    clearTimeout(writing);
    writing = setTimeout(() => {
      localStorage.setItem('tabs', all);
      if (at) store('tab', at);
    }, 400);
  });
  const anotherTab = () => 1 + Math.max(0, ...tabs.map((x) => x.id));

  /** Opens a word beside the one being read. */
  function aside(word: string, behind = prefs.tabsBehind, from?: string, listed = false) {
    const same = tabs.find((x) => x.word === word);
    if (same && same.id === tab) return;
    const id = same?.id ?? anotherTab();
    if (same) reopen(same, from, listed);
    if (!same) tabs.splice(tabs.findIndex((x) => x.id === tab) + 1 || tabs.length, 0, { id, word, scroll: 0, from, listed, used: dayOf(new Date()) });
    if (!behind) return openTab(id);
    const made = tabs.find((x) => x.id === id)!;
    // Ready before it is asked for.
    void fill(pageOf(made));
    say(t('tabOpened', word), { label: t('tabGo'), run: () => openTab(id) });
  }
  function openTab(id: number) {
    if (!tabs.some((x) => x.id === id)) return;
    tab = id;
    go({ at: 'word' });
  }
  function closeTab(x: Tab) {
    const i = tabs.findIndex((y) => y.id === x.id);
    tabs.splice(i, 1);
    pages = pages.filter((p) => p.tab !== x.id);
    if (tab !== x.id) return;
    tab = (tabs[i] ?? tabs[i - 1])?.id ?? 0;
    if (screen.at !== 'word') return;
    if (tab) go({ at: 'word' });
    else section('home');
  }
  /** Closes many at a time. They can come back. */
  function closeTabs(gone: Tab[]) {
    const all = [...tabs], ids = new Set(gone.map((x) => x.id)), was = tab;
    lower();
    tabs = all.filter((x) => !ids.has(x.id));
    pages = pages.filter((p) => !ids.has(p.tab));
    if (ids.has(tab)) tab = 0;
    if (!tabs.length) section('home');
    say(count('tabsClosed', gone.length), { label: t('undo'), run: () => {
      const since = tabs.filter((x) => !all.some((y) => y.id === x.id && !ids.has(y.id)));
      const left = all.filter((x) => ids.has(x.id) || tabs.some((y) => y.id === x.id));
      // A tab opened meanwhile may have got the number of one that was closed.
      let next = Math.max(...[...all, ...tabs].map((x) => x.id));
      for (const x of left) if (ids.has(x.id) && since.some((y) => y.id === x.id)) x.id = ++next;
      tabs = [...left, ...since];
      if (!tab && ids.has(was)) tab = all.find((x) => x.id === was)?.id ?? 0;
      if (screen.at === 'home') showTabs();
    } }, 8000);
  }
  function newTab() {
    tab = 0;
    query = '';
    section('home');
    void tick().then(() => input?.focus());
  }
  function showTabs() {
    go({ at: 'tabs' });
  }
  /** How the first article of a tab begins. */
  async function sum(x: Tab) {
    const { word } = x;
    if (x.gist !== undefined) return;
    const g = await backend.call('gist', { word, ...within(dicts) }).catch(() => undefined);
    if (g && x.word === word) Object.assign(x, { gist: g.text, dict: g.name });
  }
  let glance = 0;
  /**
   * These tabs are on the screen with all of them, and one is likely to be chosen: their pages are made
   * while the reader looks. A page that is not in memory takes many times longer to open.
   */
  async function ahead(seen: Tab[]) {
    const mine = ++glance;
    const wanted = () => mine === glance && screen.at === 'tabs';
    await Promise.all(seen.map(sum));
    // The nearest to the one being read first. That one keeps its page anyway.
    const here = seen.findIndex((x) => x.id === tab);
    const near = seen.map((x, i) => ({ x, far: Math.abs(i - Math.max(0, here)) })).sort((a, b) => a.far - b.far).map((o) => o.x).filter((x) => x.id !== tab).slice(0, ROOM - 1);
    // Others make room for the new ones.
    await prepare(near, wanted);
    // One by one: whatever is asked for meanwhile does not wait for all of them.
    for (const x of [...tabs]) {
      if (!wanted()) return;
      await sum(x);
    }
  }
  /** Makes the pages of these tabs, as long as they are wanted. */
  async function prepare(near: Tab[], wanted: () => boolean) {
    const has = (x: Tab) => pages.find((p) => p.tab === x.id && p.word === x.word && p.from === x.from);
    for (const x of near) {
      const p = has(x);
      if (p) p.seen = ++clock;
    }
    // Asked anew each time: a change of colours or dictionaries throws the pages away.
    const next = () => near.find((x) => !has(x) && tabs.some((y) => y.id === x.id));
    while (next()) {
      // With pauses, or a tab that is chosen at once would wait for the articles of the others.
      await new Promise((r) => setTimeout(r, 150));
      await new Promise<void>(idle);
      if (!wanted()) return;
      const x = next();
      if (!x) break;
      const p = pageOf(x);
      p.ahead = true;
      await fill(p);
    }
  }
  /** The tabs on both sides of the one being read: a swipe leads there at once. Phones with little memory are busy enough. */
  $effect(() => {
    if (!tabSwipes || !reading || ROOM < 8) return;
    const id = tab, i = tabs.findIndex((x) => x.id === id);
    const near = [tabs[i + 1], tabs[i - 1]].filter(Boolean);
    const wait = setTimeout(() => void prepare(near, () => tab === id && screen.at === 'word' && !peek), 1200);
    return () => clearTimeout(wait);
  });

  /** A finger goes over the buttons under an article: tabs pass by above them, see TabPeek.svelte. The last that is known of it. */
  let peek = $state.raw<Swipe>();
  /** A new swipe may begin while the last one is still seen. */
  let peeks = $state(0);
  let tabSwipes = $derived.by((): Rules | undefined =>
    prefs.swipeTabs && TabPeek && !popup && !overlay && screen.at === 'word' && tabs.length > 1 && tab ? { dir: 0, start: 12, lean: 1.5, zone: 0 } : undefined);
  function passTabs(s: Swipe) {
    const going = peek && !peek.end;
    if (s.end ? !going : !going && !s.x) return;
    if (!going) peeks++;
    peek = s;
  }
  /** To the word read before this one in the same tab, or back again. */
  function walk(by: -1 | 1) {
    if (!now) return;
    step(now, by);
    go({ at: 'word' });
  }

  /** Related words in the popup: the dictionary that they are from, the word that they belong to, and the one chosen among them. */
  let tied = $state.raw<{ dict: string; word: string; bases?: string[]; chosen?: string }>();
  /** They are on the screen. Otherwise the list waits for "back", as it was. */
  let listing = $state(false);
  let tiedList = $state<{ flip(by: number): void; edge(by: number): void }>();
  /** The word being read was chosen there: "back" leads to the list. */
  let taken = $derived(!!tied?.chosen && screen.at === 'word' && now?.word === tied.chosen && !!now.back?.length);

  // ---- pages in memory

  /**
   * Words that can come back at once. Never sorted: a frame that is moved in
   * the document loads again.
   */
  let pages = $state.raw<WordPage[]>([]);
  const memory = (navigator as { deviceMemory?: number }).deviceMemory ?? 4;
  const ROOM = memory <= 1 ? 2 : memory <= 2 ? 4 : memory < 8 ? 8 : 12;
  let clock = 0;

  function pageOf(x: Tab) {
    let p = pages.find((p) => p.tab === x.id && p.word === x.word && p.from === x.from);
    if (!p) {
      p = new WordPage(x.id, x.word, x.scroll, x.from, x.spot);
      pages = [...pages, p];
    }
    p.listed = !!x.listed;
    p.seen = ++clock;
    if (pages.length > ROOM) {
      const old = pages.filter((q) => q !== p && q !== page).sort((a, b) => a.seen - b.seen)[0];
      pages = pages.filter((q) => q !== old);
    }
    return p;
  }
  let page = $derived(now && pages.find((p) => p.tab === tab && p.word === now.word && p.from === now.from));
  let found = $derived(page?.found);
  let reading = $derived(screen.at === 'word' && !!found?.dicts.length);
  /** Its articles are on the way: buttons look as if they were here, or the bars would blink. */
  let coming = $derived(screen.at === 'word' && !!now && !found);
  /** Other colours or dictionaries: pages that nobody sees are not worth keeping. */
  const forgetHidden = () => (pages = pages.filter((p) => p === page));
  $effect(() => {
    void looks;
    untrack(forgetHidden);
  });

  function put(p: WordPage, answer: Found) {
    p.answer = answer;
    p.seats = p.shown.slice(0, SEATS).map((d) => d.id);
    p.current = p.seats[0] ?? '';
    return answer;
  }
  /** Whether words are looked up in a dictionary as things are: it may be off, or not in the group. */
  const usual = (id: string) => !!dicts.find((d) => d.id === id)?.enabled && (within(dicts).dicts?.includes(id) ?? true);
  /** Where the word of a page is looked up: also in the dictionary whose list it comes from. */
  function scope({ from, listed }: WordPage) {
    if (muted.only) return within(dicts);
    return { ...within(dicts), first: from && listed && !usual(from) && !muted.ids.includes(from) ? from : undefined };
  }
  /** The list of a dictionary that is not looked up otherwise has led here: what follows from its article stays in it. */
  const stays = (id?: string) => !!id && !!now?.listed && now.from === id && !usual(id);
  async function fill(p: WordPage) {
    if (p.found) return p.found;
    // It is on the page in its first frame.
    const there = backend.found?.(p.word, scope(p));
    if (there) {
      p.made = Object.keys(there.pages).length;
      return put(p, there.answer);
    }
    // A word that is opened comes here twice.
    const r = await (p.asked ??= backend.call('lookup', { word: p.word, ...scope(p) }).catch(fail));
    p.asked = undefined;
    return r && put(p, r);
  }
  /** Puts the word of the current tab on the screen. One that was leafed to does not go into the history. */
  async function arrive(fresh: boolean, leafed = false) {
    if (!now) return;
    now.used = dayOf(new Date());
    const p = pageOf(now);
    // At once, not with the answer: a word that is opened comes here twice, and the second time counts.
    p.fresh = fresh;
    query = p.word;
    const r = await fill(p);
    if (!r || p !== page) return;
    if (r.dicts.length) {
      if (fresh) {
        if (!leafed) {
          recent = [p.word, ...recent.filter((w) => w !== p.word)].slice(0, prefs.historySize);
          store('recent', recent);
          countWord(p.word);
          if (tried < ENOUGH) store('tried', ++tried);
        }
        if (prefs.autoplay) void pronounce(p);
      }
      if (sought) {
        const { id, text } = sought;
        void tick().then(() => {
          if (r.dicts.length > 1 && r.dicts.some((d) => d.id === id)) p.view?.jump(id);
          wanted = text;
          overlay = 'find';
        });
      }
    } else {
      if (suggestions?.query !== p.word) suggestions = undefined;
      void suggest();
    }
    sought = undefined;
  }
  /** Read for more than a moment. */
  $effect(() => {
    const id = reading && page?.current;
    if (!id) return;
    const wait = setTimeout(() => countDict(id), 2500);
    return () => clearTimeout(wait);
  });

  // ---- navigation

  /** The system would keep its menu and handles for the selected text over whatever comes next. */
  function release() {
    const some = !!selection;
    selection = '';
    unselect();
    return some;
  }
  function go(next: Screen, replace = false) {
    overlay = '';
    listing = false;
    release();
    bars = true;
    const here = { screen: screen.at === 'search' ? { at: screen.at, query } : screen, scroll: main?.scrollTop ?? list?.scrollTop ?? 0 };
    const same = here.screen.at === next.at;
    if (next.at === 'home') under = [];
    else if (!same && !replace) {
      // A list of matches is a place to return to, a word typed in full only a step on the way.
      const passing = here.screen.at === 'search' && (wide || !query.trim() || (next.at === 'word' && query.trim() === now?.word));
      const kept = passing ? under : [...under, here];
      under = kept.filter((u) => u.screen.at !== next.at);
    }
    show(next, 0);
  }
  /** Where a list is going to be, for lists that are not there as a whole at once. */
  let depth = $state(0);
  setContext('depth', () => depth);
  let goal: Screen;
  function show(next: Screen, scroll: number) {
    goal = next;
    // Until the rest of the app has been read one sees what was there.
    if (Sheet || ['home', 'search', 'word'].includes(next.at)) enter(next, scroll);
    else void read().then(() => next === goal && enter(next, scroll));
  }
  function enter(next: Screen, scroll: number) {
    screen = next;
    depth = scroll;
    still();
    if (next.at !== 'search') input?.blur();
    if (next.at !== 'search' && next.at !== 'word') query = '';
    if (next.at === 'texts') query = next.query;
    if (next.at === 'word') void arrive(false);
    let ready: Promise<unknown> = Promise.resolve();
    if (next.at === 'search' && next.query) {
      query = next.query;
      ready = suggest();
    }
    void ready.then(tick).then(() => {
      if (screen !== next) return;
      // Another list on the same screen begins at its top.
      depth = 0;
      const box = main ?? list;
      if (box) box.scrollTop = scroll;
    });
    void tick().then(guard);
  }
  /** From the bar at the bottom: "back" leads to the first screen from there. */
  function section(at: Section) {
    if (at === 'dicts') {
      managed = '';
      // The page itself offers that.
      if (notice?.action?.label === t('index')) notice = undefined;
    }
    // Pressed where it leads, it means a new word.
    if (at === 'home' && (screen.at === 'home' || screen.at === 'search')) return type();
    if (at === 'settings') asked.query = '';
    if (screen.at === at) return void (main ?? list)?.scrollTo({ top: 0, behavior: prefs.reader ? 'auto' : 'smooth' });
    go({ at });
    if (at !== 'home') under = [{ screen: { at: 'home' }, scroll: 0 }];
  }
  let deeper = $derived(!!overlay || leafing || listing || taken || under.length > 0);
  /** Closes what is on top. False when there is nothing left but to leave the app. */
  function back() {
    const close = opened[opened.length - 1];
    if (close) {
      close();
      return true;
    }
    if (overlay) {
      overlay = '';
      return true;
    }
    if (screen.at === 'settings' && asked.query) {
      asked.query = '';
      return true;
    }
    if (leafing) {
      settle(false);
      return true;
    }
    if (listing) {
      still();
      listing = false;
      return true;
    }
    if (taken) {
      // To the list, and to the word that it belongs to.
      walk(-1);
      listing = true;
      return true;
    }
    const to = under[under.length - 1];
    if (!to) return false;
    under = under.slice(0, -1);
    bars = true;
    release();
    show(to.screen, to.scroll);
    return true;
  }
  /** In a browser its own back button leaves the page, unless there is an entry to leave first. */
  function guard() {
    if (!native && deeper && !history.state?.guard) history.pushState({ guard: true }, '');
  }
  $effect(() => {
    if (deeper) guard();
  });
  function onpopstate() {
    if (native || history.state?.guard) return;
    if (back()) guard();
  }
  const raise = (what: Overlay) => {
    // These are about the articles.
    if (what === 'toc' || what === 'find') listing = false;
    overlay = what;
  };
  const lower = () => (overlay = '');
  Object.assign(window, {
    /** The system's back button. As everywhere in Android, selected text goes first. */
    goBack: () => (!opened.length && !overlay && release()) || back(),
    /** Volume keys. */
    flipPage: (by: number) => leaf(by),
    /** What was typed into the first screen before the page was there, see Cover.kt. `sent`: with the key for that. */
    typed(text: string, from: number, to: number, sent: boolean) {
      if (screen.at !== 'search') go({ at: 'search' });
      query = text;
      void tick().then(() => {
        input?.focus();
        input?.setSelectionRange(from, to);
      });
      void suggest().then(async () => {
        if (sent) onsubmit();
        if (sent && screen.at === 'word') return hide(true);
        await tick();
        backend.shown?.();
      });
    },
    /** Two fingers: 0 when they come down, then how much farther apart they are. */
    pinch(ratio: number, y = 0) {
      if (!ratio) return void squeeze(y);
      if (!pinched) return;
      pinched.ratio = ratio;
      pinched.go?.();
    },
  });
  /** What two fingers are changing; `go` is there once the line between them is known. */
  let pinched: { ratio: number; go?: () => void } | undefined;
  async function squeeze(y: number) {
    pinched = undefined;
    const view = reading && prefs.pinch && !overlay && page?.view;
    const id = view && view.at(y);
    if (!id) return;
    const mine: { ratio: number; go?: () => void } = { ratio: 1 };
    pinched = mine;
    const from = prefs.pinch === 'all' ? prefs.scale : sizeOf(id);
    const stay = await view.steady(y);
    let last = from;
    mine.go = () => {
      const to = sizeNear(from * mine.ratio);
      if (to === last) return;
      last = to;
      stay();
      sized(id, to);
    };
    mine.go();
  }
  /** Two fingers on this article have chosen a size: its own in percent of the common one, or the common one. */
  function sized(id: string, to: number) {
    if (prefs.pinch === 'all') {
      prefs.scale = to;
      return say(`${t('fontSize')}: ${to}%`);
    }
    setView(id, { scale: to });
    // Whoever wanted larger letters everywhere finds the way here.
    say(`${dicts.find((d) => d.id === id)?.name ?? ''}: ${to}%`, to === 100 ? undefined : { label: t('sizeForAll'), run: () => void sizeAll(() => (prefs.scale * to) / 100, id) });
  }
  /** The common size. Sizes of dictionaries are counted from it, so they go along; the one that it comes from has none any more. */
  async function sizeAll(to: () => number, like?: string) {
    const stay = await page?.view?.steady();
    stay?.();
    const size = to();
    if (like) setView(like, { scale: undefined });
    prefs.scale = sizeNear(size);
  }
  /** One screen on, whatever is on it. */
  function leaf(by: number) {
    if (listing) return tiedList?.flip(by);
    if (screen.at === 'word') return page?.view?.flip(by);
    const box = main ?? list;
    box?.scrollBy({ top: by * Math.max(48, box.clientHeight - above - below - 48), behavior: prefs.reader ? 'auto' : 'smooth' });
  }

  /** To the very end of it, or to the start. */
  async function leafFar(by: number) {
    if (listing) return tiedList?.edge(by);
    if (screen.at === 'word') return page?.view?.edge(by);
    const box = main ?? list;
    if (by > 0) {
      wholeList();
      await tick();
    }
    box?.scrollTo({ top: by < 0 ? 0 : box.scrollHeight, behavior: prefs.reader ? 'auto' : 'smooth' });
  }

  // ---- search

  function choose(id: string) {
    if (isLang(id)) useLang(id, dicts);
    else prefs.group = id;
    if (muted.only) unmute();
    lower();
    again();
  }
  /** The set of dictionaries has changed. */
  function again() {
    forgetHidden();
    if (query && screen.at !== 'word') void suggest();
    return page && renew(page);
  }
  async function renew(p: WordPage) {
    const r = await backend.call('lookup', { word: p.word, ...scope(p) }).catch(fail);
    // The same answer must not disturb the reader.
    if (!r || JSON.stringify(r) === JSON.stringify(p.answer)) return;
    p.answer = r;
    if (!r.dicts.some((d) => d.id === p.current)) p.current = p.shown[0]?.id ?? '';
    if (!r.dicts.length && p === page && screen.at === 'word') void suggest();
  }
  let asking = 0;
  async function suggest() {
    const mine = ++asking;
    const about = query;
    const r = await backend.call('suggest', { query, limit: prefs.matches, deep: prefs.deep, ...within(dicts) }).catch(fail);
    if (mine !== asking) return;
    if (r) suggestions = { ...r, query: about };
    else suggestions ??= { words: [], similar: false, query: about };
  }
  // The index of phrases goes no deeper than the reader does.
  let deep = prefs.deep;
  $effect(() => {
    if (prefs.deep === deep) return;
    deep = prefs.deep;
    void backend.call('fit', { deep }).then(() => {
      if (query && screen.at === 'search') void suggest();
    }, fail);
  });
  /** From words to the text of articles. The same query, and no step of its own on the way back. */
  function inTexts() {
    const text = query.trim();
    go({ at: 'texts', query: text }, screen.at === 'search');
    if (!text) void tick().then(() => input?.focus());
  }
  function inWords() {
    if (screen.at === 'texts') go({ at: 'search', query: query.trim() }, true);
    input?.focus();
  }
  let pause = 0;
  function seekTexts() {
    clearTimeout(pause);
    if (screen.at === 'texts' && screen.query !== query.trim()) screen = { at: 'texts', query: query.trim() };
  }
  function clear() {
    query = '';
    input?.focus();
    if (screen.at === 'texts') seekTexts();
    else void suggest();
  }
  function oninput() {
    if (screen.at === 'texts') {
      clearTimeout(pause);
      pause = window.setTimeout(seekTexts, 400);
      return;
    }
    if (screen.at !== 'search') go({ at: 'search' });
    void suggest();
  }
  let focused = $state(false);
  function onfocus() {
    focused = true;
    if (screen.at === 'search' || screen.at === 'texts') return;
    go({ at: 'search' });
    if (prefs.selectWord) input?.select();
    // A touch puts it elsewhere a moment later.
    else input?.setSelectionRange(query.length, query.length);
    void suggest();
  }
  /** The keyboard, from the bottom of the screen. */
  function type() {
    if (!input) {
      if (bare) return;
      go({ at: 'home' });
      return void tick().then(() => input?.focus());
    }
    // Focused already, it would not bring the keyboard back.
    input.blur();
    input.focus();
  }
  /** With Ctrl, the middle button or a long press words open in a new tab. */
  function open(word: string, e?: Event | boolean, from?: string, listed = false) {
    word = word.trim();
    if (!word) return;
    const apart = typeof e === 'object' ? e.type === 'contextmenu' || (e instanceof MouseEvent && (e.ctrlKey || e.metaKey || e.button === 1)) : e;
    if (typeof e === 'object' && apart) e.preventDefault();
    if (apart && !popup) return aside(word, undefined, from, listed);
    if (prefs.eachTab && !popup && now && now.word !== word) {
      aside(word, false, from, listed);
      return void arrive(true);
    }
    if (now) turn(now, word, from, false, listed);
    else {
      tab = anotherTab();
      tabs.push({ id: tab, word, scroll: 0, from, listed });
    }
    go({ at: 'word' });
    void arrive(true);
  }
  function onsubmit(e?: Event) {
    e?.preventDefault();
    if (screen.at === 'texts') {
      seekTexts();
      return input?.blur();
    }
    // A pattern is not a word: its matches are in the list.
    if (suggestions?.mask) return input?.blur();
    // Exactly what was typed. When there is no such word, its page offers similar ones.
    open(query);
  }

  // ---- the text of articles

  /** What to show in the article that is being opened. */
  let sought: { id: string; text: string } | undefined;
  function openHit(h: TextHit, e?: Event) {
    sought = { id: h.id, text: h.text[1] ?? '' };
    open(h.word, e);
    if (screen.at !== 'word') sought = undefined;
  }
  /** For all dictionaries, also those to come, or for some. */
  const makeTexts = (ids: string[]) => (here.dicts ? ask?.(ids) : wish?.('texts', true));

  // ---- articles

  let shown = $derived(page?.shown ?? []);

  /** A link leads to the start of an article, also of one in memory: its scripts may have left
      it in another state, such as a search of the dictionary over the text. */
  function anew(word: string, apart?: boolean) {
    const here = now?.word === word;
    const others = apart || (prefs.eachTab && !popup && !here);
    // The article on the screen stays: no tab is opened for it.
    if (apart && here) return;
    for (const x of tabs) {
      if (x.id === tab ? apart : !others || x.word !== word) continue;
      if (x.word === word) x.scroll = 0;
      pages = pages.filter((q) => q.tab !== x.id || q.word !== word);
    }
  }
  function onmessage(p: WordPage, m: FrameMessage) {
    // A finger may still be on an article that has just made way for another one.
    if (m.type === 'swipe') return swipe(m, m.id);
    if (p !== page) return;
    if (m.type === 'lookup') {
      const word = m.word.trim();
      if (m.place !== undefined) anew(word, m.apart);
      // A word that was only tapped is looked up everywhere as usual; the one being read stays as it is.
      const link = m.place !== undefined, same = word === now?.word;
      open(word, m.apart, link ? m.from : same ? now!.from : undefined, link ? stays(m.from) : same && now!.listed);
      const to = m.place && (page?.word === word ? page : pages.find((q) => q.word === word));
      if (to) to.place = { name: m.place!, times: to.place.times + 1 };
    }
    else if (m.type === 'pictures') void illustrate(m.id, m.word, m.urls);
    else if (m.type === 'twice') void (muted.only ? all(m.id) : only(m.id));
    else if (m.type === 'open') backend.open(m.url);
    else if (m.type === 'select') [selection, unselect] = [m.text, m.clear];
    else if (m.type === 'scale') sized(m.id, sizeNear(prefs.pinch === 'all' ? (m.value * 100) / sizeOf(m.id) : (m.value * 100) / prefs.scale));
    else if (m.type === 'voice' && prefs.autoplay) void pronounce(p);
  }
  function pronounce(p: WordPage) {
    const id = Object.keys(p.voices)[0];
    if (!p.fresh || !id) return;
    p.fresh = false;
    return play(id, p.voices[id]).catch(() => {});
  }

  // ---- words of the dictionary beside the article

  let panelDict = $state('');
  /** How much of it is out while something moves, in pixels. */
  let pulled = $state<number>();
  /** The article goes to its new place by itself. */
  let gliding = $state(false);
  /** Those of the article first, then the others where words are looked up. */
  let leaves = $derived.by(() => {
    const first = found?.dicts.map((d) => d.id) ?? [];
    const { dicts: ids } = here;
    const all = dicts.filter((d) => d.state === 'ready' && d.words && (muted.only ? d.id === muted.only : d.id === panelDict || first.includes(d.id) || (ids ? ids.includes(d.id) : d.enabled)));
    const place = (d: Dict) => (first.indexOf(d.id) + 1 || first.length + 1);
    return all.sort((a, b) => place(a) - place(b));
  });
  /** What the word may be there: a noun or a verb, a form of this one or of that one. Missing while it is looked up. */
  let leafNames = $derived.by(() => {
    if (!found) return;
    const own = found.dicts.find((d) => d.id === panelDict);
    return own ? (own.names ?? own.words) : [];
  });
  /** The one that the reader has chosen for a word, in other dictionaries too. */
  let leaning = $state.raw<{ of: string; name: string }>();
  let leaningTo = $derived.by(() => {
    if (!leafNames || !leaning || leaning.of !== now?.word) return;
    const { name } = leaning, low = name.toLowerCase();
    return leafNames.find((n) => n === name) ?? leafNames.find((n) => n.toLowerCase() === low);
  });
  /** The word as the dictionary of the list writes it, or the one that its article begins with. */
  let leafWord = $derived(leaningTo ?? leafNames?.[0] ?? now?.word ?? '');
  function wordIn(id: string) {
    const own = found?.dicts.find((d) => d.id === id)?.words;
    return !own || own[0] === page!.word ? now?.word ?? '' : own[0];
  }

  function unfold(id?: string) {
    panelDict = (id && shown.some((d) => d.id === id) ? id : page?.current) || leaves[0]?.id || '';
    return !!panelDict;
  }
  /** The same for a panel that was closed: it opens with the list that is to be the first. */
  function unfoldAnew(id?: string) {
    if (!unfold(id)) return false;
    // While it is on its way out its list is still seen.
    if (prefs.panelFirst && pulled === undefined) prefs.panelRelated = prefs.panelFirst === 'related';
    return true;
  }
  /** A word that the dictionary of the list does not have: one that has it takes its place. */
  $effect(() => {
    const has = leafing ? found?.dicts ?? [] : [];
    untrack(() => has.length && !has.some((d) => d.id === panelDict) && unfold());
  });
  let stage = $state<HTMLElement>()!;
  /** The popup has related words instead, over the whole article: how far a list goes, and whether it is out. */
  let reach = $derived.by(() => (popup ? width : panelWidth));
  let unrolled = $derived(popup ? listing : leafing);
  let tiedBox = $state<HTMLElement>();
  /** A finger moves the article now. */
  let led = $state(false);
  let glide = 0;
  /** How long it takes and how it runs, for `transition`. */
  let pace = $state('');
  /** Neither a finger nor the article itself is moving anything. */
  function still() {
    clearTimeout(glide);
    gliding = led = false;
    pulled = undefined;
    if (undo) [tied, undo] = [undo, undefined];
  }
  /**
   * Opens or closes the list, from where a finger has left it. Articles get their new width
   * on the way, out of sight, see Page.svelte.
   */
  function settle(open: boolean, speed?: number) {
    const to = open ? reach : 0;
    const set = () => (popup ? (listing = open) : (unfolded = open));
    if (wide || prefs.reader || (pulled ?? (unrolled ? reach : 0)) === to) {
      set();
      return still();
    }
    if (pulled === undefined) {
      pulled = unrolled ? reach : 0;
      flushSync();
      // Drawn where it is, or there would be nothing to start from.
      void stage.offsetWidth;
    }
    // It goes on as fast as the finger did, or there would be a jerk, and stops softly.
    const way = Math.abs(to - pulled);
    const time = Math.round(speed === undefined ? 280 : Math.max(160, Math.min(280, (2 * way) / Math.max(speed, 0.01))));
    const first = speed === undefined ? 2 : (speed * time) / way;
    pace = `${time}ms cubic-bezier(0.3, ${Math.min(1, 0.3 * first).toFixed(2)}, 0.2, 1)`;
    set();
    led = false;
    gliding = true;
    pulled = to;
    clearTimeout(glide);
    glide = window.setTimeout(still, time + 40);
  }
  /**
   * How sure a finger must be: `start` and `lean` as in swipe.ts, then the part of the list
   * that must be out when it is lifted, or how fast it must go, in pixels per millisecond.
   */
  const SURE = [
    { start: 14, lean: 1.6, part: 0.25, fast: 0.4 },
    { start: 24, lean: 2, part: 0.4, fast: 0.6 },
    { start: 44, lean: 2.5, part: 0.6, fast: Infinity },
  ];
  let sure = $derived(SURE[prefs.swipeFar] ?? SURE[1]);
  /** Screens of electronic ink cannot keep up with a finger. */
  let swipes = $derived.by((): Rules | undefined => {
    if (!paired || !prefs.swipe || prefs.reader || overlay || !(unrolled || reading)) return;
    const zone = prefs.swipe === 'edge' && !unrolled ? Math.round(width / 3) : 0;
    return { dir: unrolled === language.rtl ? 1 : -1, start: sure.start, lean: sure.lean, zone };
  });
  /** Where articles are the wrong place to begin, the bar at the bottom is the right one. */
  let onPage = $derived(prefs.swipe === 'bar' && !unrolled ? undefined : swipes);
  /** From a word the other way, for a new tab. While that way closes the list, it does nothing else. */
  let wordSwipe = $derived.by((): 1 | -1 | 0 => {
    const way = language.rtl ? 1 : -1;
    return prefs.swipeTab && !popup && !overlay && screen.at === 'word' && onPage?.dir !== way ? way : 0;
  });
  /** Where the article was when a finger took it. */
  let base = 0;
  /** What was in the popup's list before the finger came, for when it thinks better of it. */
  let before: typeof tied, undo: typeof tied;
  /** How much of the list is out at this moment. */
  function reached() {
    if (pulled === undefined) return unrolled ? reach : 0;
    const from = stage.parentElement!.getBoundingClientRect().left;
    if (popup) return tiedBox ? reach - Math.abs(tiedBox.getBoundingClientRect().left - from) : pulled;
    return Math.abs(stage.getBoundingClientRect().left - from);
  }
  function swipe(s: Swipe, id?: string) {
    const turned = language.rtl ? -1 : 1;
    const x = s.x * turned, speed = s.speed * turned;
    if (edged || (leafing && !led && !s.end && pulled === undefined && s.from !== undefined && byEdge(s.from))) {
      edged = !s.end;
      return resize(x, s.end);
    }
    if (!led) {
      if (s.end || !swipes) return;
      // It may be caught on its way.
      base = reached();
      before = tied;
      if (!unrolled && !(popup ? tie(id) : unfoldAnew(id))) return;
      still();
      led = true;
      pulled = base;
    }
    if (!s.end) return void (pulled = Math.max(0, Math.min(reach, base + x)));
    const far = unrolled ? -x : x, fast = unrolled ? -speed : speed;
    // A finger that goes back at the end has thought better of it. A short jerk is not a swipe.
    const enough = fast > -0.2 && (far > Math.min(reach, panelWidth) * sure.part || (fast > sure.fast && far > 40));
    const opens = enough && !unrolled;
    if (popup) {
      if (opens) bars = true;
      else if (!unrolled) undo = before;
    }
    settle(unrolled !== enough, Math.max(0, enough ? fast : -fast));
    if (opens && !popup && !prefs.swipeTold) {
      prefs.swipeTold = true;
      say(t('swipeTold'), { label: t('swipeSet'), run: () => go({ at: 'setting', part: 'panel' }) }, 8000);
    }
  }
  /**
   * Whether a finger that came down there means the edge of the list and not the list: a fingertip
   * does not hit a thin line. A panel that was made wide is more likely to be made narrower.
   */
  function byEdge(from: number) {
    const box = stage.parentElement!.getBoundingClientRect();
    const off = (language.rtl ? box.right - from : from - box.left) - panelWidth;
    const inside = Math.min((box.width - panelWidth) / 2, 48 + Math.max(0, panelWidth - usualWidth) / 2);
    return off > -48 && off < inside;
  }
  /** The finger that swipes has the edge. */
  let edged = false;
  /** The edge of the list was moved by so much; without a number it goes back. */
  function resize(by?: number, end = false) {
    if (by === undefined) return void (sizing = undefined);
    const to = fitWidth(panelWidth + by);
    sizing = end ? undefined : to;
    if (end && to !== panelWidth) prefs.panelWidth = to;
  }
  /** A word from the list, in place of the one being read. */
  function leafTo(word: string, id?: string) {
    if (!now) return;
    overlay = '';
    release();
    bars = true;
    // From one dictionary to another with the same word.
    if (id && word === now.word && shown.some((d) => d.id === id)) return page?.view?.jump(id, true);
    turn(now, word, id, true, stays(id));
    void arrive(true, true).then(tick).then(() => {
      // With the usual order of dictionaries this one may be far below.
      if (id && !prefs.linkDict && page?.word === word) page.view?.jump(id);
    });
  }

  // ---- related words in the popup: there is no room beside the article, so they take its place

  function unroll(id?: string) {
    if (!tie(id)) return;
    still();
    overlay = '';
    bars = true;
    listing = true;
  }
  /** What the list is to show, before it is seen. */
  function tie(id = page?.reached || page?.current || shown[0]?.id) {
    if (!id) return false;
    release();
    tied = { dict: id, word: wordIn(id), bases: found?.bases.map((b) => b.word) };
    return true;
  }
  function pickTied(word: string) {
    if (!now || !tied) return;
    const { dict } = tied;
    still();
    listing = false;
    if (word === now.word) return;
    tied = { ...tied, chosen: word };
    turn(now, word, dict, false, stays(dict));
    void arrive(true);
  }

  // ---- find on page

  let wanted = $state('');
  let hit = $state(0);
  let finder = $state<HTMLInputElement>();
  let finding = $derived(overlay === 'find' ? wanted.trim() : '');
  let total = $derived(shown.reduce((n, d) => n + (page?.hits[d.id] ?? 0), 0));
  /** Which match of which dictionary is the current one. */
  let mark = $derived.by(() => {
    let left = hit;
    for (const d of shown) {
      const n = page?.hits[d.id] ?? 0;
      if (left < n) return { id: d.id, index: left };
      left -= n;
    }
  });
  $effect(() => {
    if (overlay === 'find') finder?.select();
  });
  const seek = (by: number) => total && (hit = (hit + by + total) % total);

  let bars = $state(true);

  async function copy() {
    const word = found?.word ?? query;
    await backend.copy(word).then(() => say(t('copiedWord', word)), fail);
  }
  /** The article whose menu is open. */
  let menuOf = $state('');
  let article = $derived(found?.dicts.find((d) => d.id === menuOf));
  let articles = $derived(shown.filter(readable));
  /** The dictionary that needs no choosing. */
  let one = $derived(articles.length === 1 ? articles[0].name : '');
  /** Articles to another app or to the clipboard. */
  async function send(list: Article[], share: boolean) {
    lower();
    const text = await textOf(list).catch(fail);
    if (text === undefined) return;
    if (!text) return say(t('articleEmpty'));
    if (share && (await backend.share(list[0].word, text).catch(() => false))) return;
    const done = list.length > 1 ? t('copiedArticles', String(list.length)) : t('copiedArticle', list[0].name);
    await backend.copy(text).then(() => say(done), fail);
  }
  /** Pictures of an article from the internet, because the reader asked for them. */
  async function illustrate(id: string, word: string, urls: string[]) {
    lower();
    const failed = await loadPictures(id, word, urls);
    if (failed === undefined) return;
    if (failed < urls.length && !prefs.wikiPictures && !prefs.picturesOffered && !popup) {
      // Once and never again.
      prefs.picturesOffered = true;
      return say(t('picturesOffer'), { label: t('settings'), run: () => go({ at: 'setting', part: 'article' }) }, 12_000);
    }
    if (failed) say(failed < urls.length ? t('picturesSome', String(failed)) : t('picturesNone'));
  }
  /** From the menu of the page: with several articles the reader says which. */
  const choice = (share: boolean) => (articles.length > 1 ? raise(share ? 'share' : 'copy') : void send(articles, share));
  async function paste() {
    const text = (await backend.paste().catch(() => ''))?.trim();
    if (!text) return say(t('clipboardEmpty'));
    if (screen.at !== 'texts') return take(text);
    query = text;
    seekTexts();
  }
  /** A word or a phrase is looked up, a longer text is laid out word by word. */
  function take(text: string) {
    if (text.length > 80 || text.split(/\s+/).length > 8) go({ at: 'reading', text: text.slice(0, 20_000) });
    else open(text);
  }
  async function random() {
    const from = dicts.filter((d) => d.state === 'ready' && d.words && (within(dicts).dicts?.includes(d.id) ?? d.enabled));
    const d = from[Math.floor(Math.random() * from.length)];
    if (!d) return;
    const r = await backend.call('headwords', { id: d.id, from: Math.floor(Math.random() * d.words), limit: 1 }).catch(fail);
    if (r?.words[0]) open(r.words[0]);
  }
  async function saveHistory() {
    const done = await backend.save('history.txt', recent.join('\n') + '\n').catch(fail);
    if (done) say(t('saved'));
  }
  function clearHistory() {
    if (!confirm(t('clearAsk'))) return;
    recent = [];
    store('recent', recent);
  }

  async function speak() {
    if (!page) return;
    const { current, voices } = page;
    // A real recording first: from the dictionary being read, then from any other.
    const id = voices[current] ? current : found?.dicts.find((d) => voices[d.id])?.id;
    if (id && (await play(id, voices[id]).then(() => true, () => false))) {
      if (id !== current) say(t('speakFrom', found?.dicts.find((d) => d.id === id)?.name));
      return;
    }
    const word = found?.word ?? page.word;
    const from = dicts.find((d) => d.id === current)?.from ?? '';
    const cyrillic = /[\u0400-\u04ff]/.test(word);
    // Dictionaries that work both ways name only one of their languages.
    const fits = from && cyrillic === /^(ru|uk|be|bg|sr|mk|kk|ky|tg|tt|ba|mn)$/.test(from);
    const lang = fits ? from : cyrillic ? 'ru' : 'en';
    await backend.speak(word, lang).catch(() => say(t('noSpeech')));
  }

  // ---- favourites

  function star() {
    const word = found?.word ?? page?.word ?? query;
    if (kept(word)) {
      const from = favorites.folders.filter((f) => f.words.includes(word)).map((f) => f.id);
      drop(word);
      return say(t('dropped', word), { label: t('undo'), run: () => from.forEach((id) => keep(word, id)) });
    }
    const f = keep(word, group()?.folder);
    say(t('kept', `${word} (${f.name})`), favorites.folders.length > 1 ? { label: t('folderOther'), run: () => raise('folders') } : undefined);
  }
  function note(word: string) {
    noting = word;
    overlay = 'note';
  }

  /** Silences a dictionary, or all the others, until the app is closed. */
  function mute(id: string) {
    muted.ids = [...muted.ids, id];
    lower();
    void again();
  }
  async function only(id: string) {
    lower();
    // There may be no others.
    if (!dicts.some((d) => d.id !== id && usual(d.id))) return;
    const back = page?.view?.hold(id);
    Object.assign(muted, { ids: dicts.map((d) => d.id).filter((x) => x !== id), only: id });
    say(t('onlyOne', nameOf(id)), { label: t('onlyAll'), run: () => all(id) }, 8000);
    await again();
    await tick();
    back?.();
  }
  /** Brings back what was silenced. The article of this dictionary stays where it is. */
  async function all(id = '') {
    lower();
    const back = id ? page?.view?.hold(id) : undefined;
    unmute();
    say(group()?.name ?? t('groupAll'));
    await again();
    await tick();
    back?.();
  }
  const nameOf = (id: string) => dicts.find((d) => d.id === id)?.name ?? '';

  // ---- dictionaries

  let quiet: ReturnType<typeof setTimeout>;
  function say(text: string, action?: Action, time = action ? 4500 : 2800) {
    notice = { text, action };
    clearTimeout(quiet);
    quiet = setTimeout(() => (notice = undefined), time);
  }
  function fail(e: unknown): undefined {
    say(String(e) === 'busy' ? t('busy') : t('error', problem(e)));
  }

  // ---- new versions of the app

  const toUpdates = () => go({ at: 'setting', part: 'data' });
  function lookForUpdates() {
    if (document.visibilityState !== 'visible') return;
    void lookDaily?.(({ version }) => say(t('updateFound', version), { label: t('updateGet'), run: () => { toUpdates(); getSeen?.(); } }, 12_000));
  }
  $effect(() => {
    if (!backend.update || popup || !lookDaily) return;
    // The start is over by then, and the first word is found.
    const soon = setTimeout(lookForUpdates, 5000);
    document.addEventListener('visibilitychange', lookForUpdates);
    return () => {
      clearTimeout(soon);
      document.removeEventListener('visibilitychange', lookForUpdates);
    };
  });

  const isNew = (d: Dict) => d.state === 'new' && d.enabled;
  /** New dictionaries go into the groups where they belong. */
  function regroup(all: Dict[]) {
    joinGroups(all);
    // Few have groups with conditions, so what these need is not in the first script.
    if (prefs.groups.some((g) => g.rule)) void read().then(() => more.keepRules?.(all));
  }
  /** What there is in the folders. */
  async function scan(how: { quick?: boolean; again?: boolean } = {}) {
    const next = await backend.call('refresh', how).catch(fail);
    loaded = true;
    // The same list must not disturb the reader.
    if (next && JSON.stringify(next) !== JSON.stringify(dicts)) dicts = next;
    // The popup would write settings that the app may be changing.
    if (next && !popup) regroup(next);
    if (!how.quick) lookedThrough();
    return next;
  }
  /** So many dictionaries are indexed at the same time. A browser has one thread for all of them, and a phone needs one for the reader. */
  const hands = backend.copies ? 1 : Math.max(1, Math.min(4, (navigator.hardwareConcurrency || 2) - 1));
  /** Finished dictionaries can be used right away. */
  async function index(look = false) {
    // It takes along those that have come meanwhile.
    if (working) return;
    const tried = new Set<string>();
    // Whatever is left when the app is closed in the middle has to be offered again.
    store('offered', '');
    if (look) {
      // A file that was still being copied when the app was opened has grown since.
      working = dicts.find(isNew)?.id ?? '';
      await scan();
    }
    /** Small ones together, for the list is drawn anew whenever some are ready. The size is that of the main file, which may say little. */
    const next = () => {
      const ids: string[] = [];
      let size = 0;
      for (const d of dicts) {
        if (!isNew(d) || tried.has(d.id)) continue;
        if (ids.length === 8 || ((size += d.size) > 4e6 && ids.length)) break;
        ids.push(d.id);
        tried.add(d.id);
      }
      return ids;
    };
    const now = new Set<string>();
    let most = 1;
    const work = async () => {
      for (let ids; (ids = next()).length; ) {
        ids.forEach((id) => now.add(id));
        working = [...now].join();
        const left = dicts.filter(isNew).length;
        most = Math.max(most, left);
        await inTurn('index', t('indexing'), dicts.find((d) => d.id === ids[0])?.name ?? '', most > 1 ? 1 - left / most : null);
        const done = await backend.call('index_all', { ids }).catch(fail);
        ids.forEach((id) => now.delete(id));
        for (const d of done ?? []) {
          const i = dicts.findIndex((x) => x.id === d.id);
          if (i >= 0) dicts[i] = { ...d, enabled: dicts[i].enabled };
        }
        if (page?.answer && !page.answer.dicts.length) void renew(page);
      }
      working = [...now].join();
    };
    await Promise.all(Array.from({ length: hands }, work));
    // A look at the folders meanwhile may have answered later than some of them, though it knows less.
    await scan({ quick: true });
    working = '';
    over('index');
    settled = true;
    again();
    void backend.call('warm', {}).catch(fail);
  }
  /** The start is long over, or its place was taken by the index of words. */
  let settled = $state(false);
  $effect(() => attend?.({
    dicts: () => dicts,
    free: () => !working && !busy,
    watched: () => screen.at === 'dicts' || screen.at === 'texts',
    fail,
  }));
  /** Dictionaries that are to be prepared for more than looking words up. When there are others, it goes through all of them again. */
  let ripe = $derived(
    settled && !working && !popup && (tiedOn() || prefs.textsAhead)
      ? [tiedOn(), prefs.textsAhead, ...dicts.filter((d) => d.enabled && d.state === 'ready').map((d) => d.id).sort()].join() : '');
  $effect(() => {
    if (ripe) goOn && untrack(goOn);
  });
  async function refresh(how?: { again: boolean }) {
    const next = await scan(how);
    if (next) await index();
    return next;
  }
  /**
   * Somebody may have put new dictionaries into the folders. Two hundred of them keep a phone busy
   * for minutes, so when to begin is for the reader to say, who is asked once.
   */
  async function check() {
    if (!(await scan()) || working) return;
    again();
    void backend.call('warm', {}).catch(fail);
    const fresh = dicts.filter(isNew).map((d) => d.id);
    const offered = [...fresh].sort().join();
    if (!fresh.length || screen.at === 'dicts' || offered === load('offered', '')) return;
    store('offered', offered);
    const run = () => {
      section('dicts');
      void index(true);
    };
    say(count('unindexed', fresh.length), { label: t('index'), run }, 10000);
  }
  /** Asked for by the reader, who is told what came of it. */
  async function update() {
    // One is indexed already, and its row shows that.
    if (working) return;
    const files = (all: Dict[]) => all.map((d) => `${d.id} ${d.size}`).sort().join();
    const before = files(dicts);
    const next = await refresh({ again: true });
    if (next) say(t(files(next) === before ? 'refreshedSame' : 'refreshed'));
  }
  async function add(files?: File[]) {
    busy = files ? t('copying', '') : '';
    const chosen = await backend.add(files, (name, part) => (busy = `${t('copying', name)} ${Math.round(part * 100)}%`)).catch(fail);
    busy = '';
    if (!chosen) return;
    if (screen.at !== 'dicts') section('dicts');
    await refresh();
    if (!dicts.length) say(t('empty'));
  }
  let about = $state('');
  let chosen = $derived(dicts.find((d) => d.id === about));
  /** The reader has given a dictionary other languages or another name. */
  function described(all: Dict[]) {
    regroup((dicts = all));
    // Pages in memory have the names from when their words were looked up.
    const names = new Map(all.map((d) => [d.id, d.name]));
    for (const p of pages) {
      if (p.answer?.dicts.some((d) => names.has(d.id) && names.get(d.id) !== d.name))
        p.answer = { ...p.answer, dicts: p.answer.dicts.map((d) => ({ ...d, name: names.get(d.id) ?? d.name })) };
    }
  }
  async function reindex(d: Dict) {
    lower();
    working = d.id;
    await inTurn('index', t('indexing'), d.name, null);
    const done = await backend.call('index', { id: d.id, again: true }).catch(fail);
    working = '';
    over('index');
    if (!done) return;
    dicts[dicts.findIndex((x) => x.id === d.id)] = done;
    if (done.state === 'ready') say(count('words', done.words));
  }
  async function remove(d: Dict) {
    const paths = await backend.call('files', { id: d.id }).catch(fail);
    if (!paths || !confirm(t(backend.copies ? 'removeAsk' : 'deleteAsk', d.name) + '\n\n' + paths.join('\n'))) return;
    lower();
    const gone = await backend.remove(paths).then(() => true, (e) => say(String(e).includes('readonly') ? t('readonly') : t('error', problem(e))));
    if (gone) await backend.call('forget', { id: d.id }).catch(fail);
    await refresh();
  }
  function ondrop(e: DragEvent) {
    e.preventDefault();
    if (backend.copies && e.dataTransfer?.files.length) {
      if (screen.at !== 'dicts') section('dicts');
      void add([...e.dataTransfer.files]);
    }
  }

  let width = $state(innerWidth);
  let broad = $state(innerWidth >= 900);
  /** The on-screen keyboard takes a part of the window. */
  let typing = $derived(keyboard.up);
  let tallest = $state(innerHeight), widest = innerWidth;
  function onresize() {
    width = innerWidth;
    broad = innerWidth >= 900;
    tallest = innerWidth === widest ? Math.max(tallest, innerHeight) : innerHeight;
    widest = innerWidth;
    height = innerHeight;
    if (!keyboard.told) keyboard.up = innerHeight < tallest * 0.8;
  }
  let wide = $derived(broad && !popup);

  /**
   * The field at the bottom goes up with the keyboard, not after it: how far, in pixels, until the window has got its
   * new height. Android 11 and newer tell when the keyboard moves, and how. For older ones it goes up at a touch, as
   * high as the keyboard was the last time.
   */
  let lift = $state(0);
  let height = $state(innerHeight);
  let shift = $derived(Math.max(0, lift - (tallest - height)));
  let dock = $state<HTMLElement>();
  let rising: Animation | undefined, late = 0;
  const keys = load<Record<string, number>>('keys', {});
  function rise(by: number, ms: number, way: number[]) {
    const el = document.activeElement;
    if (!low || typing || !el || !dock?.contains(el) || !el.matches('input')) return false;
    if (lift) return true;
    const from = el.getBoundingClientRect().bottom;
    // The buttons make room at once, and the field goes on from where it was.
    flushSync(() => (lift = by));
    const start = from - el.getBoundingClientRect().bottom - shift;
    if (!prefs.reader) rising = dock.animate?.(way.map((part) => ({ transform: `translateY(${start - (start + shift) * part}px)` })), ms);
    clearTimeout(late);
    late = window.setTimeout(() => {
      if (!lift) return;
      // There may be a real keyboard now.
      delete keys[innerWidth];
      store('keys', keys);
      fallBack();
    }, 1500);
    return true;
  }
  function fallBack() {
    lift = 0;
    rising?.cancel();
  }
  /** At a touch. A field that has kept the focus while the keyboard was away only hears of a click. */
  function guess() {
    if (native && !first?.start.follows && keys[innerWidth]) rise(keys[innerWidth], 220, [0, 0.42, 0.72, 0.88, 0.96, 1]);
  }
  Object.assign(window, { lift: (by: number, ms = 0, way: number[] = []) => (by ? rise(by / devicePixelRatio, ms, way) : fallBack()) });
  $effect(() => {
    const now = tallest - height;
    if (!low || !typing || now < 80) return;
    if (keys[innerWidth] !== now) {
      keys[innerWidth] = now;
      store('keys', keys);
    }
    if (untrack(() => lift)) fallBack();
  });
  /** As wide as the panel is until its edge is moved. */
  let usualWidth = $derived(wide ? 300 : Math.round(Math.min(280, Math.max(148, width * 0.44))));
  /** On a phone that lies on its side the name and the switch of the panel share a row. */
  let least = $derived(tallest <= 480 && width >= 560 ? 200 : 120);
  /** Room is left for the article. */
  let most = $derived(Math.round(wide ? Math.min(480, width * 0.4) : Math.min(400, width * 0.6)));
  const fitWidth = (w: number) => Math.round(Math.max(least, Math.min(most, w)));
  let panelWidth = $derived(prefs.panelWidth ? fitWidth(prefs.panelWidth) : usualWidth);
  /** How wide it is under a finger that moves its edge. */
  let sizing = $state<number>();
  /** Where the article would be laid out anew under the finger, or the screen is too slow, only a line goes along. */
  let lined = $derived(wide || prefs.reader);
  /** The article goes along with the edge. Like the list it gets its new width after that. */
  let edging = $derived(sizing !== undefined && !lined && leafing);
  /** On a wide screen nothing moves: the list has a place of its own. */
  let moving = $derived((pulled !== undefined || edging) && !wide);
  /** How much of the list is out, from 0 to 1. */
  let out = $derived(moving && !edging ? pulled! / reach : unrolled ? 1 : 0);
  const across = (by: number) => `translateX(${language.rtl ? -by : by}px)`;
  /** Without groups there is nothing to choose from. */
  let choosable = $derived(!!prefs.groups.length || !!prefs.inLang || !!muted.ids.length);
  /** From the first word on: otherwise nothing shows that there are tabs, nor how to add one. */
  let strip = $derived((wide || prefs.tabs !== 'cards') && !popup && tabs.length > 0);
  let at = $derived(screen.at);
  let full = $derived(!['home', 'search', 'word'].includes(at));
  /** Nothing to search in yet. */
  let bare = $derived(loaded && !dicts.length);
  /** Words to repeat today. */
  let waiting = $derived(dueCount());
  let showList = $derived((screen.at === 'search' || screen.at === 'home' || (wide && !full)) && !bare);
  /** Something is asked for that has not been read yet. */
  let lacking = $derived(!Sheet && (full || bare || leafing || listing || moving || !!overlay));
  /** Sections have their own names on them, and nothing of theirs to look up above. */
  let head = $derived<'' | 'title' | 'search'>(
    popup ? (screen.at === 'reading' ? 'title' : 'search')
    : ['favorites', 'progress', 'dicts', 'settings'].includes(screen.at) || bare && screen.at === 'home' ? ''
    : screen.at === 'setting' ? (wide ? '' : 'title')
    : ['tabs', 'review', 'reading', 'headwords', 'bars'].includes(screen.at) ? 'title' : 'search');
  /**
   * The field for a word is at the bottom, on every screen that has it: a field that changes sides would have to be
   * looked for. It shares one block with the buttons there, for two bars one over the other are too many on a phone.
   */
  let low = $derived(prefs.searchLow && !popup && !wide && (head === 'search' || overlay === 'find'));
  let title = $derived(screen.at === 'headwords' ? dicts.find((d) => screen.at === 'headwords' && d.id === screen.id)?.name ?? ''
    : screen.at === 'setting' ? t(parts.find((p) => screen.at === 'setting' && p.id === screen.part)!.name)
    : screen.at === 'tabs' || screen.at === 'review' || screen.at === 'reading' || screen.at === 'bars' ? t(screen.at) : '');

  // ---- bars

  /**
   * How much of the page the bars cover. It stays so when they go away for a time, as for the
   * keyboard: the end of an article must not get under a bar that comes back.
   */
  let above = $state(66), below = $state(78);
  /** The same for articles. Those that wait behind other screens keep theirs, or they would lose their place. */
  let around = $state({ above: 66, below: 78 });
  // svelte-ignore state_referenced_locally
  ({ above, below } = load('covered', around));
  /** The bar at the bottom is there. */
  let footed = $derived(!typing && !lift && overlay !== 'find' && (screen.at === 'word' || !popup));
  /** Where the strip of tabs is now. At the bottom it shares one block with the buttons, and goes away with them. */
  let stripAt = $derived(!strip || full || (screen.at === 'search' && !wide) ? '' : wide || prefs.tabs !== 'low' ? 'top' : footed ? 'bottom' : '');
  /** The same for the icons of dictionaries. They are next to the article, also while it is on its way: nothing moves when it comes. */
  let iconsAt = $derived(!prefs.dictIcons || popup || bare || screen.at !== 'word' || (found && !shown.length) ? '' : wide || prefs.dictIcons !== 'low' ? 'top' : footed ? 'bottom' : '');
  /** There is more in the block at the bottom than the buttons. */
  let docked = $derived(low || stripAt === 'bottom' || iconsAt === 'bottom');
  function cover(at: 'above' | 'below', height: number) {
    if (at === 'above') above = height; else below = height;
    if (screen.at === 'word') around[at] = height;
    // The next start will be there, and need not put everything in its place twice.
    if (screen.at === 'home' && !popup) cache('covered', { above, below });
  }

  /** The popup has one word and no sections. */
  const apart: ButtonId[] = ['newTab', 'tabs', 'note', 'favorites', 'progress', 'dicts', 'settings'];
  /** The side panel, or its related words in the popup. */
  let paired = $derived(popup ? tiedMay() : panelOn());
  /** The bar at the bottom belongs to the side panel then, and not to tabs. */
  let barPulls = $derived(prefs.swipe === 'bar' && paired);
  /** In the popup nothing else leads to them, no swipe either, so their button is there without being asked for. */
  function barHere(at: Place) {
    const ids = bar(at);
    if (!popup || at !== 'bottom' || ids.length >= places.bottom.most || [...ids, ...bar('top')].includes('words')) return ids;
    const i = ids.indexOf('toc') + 1 || Math.min(2, ids.length);
    return [...ids.slice(0, i), 'words' as ButtonId, ...ids.slice(i)];
  }
  const fitting = (at: Place) => barHere(at).filter((id) => (!popup || !apart.includes(id)) && (id !== 'groups' || at !== 'top' || choosable) && (id !== 'words' || paired));
  let placed = $derived([...fitting('top'), ...fitting('bottom')]);
  /** Buttons that the reader has taken off the bars, and those that never were there. */
  let spareHere = $derived((['search', 'words', 'toc', 'speak', 'prev', 'next', 'star', 'find', 'note', 'copy', 'copyArticle', 'share', 'groups', 'newTab', 'tabs'] as ButtonId[])
    .filter((id) => !(id === 'groups' && !choosable) && !placed.includes(id) && !(popup && apart.includes(id)) && !(id === 'tabs' && tabs.length < 2) && !(id === 'words' && !paired) && !act(id).off));

  /** The same for all other screens: nothing there is about a word. Arrows are only of use on a bar. */
  let spareMain = $derived(places.main.offer.filter((id) =>
    !bar('main').includes(id) && id !== 'pageDown' && id !== 'pageUp' && !(id === 'groups' && !choosable) && !act(id).off));
  let spare = $derived(screen.at === 'word' ? spareHere : spareMain);

  let counter = $derived(!popup && !strip && tabs.length > 0 && !(screen.at === 'word' && placed.includes('tabs')));

  interface Act {
    run: () => void;
    /** After a long press. */
    hold?: () => void;
    off?: boolean;
    on?: boolean;
    /** Instead of the usual name. */
    label?: string;
    caption?: string;
  }
  function act(id: ButtonId, off = !reading && !coming): Act {
    const word = found?.word ?? now?.word ?? '';
    const then = (run: () => unknown) => () => void (reading && run());
    switch (id) {
      case 'search': return { run: type };
      case 'toc': return { run: () => (coming ? undefined : raise('toc')), hold: then(() => page?.view?.sweep()), off: off && !muted.ids.length };
      case 'words': if (popup) return { run: then(() => { if (!listing) return unroll(); still(); listing = false; }), off, on: listing, label: t('related'), caption: t('related') };
      return { run: () => (leafing ? settle(false) : reading && unfoldAnew() && settle(true)), off: off && !leafing, on: leafing };
      case 'speak': return { run: then(speak), off };
      case 'prev': case 'next': {
        const to = (id === 'prev' ? now?.back : now?.next)?.slice(-1)[0]?.word;
        return { run: () => walk(id === 'prev' ? -1 : 1), off: !to, caption: to, label: to && t(id === 'prev' ? 'wordBackTo' : 'wordForwardTo', to) };
      }
      case 'star': return { run: star, off, on: !off && kept(word) };
      case 'note': return { run: () => note(word), off: !found && !coming, label: !word ? undefined : t(noteOf(word) ? 'noteEditTo' : 'noteAddTo', word) };
      case 'find': return { run: then(() => raise('find')), off };
      case 'copy': return { run: then(copy), off, label: !off ? t('copyWord', word) : undefined };
      case 'copyArticle': return { run: then(() => choice(false)), off: off || (reading && !articles.length), label: one ? t('copyArticleOf', one) : undefined };
      case 'share': return { run: then(() => choice(true)), off: off || (reading && !articles.length), label: one ? t('shareArticleOf', one) : undefined };
      case 'groups': return { run: () => raise('groups'), on: !!prefs.group || !!muted.ids.length };
      case 'newTab': return { run: newTab };
      case 'tabs': return { run: showTabs, off: !tabs.length };
      case 'pageDown': return { run: () => leaf(1), hold: () => leafFar(1) };
      case 'pageUp': return { run: () => leaf(-1), hold: () => leafFar(-1) };
      case 'nextDict': return { run: () => page?.view?.turn(1), hold: () => page?.view?.far(1), off: off || listing };
      case 'prevDict': return { run: () => page?.view?.turn(-1), hold: () => page?.view?.far(-1), off: off || listing };
      case 'smaller': return { run: () => sizeAll(() => prefs.scale - 10), off: prefs.scale <= 50 };
      case 'bigger': return { run: () => sizeAll(() => prefs.scale + 10), off: prefs.scale >= 300 };
      case 'theme': return { run: flip };
      case 'paste': return { run: () => void paste() };
      case 'random': return { run: () => void random(), off: !dicts.length };
      case 'review': return { run: () => go({ at: 'review' }), on: screen.at === 'review' };
      case 'more': return { run: () => raise('menu') };
      case 'home': return { run: () => section('home'), on: ['home', 'search', 'texts'].includes(screen.at) };
      default: return { run: () => section(id), on: screen.at === id || (id === 'settings' && screen.at === 'setting') };
    }
  }
  function fitted(el: HTMLElement) {
    // Whatever changes the room for captions.
    void [bar('main'), bar('bottom'), prefs.captions, language.code];
    fit(el, width);
  }
  let helped = $state(load('helped', false));
  function helpDone() {
    helped = true;
    store('helped', true);
    lower();
  }

  const sections: ButtonId[] = ['home', 'favorites', 'progress', 'dicts', 'settings'];
  function onkeydown(e: KeyboardEvent) {
    const free = !(e.target as Element).closest?.('input, textarea, select');
    if (e.key === '/' && free) type();
    else if (e.key === 'Escape' && (opened.length || overlay || screen.at === 'search')) back();
    else if (e.key === 'f' && (e.ctrlKey || e.metaKey) && reading && !overlay) raise('find');
    else if (e.altKey && e.key === 'ArrowLeft' && now?.back?.length) walk(-1);
    else if (e.altKey && e.key === 'ArrowRight' && now?.next?.length) walk(1);
    else if (free && (e.key === 'PageDown' || e.key === 'PageUp')) leaf(e.key === 'PageDown' ? 1 : -1);
    else return;
    e.preventDefault();
  }

  // ---- start

  function begin(start: Start) {
    if (start.edges) setEdges(start.edges);
    if (!start.popup) return;
    popup = true;
    side = start.side;
    still();
    [tied, listing] = [undefined, false];
    tabs = [];
    tab = 0;
    pages = [];
    screen = { at: 'home' };
  }
  /** For typing, right from the start. Without dictionaries there is no field. */
  function ready() {
    if (!input || !backend.keyboard) return;
    input.focus();
    backend.keyboard();
  }
  /** The app was opened with the icon of this group. What is on the screen stays only if it is in use already. */
  function use(id: string) {
    if (id === prefs.group && !muted.ids.length) return;
    if (isLang(id) ? !dicts.some((d) => d.enabled && inLang(d, id)) : !prefs.groups.some((g) => g.id === id)) return say(t('groupGone'));
    unmute();
    choose(id);
    go({ at: 'home' });
  }
  /** The window was opened for this word, or for typing one. */
  function bring({ query: word, tab: chosen, group: wanted }: Start) {
    if (wanted && !popup) use(wanted);
    if (!word) {
      if (popup) void tick().then(() => input?.focus());
      else if (prefs.keyboard && screen.at === 'home') void tick().then(ready);
      return;
    }
    // Chosen on this very screen, only that it was not there yet.
    if (chosen !== undefined) return tabs.some((x) => x.id === chosen) ? openTab(chosen) : open(word);
    // A word from another app does not take the place of one being read.
    if (!popup) tab = 0;
    take(word);
    // In the popup there is nothing to go back to before that word.
    if (popup) under = [];
  }
  /** The popup needs a dictionary to begin with. */
  function land() {
    if (!first) return;
    begin(first.start);
    const all = first.dicts ?? dicts;
    loaded = popup ? all.some((d) => d.state === 'ready') : !!first.dicts;
    if (!loaded) return;
    dicts = all;
    if (waits) stand();
    else bring(first.start);
  }
  /** Nearly everything is there before the word is: bars, cards, and frames for articles. */
  function stand() {
    tab = 1;
    tabs = [{ id: tab, word: '', scroll: 0 }];
    screen = { at: 'word' };
    const card = (_: unknown, i: number) => ({ id: String(i), name: '', format: '', word: '', words: [''] });
    const p = pageOf(tabs[0]);
    p.answer = { word: '', dicts: Array.from({ length: (p.made = SEATS) }, card), bases: [], parts: [] };
  }
  async function rest() {
    if (!loaded) {
      const start = first?.start ?? (await backend.start().catch(() => ({}) as Start));
      if (!first) begin(start);
      // What was known last time is enough to begin with.
      await scan({ quick: true });
      bring(start);
      // The popup leaves indexing to the app, unless there is nothing to show without it.
      if (popup && !dicts.some((d) => d.state === 'ready')) void index();
    }
    backend.onQuery((start) => {
      begin(start);
      bring(start);
      // Android has covered the window until the new word is there.
      if (popup || start.tab !== undefined) hide(true);
    });
    // The system goes through every file for that, so whatever the reader has come for is first.
    if (popup) return;
    setTimeout(() => later(() => void check().then(() => setTimeout(() => (settled = true), 8000))), 2500);
  }
  /** The window has shown itself. In a browser nothing hides it. */
  let seen = $state(!backend.shown);
  /** Without the articles of a word there would be nothing to see. */
  let awaited = $state(!!backend.first?.start.query);
  let patience = 0;
  function whole() {
    if (!seen) backend.shown?.();
    seen = true;
  }
  function hide(word: boolean) {
    awaited = word;
    seen = !backend.shown;
    // Some articles take long.
    clearTimeout(patience);
    patience = window.setTimeout(whole, 500);
  }
  function start() {
    land();
    void rest();
    hide(!!first?.start.query);
  }
  untrack(() => {
    if (!waits) return start();
    land();
    backend.onFirst!((now) => {
      const [stood] = pages;
      pages = [];
      first = now;
      start();
      if (stood && page) page.key = stood.key;
    });
  });
  // At once, or together with the articles that it was opened for, so that nothing appears bit by bit.
  $effect(() => {
    if (!seen && !waits && !lacking && (!awaited || !['home', 'word'].includes(screen.at))) untrack(whole);
  });
  $effect(() => {
    if (lacking) void read();
  });
  later(read);
  later(() => void learnNames().catch(() => {}));
  later(() => void $effect.root(() => {
    $effect(() => backend.popupFull(prefs.popupFull));
    $effect(() => {
      if (!waits && !popup) backend.follow(prefs.searchLow);
    });
    $effect(() => {
      // Android may take the page away from the app, and the next one goes on here.
      if (!waits && !popup) backend.reading(screen.at === 'word' ? now?.word ?? '' : '', tab);
    });
    $effect(() => {
      if (!waits) backend.volumeKeys(prefs.volumeKeys && (screen.at === 'word' || prefs.reader));
    });
    if (backend.cover) $effect(foresee);
  }));

  /** What the next start shows before there is a page, see cover.ts. */
  function foresee() {
    const { coverHome, coverWord } = more;
    if (waits || !coverHome || !coverWord) return;
    const plain = loaded && !overlay && !notice && (prefs.keyboard || !typing) && !wide && !muted.ids.length;
    const home = plain && (prefs.keyboard ? screen.at === 'search' && focused : screen.at === 'home') && !query && !popup;
    const word = plain && !typing && popup && reading && bars && !listing && !under.length && !now?.back?.length && !now?.next?.length && !focused && !selection;
    void [recent, tried, waiting, bare, width, JSON.stringify([prefs, painted, edges, language.code, tabs.map((x) => x.word), favorites.folders.map((f) => f.words)])];
    let done = false;
    const draw = () => {
      done = true;
      coverHome(recent, popup ? load('tabs', []) : tabs, bare, home && !opened.length ? painted.theme : undefined);
      coverWord(bare, (id) => !!act(id, true).off, word && !opened.length ? painted.theme : undefined);
    };
    const wait = setTimeout(draw, 700);
    // There may be no later.
    const leave = () => document.visibilityState === 'hidden' && !done && draw();
    document.addEventListener('visibilitychange', leave);
    return () => {
      clearTimeout(wait);
      document.removeEventListener('visibilitychange', leave);
    };
  }
</script>

<svelte:window {onpopstate} {ondrop} ondragover={(e) => e.preventDefault()} {onresize} {onkeydown}
  onstorage={(e) => {
    if (e.key === 'recent') recent = load('recent', []);
    else if (e.key === 'tried') tried = load('tried', 0);
  }} />

{#snippet item(word: string, small = '')}
  <button class={['word', { active: screen.at === 'word' && page?.word === word }]} onclick={(e) => open(word, e)}
    onauxclick={(e) => e.button === 1 && open(word, e)} oncontextmenu={(e) => open(word, e)}><span>{word}</span>{#if small}<small>{small}</small>{/if}</button>
{/snippet}
{#snippet words()}
  {#if query.trim()}
    {#each noted(query) as n (n.word)}{@render item(n.word, n.mine || t('noteText'))}{/each}
    {#if suggestions}
      {#if !suggestions.words.length}<p class="hint">{t('nothing')}</p>{:else if suggestions.similar}<p class="hint">{t('similar')}</p>{/if}
      {#each suggestions.words as s, i (s.word)}
        {#if s.inner && !suggestions.words[i - 1]?.inner}<p class="hint">{t('inPhrases')}</p>{/if}
        {@render item(s.word, s.dicts > 1 ? String(s.dicts) : '')}
      {/each}
      <button class="word deeper" onclick={inTexts}><Icon name="search" /><span>{t('textsFind', query.trim())}</span></button>
    {/if}
  {:else}
    <!-- Nothing here waits for the dictionaries, or it would jump in a moment after the start. -->
    {#if !popup && !bare && waiting}
      <div class="ideas"><button onclick={() => go({ at: 'review' })}><Icon name="note" />{t('reviewStart')}<small>{waiting}</small></button></div>
    {/if}
    {#if recent.length}
      <p class="hint"><span>{t('recent')}</span>{#if !popup}<button class="dice" aria-label={t('random')} title={t('random')} onclick={random}><Icon name="shuffle" /></button>{/if}<button onclick={clearHistory}>{t('clear')}</button></p>
      <Rows items={recent} id={(w) => w} row={item} />
    {:else if loaded && tried >= ENOUGH}
      <!-- cover.ts measures from here where the list begins. -->
      <div></div>
    {:else if loaded}
      <p class="start">{t(native ? 'startApp' : 'startWeb')}</p>
      {#if !popup}
        <div class="ideas first">
          {#if !helped}<button onclick={() => raise('help')}><Icon name="help" />{t('help')}</button>{/if}
          <button onclick={random}><Icon name="shuffle" />{t('random')}</button>
        </div>
      {/if}
    {/if}
  {/if}
{/snippet}
{#snippet counted()}
  <!-- Three figures would not fit into a square. Browsers smile there, too. -->
  <b class={['count', { two: tabs.length > 9 }]} dir="ltr">{tabs.length > 99 ? ':P' : tabs.length}</b>
{/snippet}
{#snippet picture(id: ButtonId, on?: boolean)}
  {#if id === 'tabs' && tabs.length}{@render counted()}{:else}<Icon name={id === 'star' && on ? 'starred' : id === 'words' && popup ? 'family' : buttons[id][0]} />{/if}
{/snippet}
{#snippet button(id: ButtonId, captions = prefs.captions)}
  {const a = $derived(act(id))}
  <button data-id={id} class={{ on: a.on, main: id === 'speak', star: id === 'star', any: id === 'prev' || id === 'next' }} aria-label={a.label ?? t(buttons[id][1])} aria-current={sections.includes(id) && a.on ? 'page' : undefined}
    aria-pressed={id === 'star' ? !!a.on : undefined} disabled={a.off} onclick={a.run} oncontextmenu={a.hold && ((e) => (e.preventDefault(), a.hold!()))}><i>{@render picture(id, a.on)}</i>{#if captions}<span data-cap={id === 'prev' || id === 'next' ? 'any' : ''}>{a.caption ?? t(buttons[id][2])}</span>{/if}</button>
{/snippet}
{#snippet groupName()}
  <button type="button" class={['group', { on: act('groups').on }]} aria-label={t('groups')} onclick={() => raise('groups')}><Icon name="books" /><span>{muted.only ? nameOf(muted.only) : group()?.name ?? t('groupEvery')}</span></button>
{/snippet}
{#snippet whose()}
  <button class="whose" aria-label={t('dictsHere')} onclick={() => raise('whose')}><span dir="auto">{nameOf(tied!.dict)}</span><Icon name="down" /></button>
{/snippet}
{#snippet leave()}
  {#if popup && !under.length}
    <button type="button" class="icon" aria-label={t('close')} onclick={() => backend.close()}><Icon name="close" /></button>
  {:else}
    <button type="button" class="icon" aria-label={t('back')} onclick={back}><Icon name="back" /></button>
  {/if}
{/snippet}

{#snippet field()}
  {#if head || overlay === 'find'}<header>
    {#if overlay === 'find'}
      <form onsubmit={(e) => { e.preventDefault(); seek(1); }} role="search">
        <button type="button" class="icon" aria-label={t('back')} onclick={lower}><Icon name="back" /></button>
        <input bind:this={finder} bind:value={wanted} onclick={guess} oninput={() => (hit = 0)} type="text" enterkeyhint="next" placeholder={t('findOnPage')}
          aria-label={t('findOnPage')} autocomplete="off" autocapitalize="off" spellcheck="false" />
        {#if finding}<output>{total ? `${hit + 1}/${total}` : '0'}</output>{/if}
        <button type="button" class="icon" aria-label={t('previous')} disabled={!total} onclick={() => seek(-1)}><Icon name="up" /></button>
        <button type="button" class="icon" aria-label={t('next')} disabled={!total} onclick={() => seek(1)}><Icon name="down" /></button>
      </form>
    {:else if head === 'title'}
      <div class="title">
        {@render leave()}<h1 dir="auto">{title}</h1>
        {#if screen.at === 'tabs'}<button class="icon" aria-label={`${t('setTabsList')}: ${t(prefs.tabsAll === 'list' ? 'tabsAsCards' : 'tabsAsList')}`} onclick={() => (prefs.tabsAll = prefs.tabsAll === 'list' ? 'cards' : 'list')}><Icon name={prefs.tabsAll === 'list' ? 'grid' : 'contents'} /></button>{/if}
        {#if screen.at === 'tabs' && tabs.length > 1}<button onclick={() => raise('close')}>{t('tabsClose')}</button>{/if}
      </div>
    {:else}
      <form class={{ busy: focused }} {onsubmit} role="search">
        {#if popup || screen.at !== 'home'}{@render leave()}
        {:else}<i class="lens"><Icon name="search" /></i>{/if}
        <input bind:this={input} bind:value={query} onclick={guess} {oninput} {onfocus} onblur={() => (focused = false)} type="text" inputmode="search" enterkeyhint="search"
          placeholder={t(screen.at === 'texts' ? 'texts' : 'search')} aria-label={t(screen.at === 'texts' ? 'texts' : 'search')} autocomplete="off" autocapitalize="off" spellcheck="false" />
        {#if screen.at === 'word'}
          {#each fitting('top') as id (id)}
            {#if id === 'groups'}{@render groupName()}
            {:else if reading || coming || id !== 'star'}
              {const a = $derived(act(id))}
              <button type="button" data-id={id} class={['icon', id, { on: a.on }]} aria-label={a.label ?? t(buttons[id][1])} aria-pressed={id === 'star' ? !!a.on : undefined} disabled={a.off} onclick={a.run} oncontextmenu={a.hold && ((e) => (e.preventDefault(), a.hold!()))}>{@render picture(id, a.on)}</button>
            {/if}
          {/each}
        {:else if choosable}{@render groupName()}{/if}
        {#if popup && screen.at === 'word'}
          <button type="button" class="icon" aria-label={t('openApp')} onclick={() => backend.openMain(query)}><Icon name="expand" /></button>
        {:else if screen.at === 'word' && (reading || coming) && !wide}
          <!-- A tap on the word selects it, so there is no need to clear it. -->
        {:else if query}
          <button type="button" class="icon" aria-label={t('clear')} onclick={clear}><Icon name="close" /></button>
        {:else}
          <button type="button" class="icon" aria-label={t('paste')} onclick={paste}><Icon name="paste" /></button>
        {/if}
        {#if counter && screen.at !== 'search'}
          <button type="button" class="icon" aria-label={count('tabsOpen', tabs.length)} onclick={showTabs}>{@render counted()}</button>
        {/if}
      </form>
    {/if}
  </header>{/if}
{/snippet}
{#snippet exactness()}
  {#if overlay === 'find'}
    <!-- The keyboard stays as it is. -->
    <div class="exactness">
      {#each ['findExact', 'findCase'] as const as key (key)}
        <button type="button" aria-pressed={prefs[key]} onmousedown={(e) => e.preventDefault()} onclick={() => { prefs[key] = !prefs[key]; hit = 0; }}>{t(key)}</button>
      {/each}
    </div>
  {/if}
{/snippet}
{#snippet tabStrip()}
  <TabStrip {tabs} tab={screen.at === 'word' ? tab : 0} {wide} low={stripAt === 'bottom'} onopen={(x) => openTab(x.id)} onclose={closeTab} onnew={newTab} />
{/snippet}
{#snippet dictIcons()}
  <DictStrip dicts={shown} current={page?.current ?? ''} {coming} {dark} low={iconsAt === 'bottom'} onopen={(id) => page?.view?.jump(id, true)} onmenu={(id) => { menuOf = id; raise('article'); }} />
{/snippet}
{#snippet kindsOf()}
  <!-- A choice for those who are searching; at home there is nothing to choose yet. -->
  {#if ['search', 'texts'].includes(screen.at) && !bare && !popup}
    <div class="kinds" role="tablist" aria-label={t('search')}>
      <button role="tab" aria-selected={screen.at !== 'texts'} onclick={inWords}>
        {#if screen.at !== 'texts'}<Icon name="check" />{/if}
        <span>{t('kindWords')}</span>
      </button>
      <button role="tab" aria-selected={screen.at === 'texts'} onclick={() => screen.at !== 'texts' && inTexts()}>
        {#if screen.at === 'texts'}<Icon name="check" />{/if}
        <span>{t('texts')}</span>
      </button>
    </div>
  {/if}
{/snippet}

<div class={['app', { wide, away: screen.at === 'word' && !bare && prefs.hideBars && !bars && !overlay, split: leafing && !wide, docked }]} style:--words={leafing && !wide ? `${panelWidth}px` : null}
  style:--above={`${above}px`} style:--below={`${below}px`}>
  {#if side}<Grip bind:side />{/if}
  <div class="top">
  <div class="fade"></div>
  <div class="bars" {@attach tall((h) => cover('above', h), at, strip, edges.top)}>
  {#if !low}{@render field()}{@render kindsOf()}{/if}
  {#if stripAt === 'top'}{@render tabStrip()}{/if}
  {#if iconsAt === 'top'}{@render dictIcons()}{/if}
  </div>
  </div>

  <div class="panes" {@attach sideways(swipe, () => onPage)}>
    {#if leafing || (moving && !popup)}
      <div class={['leaves', { still: !moving }]} style:width={`${edging ? sizing : panelWidth}px`} style:transition={gliding ? `transform ${pace}, opacity ${pace}` : null}
        style:transform={moving ? across((out - 1) * 32) : null} style:opacity={moving ? 0.3 + 0.7 * out : null}>
        <WordPanel dicts={leaves} bind:dict={panelDict} word={leafWord} names={leafNames} meant={!!leaningTo || !!now && now.word !== now.word.toLowerCase()} onname={(name) => (leaning = { of: now!.word, name })} {found} reached={page?.reached ?? ''} width={panelWidth} {sizing} {most} {lined} {dark} {below} onsize={resize} onopen={leafTo} onapart={(word, e, id) => { e.preventDefault(); aside(word, undefined, id, stays(id)); }} onfail={fail} />
      </div>
    {/if}
    {#if showList && !leafing}<nav class="list" bind:this={list} {onscroll}>{@render words()}</nav>{/if}
    <div class={['stage', { gone: showList && !wide, moving: moving && !popup }]} bind:this={stage} style:transform={moving && !popup ? across(edging ? sizing! : pulled!) : null} style:transition={gliding ? `transform ${pace}` : null}>
      {#each pages as p (p.key)}
        <Page page={p} active={p === page && screen.at === 'word'} {dark} {looks} tall={tallest} above={around.above} below={around.below} aside={panel && !wide ? panelWidth : 0} dim={p === page && moving ? 0.5 * Math.abs(out - (unrolled ? 1 : 0)) : 0} {led} swipes={p === page ? onPage : undefined} wordSwipe={p === page ? wordSwipe : 0} finding={p === page ? finding : ''} mark={p === page ? mark : undefined}
          onmessage={(m) => onmessage(p, m)} ontwice={() => { if (prefs.doubleTap && muted.only && p === page) void all(p.current); }} onmove={(by) => { if (by) bars = by < 0; if (now && p === page) [now.scroll, now.spot] = [p.scroll, p.spot]; }} onwhole={seen || (found && !found.dicts.length && !suggestions) ? undefined : whole} onopen={open}
          onall={() => { unmute(); choose(''); }} onnote={() => note(found?.word ?? p.word)}
          onmenu={(id) => { menuOf = id; raise('article'); }} similar={wide ? undefined : words} />
      {/each}
      {#if full || bare}
        <main bind:this={main} {onscroll}>
          {#if screen.at === 'settings' || screen.at === 'setting'}
            <Settings part={screen.at === 'setting' ? screen.part : undefined} {wide} onpart={(part) => go({ at: 'setting', part })}
              history={recent.length} onsave={saveHistory} onclear={clearHistory} onsay={say} onbars={() => go({ at: 'bars' })} onhelp={() => raise('help')} ondicts={() => { managed = ''; go({ at: 'dicts' }); }} ontexts={inTexts} />
          {:else if screen.at === 'tabs'}
            <TabCards {tabs} {tab} onseen={ahead} onopen={(x) => openTab(x.id)} onclose={closeTab} onnew={newTab} />
          {:else if screen.at === 'favorites'}
            <Favorites {dicts} onopen={open} onnote={note} onsay={say} />
          {:else if screen.at === 'progress'}
            <Progress {dicts} {dark} onopen={open} onreview={() => go({ at: 'review' })} onsay={say} />
          {:else if screen.at === 'review'}
            <Review {dicts} onopen={open} ondone={back} />
          {:else if screen.at === 'bars'}
            <BarsEdit />
          {:else if screen.at === 'reading'}
            <Reading text={screen.text} onopen={open} />
          {:else if screen.at === 'headwords'}
            {const { id, list } = $derived(screen)}
            {#each dicts.filter((d) => d.id === id) as d (d.id)}<Headwords dict={d} {list} {depth} onopen={(word, e) => open(word, e, d.id, true)} onsay={say} />{/each}
          {:else if screen.at === 'texts'}
            <Texts query={screen.query} {dicts} within={here} onopen={openHit} onbuild={makeTexts} ontry={(q) => { query = q; seekTexts(); }} />
          {:else}
            <Dicts bind:dicts bind:chosen={managed} {dark} {working} {busy} onadd={add} onrefresh={update} onfolders={() => refresh()} onindex={() => index(true)} onsay={say} oninfo={(d) => { about = d.id; raise('dict'); }} onuse={choose} />
          {/if}
        </main>
        {#if screen.at === 'favorites' && main && Ends}
          {#key favorites.active}<Ends box={main} raised={!!notice || !!working} onfar={leafFar} />{/key}
        {/if}
      {/if}
      {#if tied && RelatedWords}
        <div class={['tied', { gone: !listing && !moving, moving }]} bind:this={tiedBox} style:transform={moving ? across(pulled! - reach) : null} style:transition={gliding ? `transform ${pace}` : null}>
          {#key tied.dict + tied.word}
            <RelatedWords bind:this={tiedList} dict={tied.dict} word={tied.word} once half={!listing} bases={tied.bases} corner={shown.length > 1 ? whose : undefined} onopen={pickTied} onapart={(word, e) => { e.preventDefault(); pickTied(word); }} onfail={fail} />
          {/key}
        </div>
      {/if}
    </div>
  </div>

  {#if prefs.arrows && !typing && !bare && screen.at !== 'bars' && (prefs.arrows === 'pages' || (screen.at === 'word' && !listing))}
    {const by = $derived(prefs.arrows)}
    <SideArrows {by} off={by === 'dicts' && !reading} onturn={(n) => (by === 'dicts' ? page?.view?.turn(n) : leaf(n))} onfar={(n) => (by === 'dicts' ? page?.view?.far(n) : leafFar(n))} />
  {/if}
  {#if selection && screen.at === 'word' && !overlay}
    <div class="pick">
      <button onclick={(e) => open(selection, e)}><Icon name="search" /><span>{t('find', selection)}</span></button>
      {#if !popup}<button class="aside" aria-label={t('findAside')} onclick={() => { const word = selection; release(); open(word, true); }}><Icon name="plus" /></button>{/if}
    </div>
  {/if}
  {#if notice}
    <p class="notice" role="status">{notice.text}{#if notice.action}<button onclick={() => { const run = notice!.action!.run; notice = undefined; run(); }}>{notice.action.label}</button>{/if}</p>
  {/if}
  {#if working && screen.at !== 'dicts'}
    <button class="notice" onclick={() => section('dicts')}>{t('indexing')} {dicts.find((d) => d.id === working.split(',', 1)[0])?.name}</button>
  {/if}

  {#if edges.buttons}<div class="fade buttons"></div>{/if}
  {#if prefs.reader && footed}<div class="fade paper"></div>{/if}
  <div class={['foot', { alone: !footed }]} {@attach tall((h) => footed && cover('below', h), at, stripAt, iconsAt, edges.bottom)}>
    {#if peek && TabPeek}{#key peeks}<TabPeek {tabs} {tab} swipe={peek} article={stage} onrest={sum} onpick={(x) => openTab(x.id)} ondone={() => (peek = undefined)} />{/key}{/if}
    <div class={{ dock: docked }} bind:this={dock} style:transform={shift ? `translateY(${-shift}px)` : null}
      onfocusin={guess} onfocusout={fallBack}>
      {#if iconsAt === 'bottom'}{@render dictIcons()}{/if}
      {#if stripAt === 'bottom'}{@render tabStrip()}{/if}
      {#if low}{@render exactness()}{@render kindsOf()}{@render field()}{/if}
      {#if footed}
        {#if screen.at === 'word'}
          <footer {@attach fitted} {@attach sideways((s) => (barPulls ? swipe(s) : passTabs(s)), () => (barPulls ? swipes : tabSwipes))} class={['tools', { bold: !prefs.captions }]}>{#each fitting('bottom') as id (id)}{@render button(id)}{/each}</footer>
        {:else}
          <footer {@attach fitted} class={['sections', { bold: !prefs.captions }]}>{#each bar('main') as id (id)}{@render button(id)}{/each}</footer>
        {/if}
      {/if}
    </div>
  </div>

  {#if overlay === 'menu'}
    <Sheet onclose={lower}>
      {#if screen.at === 'word'}<div class="quick">
        <button class="icon" aria-label={t('theme')} onclick={flip}><Icon name="theme" /></button>
        <button class="icon" aria-label={t('smaller')} disabled={prefs.scale <= 50} onclick={() => sizeAll(() => prefs.scale - 10)}><Icon name="smaller" /></button>
        <output>{prefs.scale}%</output>
        <button class="icon" aria-label={t('bigger')} disabled={prefs.scale >= 300} onclick={() => sizeAll(() => prefs.scale + 10)}><Icon name="bigger" /></button>
      </div>{/if}
      {#each spare as id (id)}
        {const a = $derived(act(id))}
        <button class="item" onclick={() => { lower(); a.run(); }}>{@render picture(id)}{a.label ?? t(buttons[id][1])}</button>
      {/each}
      {#if !popup}
        <button class="item" onclick={() => go({ at: 'bars' })}><Icon name="gear" />{t('bars')}</button>
        <button class="item" onclick={() => (overlay = 'help')}><Icon name="help" />{t('help')}</button>
        {#if screen.at === 'word'}<div {@attach fitted} class="sections">{#each [...sections, 'review'] as ButtonId[] as id (id)}{@render button(id, true)}{/each}</div>{/if}
      {/if}
    </Sheet>
  {:else if overlay === 'help'}
    <Sheet title={t('help')} onclose={lower}><Help onclose={helpDone} /></Sheet>
  {:else if overlay === 'article' && article}
    <Sheet title={article.name} onclose={lower}>
      <ArticleMenu {article} voice={!!page?.voices[article.id]} several={shown.length > 1}
        oncopy={() => send([article!], false)} onshare={() => send([article!], true)}
        onplay={() => { const id = article!.id; lower(); void play(id, page!.voices[id]).catch((e) => say(whySilent(e), undefined, 6000)); }}
        onpictures={(urls) => illustrate(article!.id, article!.words.join('\n'), urls)}
        ononly={() => only(article!.id)} onmute={() => mute(article!.id)}
        onabout={() => { about = article!.id; raise('dict'); }} />
    </Sheet>
  {:else if overlay === 'copy' || overlay === 'share'}
    <Sheet title={t(overlay === 'copy' ? 'copyWhich' : 'shareWhich')} onclose={lower}>
      <ArticlePick {articles} current={page?.current ?? ''} {dark} onpick={(list) => send(list, overlay === 'share')} />
    </Sheet>
  {:else if overlay === 'close'}
    <Sheet title={t('tabsCloseWhich')} onclose={lower}><CloseTabs {tabs} {tab} onclose={closeTabs} /></Sheet>
  {:else if overlay === 'groups'}
    <Sheet title={t('groups')} onclose={lower}><GroupPick {dicts} onchoose={choose} onmanage={() => { managed = prefs.group; go({ at: 'dicts' }); }} /></Sheet>
  {:else if overlay === 'note'}
    <Sheet title={noting} onclose={lower}><NoteEdit word={noting} onclose={lower} /></Sheet>
  {:else if overlay === 'folders'}
    <Sheet title={t('folderOther')} onclose={lower}>
      {#each favorites.folders as f (f.id)}
        <button class={['item', { active: f.words.includes(found?.word ?? query) }]} onclick={() => { const w = found?.word ?? query; drop(w); keep(w, f.id); favorites.active = f.id; lower(); }}><Icon name="folder" />{f.name}</button>
      {/each}
    </Sheet>
  {:else if overlay === 'dict' && chosen}
    <Sheet title={chosen.name} onclose={lower}>
      <DictInfo dict={chosen} onchange={described} onreindex={() => reindex(chosen!)} onremove={() => remove(chosen!)}
        onwords={() => go({ at: 'headwords', id: chosen!.id, list: new WordList() })}
        onsay={say} />
    </Sheet>
  {:else if overlay === 'whose'}
    <Sheet title={t('dictsHere')} onclose={lower}>
      {#each shown as d (d.id)}
        <div class="jump">
          <button class={['item', { active: d.id === tied?.dict }]} onclick={() => unroll(d.id)}><DictIcon id={d.id} name={d.name} {dark} size={24} /><span>{d.name}</span></button>
        </div>
      {/each}
    </Sheet>
  {:else if overlay === 'toc'}
    <Sheet title={t('dictsHere')} onclose={lower}>
      {#each shown as d (d.id)}
        <div class="jump">
          <button class={['item', { active: d.id === page?.current }]} onclick={() => { lower(); page?.view?.jump(d.id, true); }}><DictIcon id={d.id} name={d.name} {dark} size={24} /><span>{d.name}</span></button>
          {#if shown.length > 1}
            <button class="icon" aria-label={t('muteOthers', d.name)} onclick={() => only(d.id)}><Icon name="only" /></button>
            <button class="icon" aria-label={t('mute', d.name)} onclick={() => mute(d.id)}><Icon name="hide" /></button>
          {/if}
        </div>
      {/each}
      {#if muted.ids.length}
        <button class="item" onclick={() => all(page?.current)}><Icon name="show" />{t('unmute')}</button>
      {/if}
    </Sheet>
  {/if}
  {#if film.data && Film}
    {#key film.data}<Film data={film.data} onclose={() => (film.data = undefined)} onfail={() => say(t('noSound'))} />{/key}
  {/if}
</div>

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
    position: relative;
  }
  header {
    padding: 8px 12px 6px;
  }
  form {
    display: flex;
    align-items: center;
    height: 52px;
    border-radius: 26px;
    background: var(--m3-surface-high);
    box-shadow: var(--bar-shadow);
    color: var(--dim);
    transition: background-color 0.22s ease, box-shadow 0.18s ease;
  }
  form.busy {
    box-shadow: 0 0 0 2px var(--m3-primary);
  }
  .kinds {
    display: flex;
    margin: 4px 12px 6px;
    height: 38px;
    border-radius: 19px;
    border: 1px solid var(--m3-outline-variant);
    background: var(--bg);
    overflow: hidden;
  }
  .kinds button {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 12px;
    color: var(--dim);
    font-size: 14px;
    font-weight: 500;
    transition: background-color 0.2s ease, color 0.2s ease;
  }
  .kinds button + button {
    border-left: 1px solid var(--m3-outline-variant);
  }
  .kinds button span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kinds :global(svg) {
    width: 16px;
    height: 16px;
  }
  .kinds [aria-selected='true'] {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .wide .kinds {
    width: 420px;
  }
  .exactness {
    display: flex;
    height: 44px;
    padding: 4px 8px;
  }
  .exactness button {
    min-width: 0;
    height: 36px;
    margin: 0 4px;
    padding: 0 14px;
    border: 1px solid var(--m3-outline-variant);
    border-radius: 12px;
    background: var(--m3-surface-high);
    color: var(--m3-on-surface-variant);
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .exactness [aria-pressed='true'] {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
  }
  :global(.reader) .exactness [aria-pressed='true'] {
    background: var(--accent);
    color: var(--on-accent);
  }
  .dock .exactness {
    padding: 0 2px 8px;
  }
  /* It takes the place of the tabs, where they are, so that nothing moves when it comes. */
  .exactness + :global(.strip) {
    margin-top: -44px;
    visibility: hidden;
  }
  .lens {
    padding: 0 0 0 16px;
  }
  form .icon,
  .lens {
    color: var(--dim);
  }
  output {
    color: var(--dim);
    font-size: 14px;
    white-space: nowrap;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 8px 0 12px;
    border: 0;
    outline: 0 !important;
    box-shadow: none !important;
    background: none;
    color: var(--fg);
    font: inherit;
    font-size: 18px;
  }
  input::placeholder {
    color: var(--dim);
  }
  .group {
    flex: none;
    display: flex;
    align-items: center;
    max-width: 124px;
    height: 32px;
    padding: 0 11px 0 8px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--fg);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
  }
  .group :global(svg) {
    width: 16px;
    height: 16px;
    margin-right: 5px;
  }
  .group span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .group.on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  form .icon {
    width: 44px;
  }
  /* As far from the round end as the picture at the other one. */
  form .icon:last-child {
    width: 50px;
    padding-right: 6px;
  }
  form .icon.on {
    color: var(--accent);
  }
  .title {
    display: flex;
    align-items: center;
    height: 48px;
  }
  h1 {
    flex: 1;
    min-width: 0;
    margin: 0 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 20px;
  }
  .title > button:last-child:not(.icon) {
    height: 44px;
    padding: 0 12px;
    color: var(--accent);
    font-weight: 600;
  }
  .panes {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    /* Articles beside the words reach over the edge of the screen, though nothing is seen there. */
    overflow: hidden;
    overflow: clip;
  }
  .stage {
    position: relative;
    flex: 1;
    min-width: 0;
    background: var(--bg);
  }
  /* The article lies over the words and moves away from them, and they come a little closer. */
  .leaves {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    background: var(--bg);
  }
  /* The letters beside the handle are seen over the article. */
  .leaves.still {
    z-index: 1;
  }
  .split .stage {
    left: var(--words);
  }
  /* All of the way is in `transform`, which costs nothing. */
  .split .stage.moving {
    left: 0;
  }
  .stage.moving {
    will-change: transform;
  }
  /* Where the system shows no movement the list is there at once, and only text fades. */
  @media (prefers-reduced-motion) {
    .stage,
    .leaves,
    .tied {
      transition: none !important;
    }
  }
  /* Its edge, seen only on the way. */
  .stage::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: -18px;
    width: 18px;
    background: linear-gradient(to left, rgba(0, 0, 0, 0.16), rgba(0, 0, 0, 0.05) 40%, transparent);
    opacity: 0;
    transition: opacity 0.2s;
    pointer-events: none;
  }
  .stage.moving::before {
    opacity: 1;
  }
  .leaves {
    padding-top: var(--above);
    transition: padding-top 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  /* The name of the dictionary takes the place of the bars. */
  .away .leaves {
    padding-top: var(--edge-top);
  }
  .wide .leaves {
    position: relative;
    flex: none;
    border-right: 1px solid var(--line);
  }
  /* The list covers it: pages keep their size for the time they come back. */
  .stage.gone {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
    visibility: hidden;
  }
  /* Over the article, as wide as the window. */
  .tied {
    --head: 0px;
    --letters: 16px;
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 1;
    border-top: var(--above) solid var(--bg);
    background: var(--bg);
  }
  .tied.gone {
    visibility: hidden;
  }
  .tied.moving {
    will-change: transform;
    box-shadow: 0 0 18px rgba(0, 0, 0, 0.2);
  }
  /* In the line of the first name, so that it takes no room from the words. */
  .whose {
    position: absolute;
    top: 0;
    right: 8px;
    z-index: 1;
    display: flex;
    align-items: center;
    max-width: 55%;
    height: 34px;
    padding: 0 4px 0 8px;
    border-radius: 12px;
    color: var(--dim);
    font-size: 13px;
  }
  .whose:active {
    background: var(--soft);
  }
  .whose span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .whose :global(svg) {
    flex: none;
    width: 16px;
    height: 16px;
    margin-left: 2px;
  }
  main,
  .list {
    padding: calc(var(--above) + 8px) 0 calc(var(--below) + 6px);
    scroll-padding: calc(var(--above) + 8px) 0 calc(var(--below) + 6px);
    overflow-y: auto;
    overscroll-behavior: contain;
    background: var(--bg);
  }
  main {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
  }
  .list {
    position: relative;
    z-index: 1;
    flex: 1;
    min-width: 0;
  }
  .word {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 46px;
    padding: 6px 18px;
    text-align: left;
    font-size: 16px;
  }
  .word:active,
  .word.active {
    background: var(--soft);
  }
  .word span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .deeper {
    color: var(--accent);
  }
  .deeper span {
    margin-left: 12px;
    font-size: 15px;
  }
  .word small {
    color: var(--dim);
    font-size: 13px;
    margin-left: 12px;
  }
  .hint {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0;
    padding: 12px 18px 6px;
    color: var(--dim);
    font-size: 13px;
    font-weight: 500;
  }
  .hint button {
    color: var(--accent);
    font-weight: 600;
    padding: 10px;
    margin: -10px;
  }
  .hint > span {
    flex: 1;
  }
  .hint .dice {
    display: flex;
    margin-right: 14px;
  }
  .dice :global(svg) {
    width: 20px;
    height: 20px;
  }
  .start {
    margin: 30vh auto 0;
    padding: 0 40px;
    max-width: 360px;
    text-align: center;
    line-height: 1.5;
    color: var(--dim);
  }
  .jump {
    display: flex;
    align-items: center;
    padding-right: 8px;
  }
  .jump .item {
    flex: 1;
    min-width: 0;
  }
  .jump .icon {
    width: 44px;
    color: var(--dim);
  }
  .foot {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 3;
    /* What is between the bars can be touched. */
    pointer-events: none;
  }
  footer,
  .dock {
    pointer-events: auto;
  }
  /* One block: the dictionaries, the tabs or what is searched in, the field, and the buttons in the place that they always have. */
  .dock {
    margin: 4px 12px calc(10px + var(--edge-bottom));
    padding-top: 6px;
    border-radius: 28px;
    background: var(--m3-surface-high);
    box-shadow: var(--bar-shadow);
  }
  /* The keyboard covers what is left for the bar of the system. */
  .alone .dock {
    margin-bottom: calc(6px + var(--edge-bottom));
    padding-bottom: 6px;
  }
  .dock header {
    padding: 0 6px;
  }
  .dock form {
    height: 48px;
    background: var(--bg);
    box-shadow: none;
  }
  .dock form.busy {
    box-shadow: 0 0 0 2px var(--m3-primary);
  }
  .dock .kinds {
    margin: 0 6px 6px;
  }
  /* Floating pill bottom navigation bar in APKUpdater Material 3 Expressive style */
  footer {
    display: flex;
    align-items: center;
    margin: 4px 12px calc(10px + var(--edge-bottom));
    padding: 4px 6px;
    min-height: 64px;
    border-radius: 28px;
    background: var(--m3-surface-high);
    box-shadow: var(--bar-shadow);
  }
  footer.bold {
    min-height: 56px;
  }
  footer button,
  .sections button {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 54px;
    color: var(--dim);
    transition: color 0.18s ease;
  }
  .tools button {
    color: var(--fg);
  }
  footer i,
  .sections i {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 56px;
    max-width: 100%;
    height: 30px;
    border-radius: 15px;
    transition: background-color 0.2s ease, color 0.2s ease, transform 0.14s ease;
  }
  .bold i {
    height: 40px;
    border-radius: 20px;
  }
  footer button:active:not(:disabled) i {
    background: var(--m3-surface-highest);
    transform: scale(0.95);
  }
  .tools .main i {
    width: 58px;
    background: var(--m3-primary);
    color: var(--m3-on-primary);
  }
  .tools .main:active:not(:disabled) i {
    background: var(--m3-primary);
    opacity: 0.85;
  }
  footer span,
  .sections span {
    /* Neighbours do not run into one another. */
    max-width: calc(100% - 4px);
    margin-top: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: inherit;
    line-height: 1.25;
    font-weight: 500;
  }
  /* Every button is as wide as its caption needs, and what is left is shared. */
  .dock footer {
    margin: 0;
    background: none;
    box-shadow: none;
  }
  .snug button {
    flex: 1 1 auto;
    padding: 0 3px;
  }
  .snug .any {
    flex-basis: 40px;
    width: 40px;
  }
  .snug button i {
    width: 36px;
  }
  .snug span {
    max-width: 100%;
  }
  .tools .on:not(.main) {
    color: var(--m3-primary);
  }
  .sections .on {
    color: var(--fg);
  }
  .sections .on span {
    font-weight: 600;
  }
  .sections .on i {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
  }
  /* Greys are hard to tell apart on electronic ink. */
  :global(.reader) .sections .on i {
    background: var(--accent);
    color: var(--on-accent);
  }
  div.sections {
    display: flex;
    margin-top: 8px;
    padding: 10px 6px 0;
    border-top: 1px solid var(--line);
  }
  /* APKUpdater SourceActionChip style: outlined 12px rounded chips */
  .ideas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 6px 12px 4px;
  }
  .ideas.first {
    justify-content: center;
    margin-top: 18px;
  }
  .ideas button {
    display: inline-flex;
    align-items: center;
    height: 36px;
    padding: 0 13px 0 11px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
    transition: background-color 0.16s ease, border-color 0.16s ease;
  }
  .ideas button:active {
    background: var(--m3-surface-high);
  }
  .ideas :global(svg) {
    width: 17px;
    height: 17px;
    margin-right: 7px;
    color: inherit;
  }
  .ideas small {
    margin-left: 6px;
    color: var(--dim);
    font-weight: 500;
  }
  .quick {
    display: flex;
    align-items: center;
    justify-content: space-around;
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--line);
    margin-bottom: 8px;
  }
  .item {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 48px;
    padding: 8px 24px;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .item > :global(svg),
  .item > .count {
    margin-right: 18px;
  }
  .jump .item > span {
    flex: 1;
    min-width: 0;
    margin-left: 14px;
  }
  .item:active {
    background: var(--soft);
  }
  .item.active {
    color: var(--accent);
    font-weight: 600;
  }
  .pick,
  .notice {
    position: absolute;
    left: 50%;
    bottom: calc(88px + var(--edge-bottom));
    transform: translateX(-50%);
    max-width: calc(100% - 32px);
    margin: 0;
    z-index: 4;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28);
  }
  .pick {
    display: flex;
    border-radius: 24px;
    background: var(--m3-primary);
    color: var(--m3-on-primary);
    font-weight: 600;
    white-space: nowrap;
  }
  .pick button {
    display: flex;
    align-items: center;
    min-width: 0;
    height: 48px;
    padding: 0 20px 0 16px;
  }
  .pick button:active {
    opacity: 0.7;
  }
  .pick span {
    margin-left: 8px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pick .aside {
    flex: none;
    padding: 0 16px 0 12px;
    box-shadow: inset 1px 0 0 rgba(128, 128, 128, 0.35);
  }
  .app.docked .pick,
  .app.docked .notice {
    bottom: calc(var(--below) + 10px);
  }
  .notice {
    padding: 12px 20px;
    border-radius: 16px;
    background: var(--m3-inverse-surface);
    color: var(--m3-inverse-on-surface);
    font-size: 14px;
    width: max-content;
  }
  .notice button {
    margin: -12px -12px -12px 8px;
    padding: 12px;
    color: var(--m3-inverse-primary);
    font-weight: 700;
    text-decoration: none;
  }
  .wide .list {
    flex: 0 0 300px;
    border-right: 1px solid var(--line);
  }
  .wide main > :global(*) {
    max-width: 860px;
    margin-left: auto;
    margin-right: auto;
  }
  .wide footer {
    width: fit-content;
    min-width: 440px;
    max-width: calc(100% - 24px);
    margin-left: auto;
    margin-right: auto;
    justify-content: center;
  }
  .wide footer button {
    flex: 0 1 110px;
  }
  .wide header {
    max-width: 640px;
    width: 100%;
  }

  /* Pages go on behind the bars, those of the system too, and melt into the background under the
     clock. They have as much room at both ends as the bars take, see `tall`. */
  .top {
    position: relative;
    flex: none;
    height: 0;
    z-index: 3;
  }
  .bars {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    z-index: 3;
    padding-top: var(--edge-top);
    /* What is between the bars can be touched. */
    pointer-events: none;
  }
  .bars > :global(*) > :global(*) {
    pointer-events: auto;
  }
  .bars,
  .foot,
  .fade {
    transition: transform 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  /* Two gradients one over the other, so that neither end is seen as a line. */
  .fade {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    z-index: 2;
    height: calc(var(--above) + 12px);
    pointer-events: none;
    background: linear-gradient(var(--bg) calc(100% - 36px), transparent), linear-gradient(var(--bg) calc(100% - 36px), transparent);
  }
  /* Only under buttons of the system: the line for gestures needs nothing behind it. */
  .fade.buttons {
    top: auto;
    bottom: 0;
    height: calc(var(--edge-bottom) + 12px);
    background: linear-gradient(transparent, var(--bg)), linear-gradient(transparent, var(--bg) 60%);
  }
  /* Greys of electronic ink are pale and leave traces. */
  :global(.reader) .fade {
    height: var(--above);
    background: var(--bg);
  }
  :global(.reader) .fade.buttons {
    height: var(--edge-bottom);
  }
  .fade.paper {
    top: auto;
    bottom: 0;
    height: var(--below);
  }
  .away .bars {
    transform: translateY(-100%);
  }
  .away .foot {
    transform: translateY(calc(100% + 28px));
  }
  /* What stays is for the clock. */
  .away .top .fade {
    transform: translateY(calc(var(--edge-top) + 20px - 100%));
  }
  .away .paper {
    transform: translateY(100%);
  }
</style>
