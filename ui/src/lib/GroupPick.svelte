<script lang="ts">
  // Which set of dictionaries to search in. They are made on the screen of dictionaries.
  import type { Dict } from './backend';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { langLabel, langsOf, sizeOf, type Lang } from './groups.svelte';
  import { languageName } from './lang';
  import { prefs } from './settings.svelte.ts';

  let { dicts, onchoose, onmanage }: { dicts: Dict[]; onchoose: (id: string) => void; onmanage: () => void } = $props();

  // What is turned off is not searched in, so it is not counted.
  let langs = $derived(langsOf(dicts.filter((d) => d.enabled)).filter((l) => l.id !== 'lang:'));
  const holds = (l: Lang) => prefs.group === l.id || l.pairs.some((p) => p.id === prefs.group);
  /** The language whose directions are on the screen. */
  let open = $state('');
  let opened = $derived(langs.find((l) => (open ? l.id === open : holds(l) && l.pairs.length)));
</script>

{#snippet choice(id: string, name: string, n: number)}
  <button class={['item', { on: prefs.group === id }]} aria-pressed={prefs.group === id} onclick={() => onchoose(id)}><span>{name}</span><small>{n}</small></button>
{/snippet}

{@render choice('', t('groupAll'), dicts.length)}
{#if langs.length}
  <h3>{t('ruleLangs')}</h3>
  <div class="chips">
    {#each langs as l (l.id)}
      <button class={{ on: holds(l) }} aria-label={languageName(l.id.slice(5))} title={languageName(l.id.slice(5))} aria-expanded={l.pairs.length ? opened === l : undefined}
        onclick={() => (l.pairs.length && opened !== l ? (open = l.id) : onchoose(l.id))}>{langLabel(l.id)}<small>{l.size}</small></button>
    {/each}
  </div>
  {#if opened?.pairs.length}
    <div class="chips pairs">
      <button class={{ on: prefs.group === opened.id }} onclick={() => onchoose(opened!.id)}>{t('langWhole', langLabel(opened.id))}<small>{opened.size}</small></button>
      {#each opened.pairs as p (p.id)}<button class={{ on: prefs.group === p.id }} onclick={() => onchoose(p.id)}>{langLabel(p.id)}<small>{p.size}</small></button>{/each}
    </div>
  {/if}
{/if}
{#if langs.length && prefs.groups.length}<h3>{t('groupsMine')}</h3>{/if}
{#each prefs.groups as g (g.id)}{@render choice(g.id, g.name, sizeOf(g, dicts))}{/each}
<button class="item manage" onclick={onmanage}><Icon name="books" />{t('groupsManage')}</button>

<style>
  .item {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 50px;
    padding: 8px 24px;
    text-align: left;
  }
  .item:active {
    background: var(--soft);
  }
  span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  small {
    margin-left: 12px;
    color: var(--dim);
    font-size: 14px;
  }
  h3 {
    margin: 10px 24px 8px;
    color: var(--dim);
    font-size: 13px;
    letter-spacing: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    margin: 0 8px 0 20px;
  }
  .pairs {
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  .chips button {
    min-height: 40px;
    margin: 0 8px 8px 0;
    padding: 0 13px;
    border: 1px solid var(--line);
    border-radius: 12px;
    font-size: 14px;
    font-weight: 500;
  }
  .chips small {
    margin-left: 6px;
    font-size: 13px;
  }
  .chips .on {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
  }
  .on {
    color: var(--accent);
    font-weight: 600;
  }
  .manage {
    margin-top: 6px;
    border-top: 1px solid var(--line);
    color: var(--dim);
  }
  .manage > :global(svg) {
    margin-right: 16px;
  }
</style>
