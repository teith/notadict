<script lang="ts">
  import { backend, type Dict } from './backend';
  import { addFolder, drop, favorites, keep, take, toReword, toXml, type Folder } from './favorites.svelte.ts';
  import { count, problem, t } from './i18n';
  import Icon from './Icon.svelte';
  import { within } from './groups.svelte';
  import Rows from './Rows.svelte';
  import { prefs } from './settings.svelte.ts';

  import { newest, noteOf, notes, takeTable, toTable } from './notes.svelte';

  let { dicts, onopen, onnote, onsay }: { dicts: Dict[]; onnote: (word: string) => void; onopen: (word: string, e?: Event) => void; onsay: (text: string, action?: { label: string; run: () => void }) => void } = $props();

  let folder = $derived(favorites.folders.find((f) => f.id === favorites.active) ?? favorites.folders[0]);
  let mine = $state(false);
  let picker: HTMLInputElement;

  function create() {
    const name = prompt(t('folderName'))?.trim();
    if (name) favorites.active = addFolder(name).id;
  }
  function rename(f: Folder) {
    const name = prompt(t('folderName'), f.name)?.trim();
    if (name) f.name = name;
  }
  function remove(f: Folder) {
    if (f.words.length && !confirm(t('folderRemoveAsk', f.name))) return;
    favorites.folders = favorites.folders.filter((x) => x !== f);
    favorites.active = favorites.folders[0].id;
    for (const g of prefs.groups) if (g.folder === f.id) delete g.folder;
  }
  function away(word: string) {
    const from = folder;
    const at = from.words.indexOf(word);
    from.words = from.words.filter((w) => w !== word);
    const back = () => {
      const now = from.words.filter((w) => w !== word);
      from.words = [...now.slice(0, at), word, ...now.slice(at)];
    };
    onsay(t('dropped', word), { label: t('undo'), run: back });
  }
  function move(word: string, to: string) {
    drop(word);
    keep(word, to);
  }
  /** False when nothing was saved. */
  async function save(name: string, text: string) {
    try {
      const ok = await backend.save(name, text);
      if (ok) onsay(t('saved'));
      return ok;
    } catch (e) {
      onsay(t('error', problem(e)));
      return false;
    }
  }
  let busy = $state(false);
  /** A file that Anki imports: words and their first articles. */
  async function anki() {
    busy = true;
    const rows = ['#separator:tab', '#html:true'];
    const safe = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\t/g, ' ').replace(/\n/g, '<br>');
    for (const word of folder.words) {
      try {
        const { text } = await backend.call('gist', { word, whole: true, ...within(dicts) });
        rows.push(`${safe(word)}\t${safe(text)}`);
      } catch (e) {
        busy = false;
        return onsay(t('error', problem(e)));
      }
    }
    busy = false;
    save(`${folder.name} (Anki).txt`, rows.join('\n') + '\n');
  }
  /** A file that ReWord imports: words, how they sound and short translations. The reader's own ones come first. */
  async function reword() {
    busy = true;
    const from = folder;
    const rows: string[] = [];
    const without: string[] = [];
    try {
      for (const word of from.words) {
        const { sound, text } = await backend.call('card', { word, ...within(dicts) });
        const said = noteOf(word)?.mine || text;
        if (said) rows.push(toReword(word, sound, said));
        else without.push(word);
      }
    } catch (e) {
      return onsay(t('error', problem(e)));
    } finally {
      busy = false;
    }
    if (rows.length && !(await save(`${from.name} (ReWord).csv`, rows.join('\n') + '\n'))) return;
    if (without.length) onsay(t('rewordWithout', without.slice(0, 5).join(', ') + (without.length > 5 ? '…' : '')));
  }
  async function load(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const text = await input.files?.[0]?.text();
    input.value = '';
    if (text === undefined) return;
    try {
      if (mine) onsay(count('taken', takeTable(text.replace(/^\uFEFF/, ''))));
      else onsay(count('taken', take(text.replace(/^\uFEFF/, ''), folder.id)));
    } catch {
      onsay(t('takeBad'));
    }
  }
</script>

