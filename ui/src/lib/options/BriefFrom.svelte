<script lang="ts">
  // Which dictionaries the translation of a word that is held comes from.
  import { backend, type Dict } from '../backend';
  import DictOrder from '../DictOrder.svelte';
  import { t } from '../i18n';
  import Icon from '../Icon.svelte';
  import { prefs } from '../settings.svelte.ts';

  let dicts = $state.raw<Dict[]>([]);
  void backend.call('dicts', {}).then((all) => (dicts = all.filter((d) => d.enabled && d.state === 'ready' && d.words)), () => {});
  let chosen = $derived(prefs.briefFrom.flatMap((id) => dicts.find((d) => d.id === id)?.name ?? []));
  let choosing = $state(false);
</script>

<div>
  <button class="option" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>
    <span>{t('briefFrom')}<small>{chosen.join(', ') || t('cardsAsSearch')}</small></span><Icon name={choosing ? 'up' : 'down'} />
  </button>
  {#if choosing}
    <p>{t('cardsFromAbout')}</p>
    <div class="list"><DictOrder {dicts} bind:ids={prefs.briefFrom} /></div>
  {/if}
</div>

<style>
  p {
    margin: 0;
    padding: 2px 16px 8px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.4;
  }
  .list {
    padding: 0 8px 4px;
  }
</style>
