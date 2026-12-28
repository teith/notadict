<script lang="ts">
  // Which set of dictionaries to search in. They are made on the screen of dictionaries.
  import type { Dict } from './backend';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { sizeOf } from './groups.svelte';
  import { prefs } from './settings.svelte.ts';

  let { dicts, onchoose, onmanage }: { dicts: Dict[]; onchoose: (id: string) => void; onmanage: () => void } = $props();
</script>

{#snippet choice(id: string, name: string, n: number)}
  <button class={['item', { on: prefs.group === id }]} aria-pressed={prefs.group === id} onclick={() => onchoose(id)}><span>{name}</span><small>{n}</small></button>
{/snippet}

{@render choice('', t('groupAll'), dicts.length)}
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
