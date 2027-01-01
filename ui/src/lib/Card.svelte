<script lang="ts" module>
  /**
   * A frame that is there before its article. To make one takes the main thread of Android, which is
   * busy when a window opens. This one reads what all pages begin with, and then it is as if the
   * rest of its page was slow to come.
   */
  const BLANK = `<!doctype html><script>onmessage = function (e) {
    if (e.source !== parent) return;
    if (e.data.type === 'there') parent.postMessage({ type: 'here' }, '*');
    if (e.data.type !== 'begin') return;
    document.open();
    document.write(e.data.html);
  };
  parent.postMessage({ type: 'blank' }, '*')<\/script>`;
</script>

<script lang="ts">
  // One dictionary's articles for a word, in a frame of its own.
  import { backend, native } from './backend';
  import { untrack } from 'svelte';
  import DictIcon from './DictIcon.svelte';
  import { problem, t } from './i18n';
  import Icon from './Icon.svelte';
  import { idle } from './later';
  import type { Look } from './settings.svelte.ts';
  import { autoPictures, onPictures, trusted, type Progress } from './pictures';
  import { prefs } from './settings.svelte.ts';
  import { play, playFar, whySilent } from './sound';
  import type { Rules, Swipe } from './swipe';

  export type FrameMessage =
    | { type: 'lookup'; word: string; place?: string; apart?: boolean; /** The dictionary it comes from. */ from: string }
    | { type: 'open'; url: string }
    | { type: 'pictures'; id: string; word: string; urls: string[] }
    | { type: 'select'; text: string; clear: () => void }
    | { type: 'scroll'; top: number; center?: boolean }
    /** Two fingers have changed the size of its text, in percent. */
    | { type: 'scale'; id: string; value: number }
    | { type: 'touch' }
    /** Two taps on an empty place. */
    | { type: 'twice'; id: string }
    /** A finger goes sideways, so far from where it came down. */
    | ({ type: 'swipe'; id: string } & Swipe)
    | { type: 'found'; id: string; count: number }
    | { type: 'voice'; id: string; name: string };

  let { id, name, word, place, dark, look, scale: common, zoom = 100, colored, wait, eager, finding, mark, active, unseen, swipes, wordSwipe, width, open = $bindable(), onmessage, onsize, onready, onmenu }: {
    id: string;
    name: string;
    /** Several are on lines of their own. */
    word: string;
    /** The part of the article to show, if the reader has not been there yet. */
    place: () => { place: string; word: string } | undefined;
    dark: boolean;
    look: Omit<Look, 'scale'>;
    scale: number;
    /** Size of its text in percent of the common one. */
    zoom?: number;
    /** A colour of its own for the heading. */
    colored: boolean;
    /** It is not its turn yet. */
    wait: boolean;
    eager: boolean;
    /** Text to find in the article. */
    finding: string;
    /** The match to go to, or -1. */
    mark: number;
    /** The page is on the screen. */
    active: boolean;
    /** Something hides the page until its articles have come. */
    unseen: boolean;
    /** Which swipes over the article mean something to the app. */
    swipes?: Rules;
    /** Which way a finger goes from a word to open it in a new tab; 0 for no such swipe. */
    wordSwipe: 1 | -1 | 0;
    /** In pixels, while it must not take that of the page. */
    width?: number;
    open: boolean;
    onmessage: (m: FrameMessage) => void;
    /** `line` is where the line that is held has come to. */
    onsize: (line?: number) => void;
    /** The article is there, and its height is known. */
    onready: () => void;
    onmenu: () => void;
  } = $props();

  let scale = $derived(Math.min(500, Math.max(25, Math.round((common * zoom) / 100))));

  let card: HTMLElement;
  let frame = $state<HTMLIFrameElement>();
  let near = $state(false);
  let html = $state('');
  let src = $state('');
  /** The article for a frame that was there before it, without the beginning. */
  let late = '';
  /** Its pictures have addresses. */
  let served = true;
  /** Stays in memory once it was opened. */
  let loaded = $state(false);
  let error = $state('');
  let height = $state(0);
  /** How many times the article came. A frame that is moved on the page loads it once more and has to be told everything anew. */
  let ready = $state(0);
  /** The beginning of a long article is there, and the rest is still being read. */
  let begun = $state(false);
  /** The article has told of itself, and the frame has not been loaded since. */
  let came = false;
  /** It came while nobody saw it, and is there at once. */
  let sudden = $state(false);
  /** Loads the article once more. */
  let again = $state(0);
  /** How many times in a row it was left as soon as it came. */
  let gone = 0;
  /** When the article that is there has answered. */
  let answered = 0;
  /** The core has sent a message instead of an article. */
  let failed = false;

  $effect(() => {
    if (wait) return;
    if (eager) near = true;
    if (near) return;
    // Far cards wait: a word may be in twenty dictionaries. The next ones are read when there is
    // nothing else to do, before somebody scrolls to them.
    let close = false;
    const come = () => void (near ||= close);
    const seen = new IntersectionObserver((e) => {
      close = e[e.length - 1].isIntersecting;
      if (close) unseen ? come() : idle(come);
    }, { root: card.parentElement, rootMargin: '600px' });
    seen.observe(card);
    return () => seen.disconnect();
  });

  $effect(() => {
    if (open) loaded = true;
  });
  /** As text, so that an equal answer from a new lookup does not load the article again. */
  let asked = $derived(JSON.stringify({ id, word, look }));
  $effect(() => {
    if (!near || !loaded) return;
    const { id, word, look } = JSON.parse(asked);
    let stale = false;
    ready = 0;
    begun = false;
    error = '';
    gone = 0;
    failed = false;
    // There is no article yet.
    if (!word) return void ([src, html] = ['', BLANK]);
    const how = { ...look, scale: untrack(() => scale) };
    late = '';
    served = true;
    const made = backend.made?.(id, word, how);
    // When the frame is not ready yet, it will ask.
    if (made && untrack(() => html) === BLANK) return send({ type: 'rest', html: (late = made) });
    if (made) return void ([src, html] = ['', backend.blank + made]);
    const page = backend.page?.(id, word, how);
    // Long styles and scripts of the reader do not fit into an address.
    if (page && page.length < 60000) return void ([src, html] = [page, '']);
    served = false;
    backend.call('article', { id, word, look: how }).then(
      (a) => !stale && ([src, html] = ['', a.html]),
      (e) => !stale && (error = problem(e)),
    );
    return () => (stale = true);
  });

  function send(m: object) {
    frame?.contentWindow?.postMessage(m, '*');
  }
  $effect(() => {
    // In the app the window itself follows two fingers.
    if (ready) send({ type: 'scale', value: scale, pinch: !native && !!prefs.pinch });
  });
  // Its own edge is a little farther from that of the screen, see the margin of the card.
  let ruled = $derived(JSON.stringify({ type: 'swipes', rules: swipes ? { ...swipes, zone: swipes.zone && swipes.zone - 12 } : null }));
  $effect(() => {
    if (ready) send(JSON.parse(ruled));
  });
  $effect(() => {
    if (ready) send({ type: 'twice', on: prefs.doubleTap });
  });
  $effect(() => {
    if (ready) send({ type: 'wordSwipe', way: wordSwipe, phrases: prefs.swipePhrase });
  });
  let searched = '';
  $effect(() => {
    if (!open) return void (searched && onmessage({ type: 'found', id, count: 0 }));
    if (ready && (finding || searched)) send({ type: 'find', text: (searched = finding), exact: prefs.findExact, cased: prefs.findCase });
  });
  $effect(() => {
    // Again after every new search: the frame forgets the current match.
    if (ready && finding) send({ type: 'mark', index: mark });
  });
  $effect(() => {
    const to = ready && place();
    if (to) send({ type: 'place', ...to });
  });

  // Pictures from the internet appear one by one, without loading the article again.
  let loading = $state<Progress>();
  $effect(() => {
    if (!ready) return;
    const { look } = JSON.parse(asked);
    return onPictures(id, word, {
      picture: (url, state) => {
        if (state !== 'here') return send({ type: 'picture', url, state, still: prefs.reader });
        void backend.call('picture_address', { url, look, served }).then(
          (address) => address && send({ type: 'picture', url, address: served ? new URL(address, backend.fontBase).href : address }),
          () => {},
        );
      },
      progress: (p) => (loading = p),
    });
  });
  /** The place of a picture was touched. */
  async function wanted() {
    const urls = await backend.call('pictures', { id, word }).catch(() => []);
    if (!urls.length) return;
    // Which sites are not the usual ones the menu tells.
    if (urls.every(trusted)) onmessage({ type: 'pictures', id, word, urls });
    else onmenu();
  }
  $effect(() => {
    if (!prefs.wikiPictures || !ready || !active || !open) return;
    return autoPictures(id, word);
  });
  let hue = $derived(parseInt(id.slice(0, 6), 16) % 360);

  // A script may take the frame to an address that is not an article, and the browser
  // shows an error there. Only an article answers; without it the article comes back.
  let asking = 0;
  /** How often it is waited for a tenth of a second. */
  let steps = 0;
  const PATIENT = 50;
  function onload() {
    if (answered && Date.now() - answered > 3000) gone = 0;
    answered = 0;
    send({ type: 'there' });
    clearTimeout(asking);
    asking = 0;
    if (failed) return;
    // A large article keeps the browser busy for seconds, and its answer stands behind a clock that has
    // run out meanwhile. So the time is taken in small steps: a long wait is one of them, and the answer
    // gets its turn before the next.
    // Where frames have a process of their own, only patience helps: what has just told of itself is an
    // article that is busy.
    steps = came ? PATIENT : 10;
    came = false;
    const step = () => {
      if (steps--) return void (asking = window.setTimeout(step, 100));
      asking = ready = 0;
      begun = false;
      if (++gone < 3) again++;
      else error = t('jsLeaves');
    };
    step();
  }
  $effect(() => () => clearTimeout(asking));

  let turn = 0;
  const waiting = new Map<number, (line?: number) => void>();
  /** Asks the frame, but does not wait for ever: a script of the dictionary may keep it busy. */
  function ask(m: object) {
    if (!ready || !open) return Promise.resolve(undefined);
    const mine = ++turn;
    send({ ...m, turn: mine });
    return new Promise<number | undefined>((done) => {
      waiting.set(mine, done);
      setTimeout(() => waiting.delete(mine) && done(undefined), 300);
    });
  }
  /** Remembers the line at this height of the article. Gives its top. */
  export const hold = (y: number) => ask({ type: 'hold', y });
  /** Finds out how high the article is now, on the screen or not, and where its line is. */
  export const measure = () => ask({ type: 'measure' });

  /** An article that was never opened waits until it is near the screen again. */
  export const rest = () => void (loaded || (near = false));

  /** Whether the reader has just touched this very article: a script could send what it has read to a site. */
  const touched = () => document.activeElement === frame && navigator.userActivation?.isActive !== false;

  function receive(e: MessageEvent) {
    if (!frame || e.source !== frame.contentWindow) return;
    const m = e.data;
    // Scripts of dictionaries and of the reader can send anything.
    if (!m || typeof m !== 'object') return;
    if (m.type === 'size') {
      if (!(m.height > 0)) return;
      height = m.height;
      const line = typeof m.line === 'number' ? m.line : undefined;
      onsize(line);
      waiting.get(m.turn)?.(line);
      waiting.delete(m.turn);
    } else if (m.type === 'begun') {
      if (ready) return;
      sudden = unseen;
      begun = true;
      onready();
    } else if (m.type === 'ready') {
      sudden = unseen || (begun && sudden);
      // Its word may come before the browser says that the frame is loaded, or after that.
      if (asking) steps = PATIENT;
      else came = true;
      ready++;
      onready();
      if (m.sound) onmessage({ type: 'voice', id, name: m.sound });
    }
    else if (m.type === 'scroll') onmessage({ type: 'scroll', top: frame.getBoundingClientRect().top + m.y, center: m.center });
    else if (m.type === 'found') {
      if (m.text === finding || !m.count) onmessage({ type: 'found', id, count: m.count });
      if (mark >= 0) send({ type: 'mark', index: mark });
    }
    else if (m.type === 'scale' && m.value > 0) onmessage({ type: 'scale', id, value: +m.value });
    else if (m.type === 'blank') {
      send({ type: 'begin', html: backend.blank });
      if (late) send({ type: 'rest', html: late });
    }
    else if (m.type === 'failed') [error, failed] = [problem(m.text), true];
    else if (m.type === 'here') {
      clearTimeout(asking);
      asking = 0;
      answered = Date.now();
      // It was given up too early.
      if (gone >= 3 && !ready) [error, ready] = ['', 1];
    }
    else if (m.type === 'mistake') error = t('jsMistake', String(m.text).slice(0, 300));
    else if (m.type === 'sound') {
      if (typeof m.url !== 'string') void sound(play(id, m.name));
      else if (touched() && !coming.has(m.url)) void sound(far(m.url));
    }
    else if (m.type === 'pictures') {
      if (touched()) void wanted();
    }
    else if (m.type === 'open') {
      if (typeof m.url === 'string' && touched()) onmessage(m);
    }
    else if (m.type === 'swipe') {
      if (typeof m.x === 'number') onmessage({ type: 'swipe', id, x: m.x, speed: +m.speed || 0, end: !!m.end, from: typeof m.from === 'number' && frame ? frame.getBoundingClientRect().left + m.from : undefined });
    }
    else if (m.type === 'lookup') {
      if (typeof m.word === 'string') onmessage({ ...m, from: id });
    }
    else if (m.type === 'select') {
      if (typeof m.text === 'string') onmessage({ type: 'select', text: m.text, clear: () => send({ type: 'unselect' }) });
    }
    else if (m.type === 'twice') {
      if (prefs.doubleTap && touched()) onmessage({ type: 'twice', id });
    }
    else if (m.type === 'touch') onmessage(m);
  }

  /** Recordings on their way from a site. */
  const coming = new Set<string>();
  async function far(url: string) {
    const tell = (state: string) => send({ type: 'sound', url, state, still: prefs.reader });
    coming.add(url);
    try {
      await playFar(id, word, url, tell);
    } catch (e) {
      tell('fail');
      throw e;
    } finally {
      coming.delete(url);
    }
  }
  async function sound(playing: Promise<void>) {
    try {
      await playing;
    } catch (e) {
      const why = (error = whySilent(e));
      setTimeout(() => error === why && (error = ''), 6000);
    }
  }
