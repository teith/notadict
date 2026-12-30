<script lang="ts">
  import { backend } from '../backend';
  import { number, problem, size, t } from '../i18n';
  import { get, install, look, update } from '../updates.svelte.ts';

  let newer = $derived(update.newer);
  let row = $state<HTMLElement>();
  // Whoever comes here from the message about a new version wants just this.
  $effect(() => {
    if (update.sought) row?.scrollIntoView({ block: 'center' });
    update.sought = false;
  });
</script>

<div class="option" bind:this={row}>
  <span aria-live="polite">
    {#if newer && update.state === 'ready'}{t('updateReady', newer.version)}
    {:else if newer && update.state !== 'looking'}{t('updateFound', newer.version)}<small>{update.state === 'loading' ? t('updateLoading', `${number(Math.floor(update.part * 100))}%`) : size(newer.size)}</small>
    {:else if update.state === 'looking'}{t('updateChecking')}
    {:else if update.state === 'none'}{t('updateNone')}<small>{__APP_VERSION__}</small>
    {:else}{__APP_NAME__} {__APP_VERSION__}{/if}
    {#if update.error}<small>{update.unseen ? problem(update.error) : t('updateFailed', problem(update.error))}</small>{/if}
  </span>
  {#if newer && update.state !== 'looking'}
    <button class="act" onclick={() => backend.open(newer.page)}>{t('updateNews')}</button>
    {#if update.state === 'ready'}<button class="act" onclick={install}>{t('updateInstall')}</button>
    {:else}<button class="act" disabled={update.state === 'loading'} onclick={get}>{t('updateGet')}</button>{/if}
  {:else}
    <button class="act" disabled={update.state === 'looking'} onclick={look}>{t('updateCheck')}</button>
  {/if}
</div>
