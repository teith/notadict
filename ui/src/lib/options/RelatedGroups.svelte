<script lang="ts">
  // Groups of related words that the side panel shows.
  import { t } from '../i18n';
  import Icon from '../Icon.svelte';
  import { ABROAD, groupNames } from '../related.svelte.ts';
  import { prefs, webOn } from '../settings.svelte.ts';

  const flip = (kind: string, on: boolean) => (prefs.relatedOff = on ? [...prefs.relatedOff, kind] : prefs.relatedOff.filter((k) => k !== kind));
</script>

<p>{t('setRelatedAbout')}</p>
<div role="group" aria-label={t('setRelated')}>
  {#each Object.entries(groupNames).filter(([kind]) => !['maybe', ABROAD].includes(kind) || webOn()) as [kind, name] (kind)}
    {const on = $derived(!prefs.relatedOff.includes(kind))}
    <button type="button" class={{ on }} aria-pressed={on} onclick={() => flip(kind, on)}><Icon name={on ? 'check' : 'plus'} />{t(name)}</button>
  {/each}
</div>

<style>
  p {
    margin: 0;
    padding: 12px 16px;
    color: var(--dim);
    font-size: 13px;
  }
  div {
    display: flex;
    flex-wrap: wrap;
    padding: 10px 8px 2px 12px;
  }
  /* The sign is always there: nothing moves when a group is turned on or off. */
  button {
    display: flex;
    align-items: center;
    min-height: 40px;
    margin: 0 6px 8px 0;
    padding: 4px 14px 4px 10px;
    border-radius: 12px;
    box-shadow: inset 0 0 0 1px var(--m3-outline-variant);
    color: var(--dim);
    font-size: 14px;
    font-weight: 500;
    line-height: 1.25;
    text-align: left;
    transition: background-color 0.16s ease;
  }
  button :global(svg) {
    width: 18px;
    height: 18px;
    margin-right: 6px;
  }
  .on {
    background: var(--m3-secondary-container);
    box-shadow: none;
    color: var(--m3-on-secondary-container);
  }
</style>
