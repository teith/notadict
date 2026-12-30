<script lang="ts">
  import { backend } from '../backend';
  import { number, problem, size, t } from '../i18n';
  import Icon from '../Icon.svelte';
  import { get, install, look, newsOf, update } from '../updates.svelte.ts';

  let newer = $derived(update.newer);
  let news = $derived(newer ? newsOf(newer) : []);
  let row = $state<HTMLElement>();
  // Whoever comes here from the message about a new version wants just this.
  $effect(() => {
    if (!update.sought) return;
    update.sought = false;
    // A screen that has just been opened puts itself at its beginning first.
    setTimeout(() => row?.scrollIntoView({ block: 'start' }), 60);
  });
</script>

<div class="option row" bind:this={row}>
  <span aria-live="polite">
    {#if newer && update.state === 'ready'}{t('updateReady', newer.version)}
    {:else if newer && update.state !== 'looking'}{t('updateFound', newer.version)}<small>{update.state === 'loading' ? t('updateLoading', `${number(Math.floor(update.part * 100))}%`) : size(newer.size)}</small>
    {:else if update.state === 'looking'}{t('updateChecking')}
    {:else if update.state === 'none'}{t('updateNone')}<small>{__APP_VERSION__}</small>
    {:else}{__APP_NAME__} {__APP_VERSION__}{/if}
    {#if update.error}<small>{update.unseen ? problem(update.error) : t('updateFailed', problem(update.error))}</small>{/if}
  </span>
  {#if newer && update.state !== 'looking'}
    {#if update.state === 'ready'}<button class="act" onclick={install}>{t('updateInstall')}</button>
    {:else}<button class="act" disabled={update.state === 'loading'} onclick={get}>{t('updateGet')}</button>{/if}
  {:else}
    <button class="act" disabled={update.state === 'looking'} onclick={look}>{t('updateCheck')}</button>
  {/if}
</div>
{#if newer}
  {#if news.length}
    <details open>
      <summary class="option"><span>{t('updateNews')}</span></summary>
      <div class="news" dir="ltr" lang="en">
        {#each news as { kind, text }}<p class={kind}>{text}</p>{/each}
      </div>
    </details>
  {/if}
  <button class="option" onclick={() => backend.open(newer.page)}><span><small dir="ltr">{newer.page.slice(8)}</small></span><Icon name="forward" /></button>
{/if}

<style>
  /* Below the title of the screen, together with the switch. */
  .row {
    scroll-margin-top: 260px;
  }
  .news {
    padding: 0 16px 14px;
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0 0 8px;
  }
  .head {
    font-weight: 600;
  }
  .item {
    position: relative;
    padding-left: 16px;
  }
  .item::before {
    content: '•';
    position: absolute;
    left: 2px;
  }
</style>
