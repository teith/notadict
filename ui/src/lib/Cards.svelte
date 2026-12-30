<script lang="ts">
  // Words of a folder as cards for apps that teach them: a file for ReWord or Anki, text to paste into Quizlet.
  import { backend, type Dict } from './backend';
  import { type Folder, toAnki, toQuizlet, toReword } from './favorites.svelte.ts';
  import { within } from './groups.svelte';
  import { problem, t } from './i18n';
  import Icon from './Icon.svelte';
  import { noteOf } from './notes.svelte';
  import { opened } from './opened';
  import { prefs } from './settings.svelte.ts';
  import Sheet from './Sheet.svelte';

  let { dicts, folder, onclose, onsay }: { dicts: Dict[]; folder: Folder; onclose: () => void; onsay: (text: string) => void } = $props();

  let usable = $derived(dicts.filter((d) => d.enabled && d.state === 'ready' && d.words));
  /** Those that the reader has chosen, in their order. One that is off or gone waits in `prefs`. */
  let chosen = $derived(prefs.cards.flatMap((id) => usable.find((d) => d.id === id) ?? []));
  let choosing = $state(false);
  let filter = $state('');
  let listed = $derived([...chosen, ...usable.filter((d) => !prefs.cards.includes(d.id))].filter((d) => d.name.toLowerCase().includes(filter.trim().toLowerCase())));
  let busy = $state(false);
  let gone = false;

  $effect(() => {
    opened.push(onclose);
    return () => {
      gone = true;
      const i = opened.indexOf(onclose);
      if (i >= 0) opened.splice(i, 1);
    };
  });

  function toggle(id: string) {
    prefs.cards = prefs.cards.includes(id) ? prefs.cards.filter((x) => x !== id) : [...prefs.cards, id];
  }
  const first = () => (chosen.length ? { dicts: chosen.map((d) => d.id) } : undefined);
  /** What the chosen dictionaries do not know, the others may. The reader's own translation goes before all. */
  async function card(word: string) {
    const mine = noteOf(word)?.mine;
    const from = first();
    const a = from ? await backend.call('card', { word, strict: true, ...from }) : { sound: '', text: '' };
    const b = a.text && a.sound ? a : await backend.call('card', { word, ...within(dicts) });
    return { word, sound: a.sound || b.sound, text: mine || a.text || b.text };
  }
  async function article(word: string) {
    const from = first();
    const { text } = from ? await backend.call('gist', { word, whole: true, ...from }) : { text: '' };
    return { word, text: text || (await backend.call('gist', { word, whole: true, ...within(dicts) })).text };
  }

  let sample = $state.raw<Awaited<ReturnType<typeof card>>>();
  $effect(() => {
    const word = folder.words[0];
    void [prefs.cards, dicts];
    let late = false;
    void card(word).then((c) => late || (sample = c), () => {});
    return () => (late = true);
  });

  async function make(to: 'reword' | 'anki' | 'quizlet') {
    busy = true;
    const { name, words } = folder;
    try {
      const all: { word: string; sound?: string; text: string }[] = [];
      for (const word of words) {
        if (gone) return;
        all.push(await (to === 'anki' ? article(word) : card(word)));
      }
      const full = all.filter((c) => c.text);
      const without = all.filter((c) => !c.text).map((c) => c.word);
      let said = '';
      if (full.length) {
        if (to === 'quizlet') {
          await backend.copy(full.map((c) => toQuizlet(c.word, c.text)).join('\n'));
          said = t('copiedCards', String(full.length));
        } else {
          const ok = to === 'anki'
            ? await backend.save(`${name} (Anki).txt`, toAnki(full))
            : await backend.save(`${name} (ReWord).csv`, full.map((c) => toReword(c.word, c.sound ?? '', c.text)).join('\n') + '\n');
          if (!ok) return;
          said = t('saved');
        }
      }
      if (without.length) said = [said, t('rewordWithout', without.slice(0, 5).join(', ') + (without.length > 5 ? '…' : ''))].filter(Boolean).join('\n');
      onclose();
      onsay(said);
    } catch (e) {
      onclose();
      onsay(t('error', problem(e)));
    } finally {
      busy = false;
    }
  }
