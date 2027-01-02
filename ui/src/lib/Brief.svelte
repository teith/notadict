<script lang="ts" module>
  /** A place on the screen. */
  export type Box = { left: number; right: number; top: number; bottom: number };
</script>

<script lang="ts">
  // What a word in an article means in short, beside the word.
  import { backend, type Dict } from './backend';
  import { within } from './groups.svelte';
  import { t } from './i18n';
  import { noteOf } from './notes.svelte';
  import { opened } from './opened';
  import { prefs } from './settings.svelte.ts';

  let { word, box, dicts, above, below, onopen, onclose }: {
    word: string;
    box: Box;
    dicts: Dict[];
    /** What bars cover at the top and at the bottom. */
    above: number;
    below: number;
    onopen: () => void;
    onclose: () => void;
  } = $props();

  let text = $state.raw<string>();
  let sound = $state.raw('');
  let dict = $state.raw('');
  $effect(() => {
    let late = false;
    const mine = noteOf(word)?.mine;
    const most = prefs.briefMost;
    const chosen = prefs.briefFrom.filter((id) => dicts.some((d) => d.id === id && d.enabled));
    const all = () => backend.call('card', { word, most, ...within(dicts) });
    // What the chosen ones do not know, the others may.
    const first = chosen.length ? backend.call('card', { word, most, strict: true, dicts: chosen }) : all();
    first.then(async (c) => {
      const more = chosen.length && (!c.text || (prefs.briefSound && !c.sound)) ? await all() : c;
      if (late) return;
      const from = c.text ? c : more;
      [sound, dict, text] = [c.sound || more.sound, mine ? '' : from.name, mine || from.text];
    }).catch(() => late || (text = mine ?? ''));
    return () => (late = true);
  });

  let width = $state(0), height = $state(0);
  /** Above the word, where the finger does not hide it. */
  let over = $derived(box.top - height - 10 >= above);
  let top = $derived(over ? box.top - height - 10 : Math.min(box.bottom + 10, innerHeight - below - height - 8));
  let left = $derived(Math.max(8, Math.min((box.left + box.right - width) / 2, innerWidth - width - 8)));
  /** Where its tip is, to point at the word also at the edge of the screen. */
  let tip = $derived(Math.max(14, Math.min((box.left + box.right) / 2 - left, width - 14)));

  $effect(() => {
    const close = () => onclose();
    opened.push(close);
    // The word goes away from under it. Scrolling is told of by what scrolls only.
    const scroll = (e: Event) => { if ((e.target as Node).nodeName === 'MAIN') close(); };
    const down = (e: Event) => { if (!(e.target as Element).closest?.('.brief')) close(); };
    addEventListener('scroll', scroll, true);
    addEventListener('pointerdown', down, true);
    addEventListener('resize', close);
    return () => {
      const i = opened.indexOf(close);
      if (i >= 0) opened.splice(i, 1);
      removeEventListener('scroll', scroll, true);
      removeEventListener('pointerdown', down, true);
      removeEventListener('resize', close);
    };
  });
</script>

<!-- The word itself has a mark in the article, so by default there is nothing here but what it means. -->
<button class={['brief', { there: text !== undefined && height > 0, under: !over }]} aria-label={`${word}: ${text || t('briefNone')}`} bind:offsetWidth={width} bind:offsetHeight={height}
  style:top={`${top}px`} style:--x={`${left}px`} style:--tip={`${tip}px`} style:--size={`${prefs.briefSize}px`} style:--most={`${Math.round(prefs.briefSize * 19)}px`} onclick={() => { onopen(); onclose(); }}>
  {#if prefs.briefWord || (prefs.briefSound && sound)}
    <small dir="auto">{#if prefs.briefWord}<b>{word}</b>{/if}{#if prefs.briefSound && sound}<bdi>[{sound}]</bdi>{/if}</small>
  {/if}
  <span class={{ none: !text }} dir="auto">{text === undefined ? '' : text || t('briefNone')}</span>
  {#if prefs.briefDict && dict && text}<small class="dict" dir="auto">{dict}</small>{/if}
</button>

<style>
  .brief {
    position: fixed;
    /*rtl:ignore*/
    left: var(--x);
    z-index: 4;
    width: max-content;
    max-width: 280px;
    max-width: min(var(--most), calc(100vw - 16px));
    padding: 8px 14px;
    border-radius: 12px;
    background: var(--m3-inverse-surface);
    color: var(--m3-inverse-on-surface);
    box-shadow: 0 3px 12px rgba(0, 0, 0, 0.28);
    opacity: 0;
  }
  .brief::after {
    content: '';
    position: absolute;
    /*rtl:ignore*/
    left: calc(var(--tip) - 7px);
    top: 100%;
    border: 7px solid transparent;
    border-bottom-width: 0;
    border-top-color: var(--m3-inverse-surface);
  }
  .under::after {
    top: auto;
    bottom: 100%;
    border-width: 0 7px 7px;
    border-top-color: transparent;
    border-bottom-color: var(--m3-inverse-surface);
  }
  .there {
    opacity: 1;
    transition: opacity 0.1s;
  }
  span {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    font-size: 15px;
    font-size: var(--size);
    line-height: 1.35;
    text-align: start;
    overflow-wrap: break-word;
  }
  .none {
    opacity: 0.7;
  }
  small {
    display: block;
    font-size: calc(var(--size) * 0.82);
    line-height: 1.35;
    opacity: 0.88;
    text-align: start;
    overflow-wrap: break-word;
  }
  b + bdi {
    margin: 0 6px;
  }
  .dict {
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
