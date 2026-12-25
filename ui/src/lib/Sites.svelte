<script lang="ts">
  // The reader's own sites: opened by a tap, never by themselves.
  import { backend } from './backend';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { prefs } from './settings.svelte.ts';

  let { word }: { word: string } = $props();
</script>

{#if prefs.sites.length}
  <div class="sites" aria-label={t('sites')}>
    <Icon name="globe" />
    {#each prefs.sites as s (s.url)}
      <button onclick={() => backend.open(s.url.replaceAll('%GDWORD%', encodeURIComponent(word)))}>{s.name}</button>
    {/each}
  </div>
{/if}

<style>
  .sites {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding: 2px 14px 18px 20px;
    color: var(--dim);
  }
  button {
    min-height: 36px;
    margin: 4px 0 4px 8px;
    padding: 0 13px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
  }
</style>
