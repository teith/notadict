<script lang="ts">
  // Dictionaries to tap in the order in which they are to be asked.
  import type { Dict } from './backend';
  import { t } from './i18n';

  let { dicts, ids = $bindable() }: { dicts: Dict[]; /** Those that are chosen. One that is off or gone stays among them. */ ids: string[] } = $props();

  let chosen = $derived(ids.flatMap((id) => dicts.find((d) => d.id === id) ?? []));
  let filter = $state('');
  let listed = $derived([...chosen, ...dicts.filter((d) => !ids.includes(d.id))].filter((d) => d.name.toLowerCase().includes(filter.trim().toLowerCase())));
  const toggle = (id: string) => (ids = ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id]);
</script>

{#if dicts.length > 9}<input bind:value={filter} type="text" placeholder={t('dictsFilter')} aria-label={t('dictsFilter')} autocomplete="off" autocapitalize="off" spellcheck="false" />{/if}
<ul>
  {#each listed as d (d.id)}
    {const n = $derived(chosen.indexOf(d) + 1)}
    <li><button aria-pressed={n > 0} class={{ on: n > 0 }} onclick={() => toggle(d.id)}><i>{n || ''}</i><span dir="auto">{d.name}</span></button></li>
  {/each}
</ul>

<style>
  input {
    width: 100%;
    margin: 0 0 6px;
    height: 44px;
    padding: 0 16px;
    border-radius: 14px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--fg);
    font-size: 15px;
  }
  ul {
    margin: 0 0 6px;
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
