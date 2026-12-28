<script lang="ts">
  // Categories and search over them. What there is to set is in options/options.svelte.ts.
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { findOptions, shownIn, type Host } from './options/options.svelte.ts';
  import Options from './options/Options.svelte';
  import { asked, parts, type PartId } from './options/parts.svelte.ts';

  let { part, wide, onpart, ...host }: { part?: PartId; wide: boolean; onpart: (id: PartId) => void } & Host = $props();

  let seeking = $derived(!!asked.query.trim());
  let found = $derived(findOptions(asked.query));
  // A wide screen has room for a category beside the list.
  let open = $derived(parts.find((p) => p.id === (part ?? (wide ? 'look' : ''))));
  function choose(id: PartId) {
    asked.query = '';
    onpart(id);
  }
</script>

<div class={['settings', { wide }]}>
  {#if wide || !part}
    <div class="index">
      <h1>{t('settings')}</h1>
      <div class="seek">
        <Icon name="search" />
        <input bind:value={asked.query} type="text" inputmode="search" enterkeyhint="search" placeholder={t('setFind')} aria-label={t('setFind')}
          autocomplete="off" autocapitalize="off" spellcheck="false" onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
        {#if asked.query}<button class="icon" aria-label={t('clear')} onclick={() => (asked.query = '')}><Icon name="close" /></button>{/if}
      </div>
      {#if wide || !seeking}
        <div class="parts grouped">
          {#each parts as p (p.id)}
            <button class={{ on: wide && !seeking && p.id === open?.id }} onclick={() => choose(p.id)}>
              <i><Icon name={p.icon} /></i><span><b>{t(p.name)}</b><small>{t(p.about)}</small></span>{#if !wide}<Icon name="forward" />{/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
  <div class="body">
    {#if seeking && (wide || !part)}
      {#each found as f (f.part.id)}
        <h2><button onclick={() => choose(f.part.id)}>{t(f.part.name)}<Icon name="forward" /></button></h2>
        <Options options={f.options} {host} found />
      {:else}
        <p role="status">{t('setNothing')}</p>
      {/each}
    {:else if open}
      {#if wide}<h1>{t(open.name)}</h1>{/if}
      {#key open.id}<Options options={shownIn(open.id)} {host} />{/key}
    {/if}
  </div>
</div>

<style>
  .settings {
    padding-bottom: 24px;
  }
  .wide {
    display: flex;
    align-items: flex-start;
  }
  .wide .index {
    width: 320px;
    flex: none;
  }
  .wide .body {
    flex: 1;
    min-width: 0;
  }
  h1 {
    font-size: 26px;
    line-height: 1.2;
    margin: 10px 24px 14px;
    word-break: break-word;
  }
  h2 {
    margin: 12px 24px 4px;
    font-size: 14px;
    color: var(--accent);
  }
  h2 button {
    display: flex;
    align-items: center;
    min-height: 40px;
    font-weight: 600;
    text-align: left;
  }
  h2 :global(svg) {
    width: 18px;
    height: 18px;
    margin-left: 2px;
  }
  .seek {
    display: flex;
    align-items: center;
    height: 48px;
    margin: 0 12px 14px;
    padding-left: 16px;
    border-radius: 24px;
    background: var(--m3-surface-high);
    color: var(--dim);
    transition: background-color 0.2s ease, box-shadow 0.16s ease;
  }
  .seek:focus-within {
    box-shadow: 0 0 0 2px var(--m3-primary);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 12px;
    border: 0;
    outline: 0 !important;
    box-shadow: none !important;
    background: none;
    color: var(--fg);
    font: inherit;
  }
  input::placeholder {
    color: var(--dim);
  }
  /* Android 16 / Material 3 Expressive grouped settings rows (20px outer, 6px inner, 2px gap) */
  .parts {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
    margin: 0 12px;
  }
  .parts button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 68px;
    padding: 10px 14px 10px 14px;
    border-radius: var(--group-inner);
    background: var(--m3-surface-high);
    text-align: left;
    transition: background-color 0.18s ease;
  }
  .parts button:first-child {
    border-top-left-radius: var(--group-outer);
    border-top-right-radius: var(--group-outer);
  }
  .parts button:last-child {
    border-bottom-left-radius: var(--group-outer);
    border-bottom-right-radius: var(--group-outer);
  }
  .parts button:only-child {
    border-radius: var(--group-outer);
  }
  .parts button:active {
    background: var(--m3-surface-highest);
  }
  .parts .on {
    background: var(--m3-primary-container);
    color: var(--m3-on-primary-container);
  }
  .parts .on small {
    color: var(--m3-on-primary-container);
    opacity: 0.78;
  }
  .parts > button > :global(svg) {
    width: 20px;
    height: 20px;
    color: var(--dim);
  }
  /* APKUpdater-style 32x32px tinted icon chip (medium 12px radius) */
  i {
    flex: none;
    width: 36px;
    height: 36px;
    margin-right: 14px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    transition: background-color 0.2s ease, color 0.2s ease;
  }
  i :global(svg) {
    width: 20px;
    height: 20px;
  }
  span {
    flex: 1;
    min-width: 0;
    word-break: break-word;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 2px;
    color: var(--dim);
    font-size: 13px;
  }
  p {
    margin: 12vh 40px;
    text-align: center;
    color: var(--dim);
  }
</style>
