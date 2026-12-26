<script lang="ts">
  // A text from another app or the clipboard: every word opens with a touch.
  import { favorites } from './favorites.svelte.ts';
  import { t } from './i18n';
  import { noteOf } from './notes.svelte';

  let { text, onopen }: { text: string; onopen: (word: string, e?: Event) => void } = $props();

  const pattern = (() => {
    try {
      return new RegExp("([\\p{L}\\p{M}\\p{N}]+(?:['’-][\\p{L}\\p{M}\\p{N}]+)*)", 'u');
    } catch {
      // WebView before 64 does not know classes of characters.
      return /([^\s\u0000-\u0026\u0028-\u002f\u003a-\u0040\u005b-\u0060\u007b-\u00bf\u2000-\u2018\u201a-\u206f\u3000-\u3003]+)/;
    }
  })();
  const Segmenter = (Intl as { Segmenter?: typeof Intl.Segmenter }).Segmenter;
  /** Words stand at odd places, what is between them at even ones. */
  function cut(line: string): string[] {
    if (!Segmenter || !/[\u0e00-\u0eff\u3040-\u30ff\u3400-\u9fff]/.test(line)) return line.split(pattern);
    const out: string[] = [];
    for (const s of new Segmenter(undefined, { granularity: 'word' }).segment(line)) {
      if (s.isWordLike) out.push(out.length % 2 ? s.segment : '', ...(out.length % 2 ? [] : [s.segment]));
      else if (out.length % 2) out.push(s.segment);
      else out.push(s.segment, '');
    }
    return out;
  }
  let lines = $derived(text.split(/\n+/).filter((l) => l.trim()).map(cut));
  let starred = $derived(new Set(favorites.folders.flatMap((f) => f.words)));
  /** Words that wear a mark already. */
  const mine = (w: string) => starred.has(w) || starred.has(w.toLowerCase()) || !!noteOf(w);
</script>

<article>
  {#each lines as line, i (i)}
    <p>{#each line as part, j (j)}{#if j % 2 && part}<button class={{ mine: mine(part) }} onclick={(e) => onopen(part, e)} oncontextmenu={(e) => onopen(part, e)}>{part}</button>{:else}{part}{/if}{/each}</p>
  {/each}
</article>
<p class="about">{t('readingAbout')}</p>

<style>
  article {
    margin: 0 12px;
    padding: 6px 18px 12px;
    border-radius: 16px;
    background: var(--card);
    box-shadow: var(--shadow);
    font-size: 18px;
    line-height: 1.75;
    overflow-wrap: break-word;
  }
  article p {
    margin: 10px 0;
    white-space: pre-wrap;
  }
  article button {
    display: inline;
    font: inherit;
    border-radius: 4px;
  }
  article button:active {
    background: var(--soft);
  }
  .mine {
    border-bottom: 2px solid var(--accent);
  }
  .about {
    margin: 14px 28px 28px;
    color: var(--dim);
    font-size: 14px;
    text-align: center;
  }
</style>