</script>

<svelte:window onmessage={receive} />

<section bind:this={card} data-dict={id} style:width={width ? `${width}px` : null}>
  <div class="head" style:background={colored ? `hsl(${hue}, ${dark ? '32%, 22%' : '62%, 88%'})` : null}
    style:color={colored ? `hsl(${hue}, ${dark ? '50%, 80%' : '60%, 25%'})` : null}>
    <button class="fold" onclick={() => (open = !open)} aria-expanded={open}>
      <DictIcon {id} {name} {dark} ready={!!word} size={22} />
      <b dir="auto">{name}</b>
      <i class={{ open }}><Icon name="down" /></i>
    </button>
    <button class="menu" aria-label={t('articleMenu', name)} aria-haspopup="dialog" onclick={onmenu}><Icon name="more" /></button>
  </div>
  {#if loading && open}
    <div class="loading" role="status">
      <span>{loading.waiting ? t('picturesWaiting') : t('picturesLoading', `${loading.done}/${loading.all}`)}</span>
      <progress max={loading.all} value={loading.done} aria-label={t('picturesLoading', `${loading.done}/${loading.all}`)}></progress>
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if loaded}
    <div class={['body', { open }]} style:height={open ? `${height || 96}px` : '0'}>
      {#if html || src}
        {#key `${again} ${html || src}`}
          <iframe bind:this={frame} class={{ ready: ready || begun, sudden }} title={name} sandbox="allow-scripts" srcdoc={html || undefined} src={src || undefined} {onload}
            style:height={`${height || 96}px`}></iframe>
        {/key}
      {/if}
    </div>
  {/if}
</section>

<style>
  section {
    background: var(--m3-surface-container);
    border-radius: 16px;
    margin: 0 12px 10px;
    overflow: hidden;
    box-shadow: var(--shadow);
    transition: background-color 0.26s ease;
  }
  /* Beside the list of words. */
  :global(.beside) section {
    margin: 0 8px 10px 4px;
  }
  :global(.beside) .fold i {
    display: none;
  }
  :global(.beside) .menu {
    width: 38px;
  }
  .head {
    display: flex;
    color: var(--m3-primary);
  }
  .fold {
    display: flex;
    align-items: center;
    flex: 1;
    min-width: 0;
    min-height: 46px;
    padding: 0 4px 0 14px;
    text-align: left;
    font-size: 13px;
    font-weight: 600;
    color: inherit;
  }
  .menu {
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 44px;
    color: var(--dim);
  }
  .menu:active {
    background: var(--m3-surface-highest);
  }
  .fold b {
    margin-left: 10px;
    font-weight: inherit;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  i {
    color: var(--dim);
    transform: rotate(-90deg);
    transition: transform 0.18s;
  }
  i.open {
    transform: none;
  }
  .body {
    overflow: hidden;
    visibility: hidden;
  }
  .body.open {
    visibility: inherit;
  }
  iframe {
    display: block;
    width: 100%;
    border: 0;
    opacity: 0;
    color-scheme: inherit;
  }
  iframe.ready {
    opacity: 1;
    transition: opacity 0.12s;
  }
  iframe.sudden {
    transition: none;
  }
  .loading {
    padding: 0 16px 8px;
    color: var(--dim);
    font-size: 13px;
  }
  progress {
    display: block;
    width: 100%;
    height: 4px;
    margin-top: 4px;
    border: 0;
    border-radius: 2px;
    overflow: hidden;
    background: var(--soft);
    -webkit-appearance: none;
    appearance: none;
  }
  progress::-webkit-progress-bar {
    background: var(--soft);
  }
  progress::-webkit-progress-value {
    background: var(--accent);
    transition: width 0.2s;
  }
  progress::-moz-progress-bar {
    background: var(--accent);
  }
  .error {
    margin: 0;
    padding: 4px 16px 12px;
    color: var(--bad);
    font-size: 14px;
  }
</style>
