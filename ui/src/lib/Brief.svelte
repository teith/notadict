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

  let card = $state.raw<{ sound: string; text: string }>();
  $effect(() => {
    let late = false;
    const mine = noteOf(word)?.mine;
    backend.call('card', { word, ...within(dicts) }).then(
      (c) => late || (card = { sound: c.sound, text: mine || c.text }),
      () => late || (card = { sound: '', text: mine ?? '' }),
    );
    return () => (late = true);
  });

  let width = $state(0), height = $state(0);
  /** Above the word, where the finger does not hide it. */
  let over = $derived(box.top - height - 10 >= above);
  let top = $derived(over ? box.top - height - 10 : Math.min(box.bottom + 10, innerHeight - below - height - 8));
  let left = $derived(Math.max(8, Math.min((box.left + box.right - width) / 2, innerWidth - width - 8)));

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

<button class={['brief', { there: !!card && height > 0 }]} bind:offsetWidth={width} bind:offsetHeight={height} style:top={`${top}px`} style:--x={`${left}px`} onclick={() => { onclose(); onopen(); }}>
  <span class="word" dir="auto"><b>{word}</b>{#if card?.sound}<small dir="ltr">[{card.sound}]</small>{/if}</span>
  <span class={['text', { none: !card?.text }]} dir="auto" role="status">{card ? card.text || t('briefNone') : ''}</span>
</button>

<style>
  .brief {
    position: fixed;
    /*rtl:ignore*/
    left: var(--x);
    z-index: 4;
    width: max-content;
    max-width: 340px;
    max-width: min(340px, calc(100vw - 16px));
    padding: 10px 16px 12px;
    border-radius: 16px;
    background: var(--m3-inverse-surface);
    color: var(--m3-inverse-on-surface);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28);
    text-align: start;
    opacity: 0;
  }
  .there {
    opacity: 1;
    transition: opacity 0.1s;
  }
  .word {
    display: block;
    font-size: 13px;
    opacity: 0.8;
  }
  small {
    margin: 0 8px;
    font-size: 13px;
  }
  .text {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    overflow: hidden;
    margin-top: 2px;
    font-size: 16px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .none {
    opacity: 0.7;
    font-size: 14px;
  }
</style>