<h1>{t('favorites')}</h1>
<div class="folders">
  {#each favorites.folders as f (f.id)}
    <button class={{ on: f === folder && !mine }} onclick={() => { favorites.active = f.id; mine = false; }}>{f.name} <small>{f.words.length}</small></button>
  {/each}
  <button class={{ on: mine }} onclick={() => (mine = true)}>{t('notes')} <small>{Object.keys(notes.all).length}</small></button>
  <button aria-label={t('folderNew')} onclick={create}><Icon name="plus" /></button>
</div>
{#if mine}
  {#if newest().length}
    <ul class="grouped">
      <Rows items={newest()} id={(n) => n.word}>
        {#snippet row(n)}
          <li>
            <button class="word note" onclick={(e) => onopen(n.word, e)}>{n.word}<small>{[n.mine, n.text].filter(Boolean).join('. ')}</small></button>
            <button class="icon" aria-label={t('noteEdit')} onclick={() => onnote(n.word)}><Icon name="pencil" /></button>
          </li>
        {/snippet}
      </Rows>
    </ul>
  {:else}<p class="empty">{t('notesEmpty')}</p>{/if}
{:else if folder.words.length}
  <ul class="grouped">
    {#key folder.id}
      <Rows items={folder.words} id={(w) => w}>
        {#snippet row(w)}
          <li>
            <button class="word" onclick={(e) => onopen(w, e)}>{w}</button>
            {#if favorites.folders.length > 1}
              <span class="move"><Icon name="folder" />
                <select aria-label={t('folderMove', w)} value={folder.id} onchange={(e) => move(w, e.currentTarget.value)}>
                  {#each favorites.folders as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
                </select></span>
            {/if}
            <button class="icon" aria-label={t('drop', w)} onclick={() => away(w)}><Icon name="close" /></button>
          </li>
        {/snippet}
      </Rows>
    {/key}
  </ul>
{:else}<p class="empty">{t('favoritesEmpty')}</p>{/if}
<div class="tools">
  {#if mine}
    <button onclick={() => picker.click()}>{t('take')}</button>
    <button disabled={!newest().length} onclick={() => save(`${t('notes')}.txt`, toTable())}>{t('saveList')}</button>
  {:else}
  {#if favorites.folders[0] !== folder}
    <button onclick={() => rename(folder)}>{t('rename')}</button>
    <button onclick={() => remove(folder)}>{t('folderRemove')}</button>
  {/if}
  <button onclick={() => picker.click()}>{t('take')}</button>
  <button disabled={!folder.words.length} onclick={() => save(`${folder.name}.txt`, folder.words.join('\n') + '\n')}>{t('saveList')}</button>
  <button disabled={!folder.words.length || busy} onclick={anki}>{t('saveAnki')}</button>
  <button disabled={!folder.words.length || busy} onclick={reword}>{t('saveReword')}</button>
  <button disabled={!favorites.folders.some((f) => f.words.length)} onclick={() => save('favorites.xml', toXml())}>{t('saveAll')}</button>
  {#if folder.words.length}<p>{t('saveAnkiAbout')} {t('saveRewordAbout')}</p>{/if}
  {/if}
  <input bind:this={picker} type="file" accept=".txt,.xml,text/plain,text/xml,application/xml" hidden onchange={load} />
</div>

<style>
  h1 {
    font-size: 26px;
    margin: 10px 24px 14px;
  }
  .folders {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 0 12px 12px;
  }
  .folders button {
    flex: none;
    height: 36px;
    padding: 0 13px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-on-surface-variant);
    font-size: 14px;
    font-weight: 500;
    transition: background-color 0.18s ease, color 0.18s ease, border-color 0.18s ease;
  }
  .folders .on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .folders small {
    opacity: 0.72;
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
    display: flex;
    align-items: center;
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
  .word {
    border-radius: inherit;
    flex: 1;
    min-width: 0;
    min-height: 52px;
    padding: 6px 8px 6px 18px;
    text-align: left;
    font-size: 16px;
    overflow-wrap: anywhere;
  }
  .note small {
    display: block;
    color: var(--dim);
    font-size: 13px;
  }
  .word:active {
    background: var(--m3-surface-highest);
  }
  li .icon,
  .move {
    color: var(--dim);
  }
  .move {
    position: relative;
    width: 44px;
    height: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  /* The system's own list opens over the picture. */
  .move select {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
  }
  .empty {
    margin: 12vh auto;
    padding: 0 40px;
    max-width: 380px;
    text-align: center;
    line-height: 1.5;
    color: var(--dim);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 18px 14px 28px;
  }
  .tools button {
    min-height: 36px;
    padding: 0 14px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
  }
</style>