</script>

<Sheet title={t('cards')} {onclose}>
  <div class="body">
    {#if sample}
      <div class="sample">
        <small>{t('cardsExample')}</small>
        <b dir="auto">{sample.word}</b>{#if sample.sound}<span>[{sample.sound}]</span>{/if}
        <p dir="auto">{sample.text || '—'}</p>
      </div>
    {/if}
    {#if usable.length > 1}
      <button class="from" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>
        <span>{t('cardsFrom')}<small>{chosen.map((d) => d.name).join(', ') || t('cardsAsSearch')}</small></span>
        <Icon name={choosing ? 'up' : 'down'} />
      </button>
      {#if choosing}
        <p class="about">{t('cardsFromAbout')}</p>
        {#if usable.length > 9}<input bind:value={filter} type="text" placeholder={t('dictsFilter')} aria-label={t('dictsFilter')} autocomplete="off" autocapitalize="off" spellcheck="false" />{/if}
        <ul>
          {#each listed as d (d.id)}
            {const n = $derived(chosen.indexOf(d) + 1)}
            <li><button aria-pressed={n > 0} class={{ on: n > 0 }} onclick={() => toggle(d.id)}><i>{n || ''}</i><span dir="auto">{d.name}</span></button></li>
          {/each}
        </ul>
      {/if}
    {/if}
    <button class="to" disabled={busy} onclick={() => make('reword')}><b>{t('saveReword')}</b><small>{t('saveRewordAbout')}</small></button>
    <button class="to" disabled={busy} onclick={() => make('anki')}><b>{t('saveAnki')}</b><small>{t('saveAnkiAbout')}</small></button>
    <button class="to" disabled={busy} onclick={() => make('quizlet')}><b>{t('copyQuizlet')}</b><small>{t('quizletAbout')}</small></button>
  </div>
</Sheet>

<style>
  .body {
    display: flex;
    flex-direction: column;
    padding: 0 12px 8px;
  }
  .body > * {
    margin: 0 0 6px;
  }
  small {
    display: block;
    color: var(--dim);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.35;
  }
  .sample {
    padding: 12px 16px;
    border-radius: 16px;
    border: 1px solid var(--m3-outline-variant);
    overflow-wrap: anywhere;
  }
  .sample b {
    font-size: 17px;
  }
  .sample span {
    margin-left: 8px;
    color: var(--dim);
    font-size: 14px;
  }
  .sample p {
    margin: 4px 0 0;
    font-size: 14px;
    line-height: 1.4;
  }
  .from,
  .to {
    width: 100%;
    min-height: 56px;
    padding: 10px 16px;
    border-radius: 16px;
    background: var(--m3-surface-high);
    text-align: left;
    font-size: 15px;
  }
  .from {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .from span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .from :global(svg) {
    flex: none;
    width: 20px;
    height: 20px;
    margin-left: 10px;
    color: var(--dim);
  }
  .to b {
    color: var(--m3-primary);
    font-weight: 600;
  }
  .to:disabled {
    opacity: 0.5;
  }
  .from:active,
  .to:active {
    background: var(--m3-surface-highest);
  }
  .about {
    padding: 2px 16px 4px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.4;
  }
  input {
    height: 44px;
    padding: 0 16px;
    border-radius: 14px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--fg);
    font-size: 15px;
  }
  ul {
    max-height: 40vh;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0;
    list-style: none;
  }
  li button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 48px;
    padding: 8px 12px;
    border-radius: 14px;
    text-align: left;
    font-size: 15px;
  }
  li span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li i {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    margin-right: 12px;
    border-radius: 12px;
    box-shadow: inset 0 0 0 2px var(--m3-outline-variant);
    font-size: 13px;
    font-style: normal;
    font-weight: 600;
  }
  .on i {
    box-shadow: none;
    background: var(--m3-primary);
    color: var(--m3-on-primary);
  }
</style>
