<script lang="ts">
  // Which theme the settings below are for.
  import { t } from '../i18n';
  let { theme = $bindable() }: { theme: 'light' | 'dark' } = $props();
</script>

<div class="option switch-wrap">
  <div class="switch">
    {#each [['light', 'themeLight'], ['dark', 'themeDark']] as const as [id, name] (id)}
      <button class={{ on: theme === id }} aria-pressed={theme === id} onclick={() => (theme = id)}>{t(name)}</button>
    {/each}
  </div>
</div>

<style>
  .switch-wrap {
    padding: 10px 16px !important;
  }
  .switch {
    display: flex;
    width: 100%;
    padding: 3px;
    gap: 4px;
    border-radius: 20px;
    background: var(--m3-surface-container);
  }
  button {
    flex: 1;
    min-width: 0;
    min-height: 36px;
    padding: 4px 8px;
    border-radius: 17px;
    font-size: 14px;
    font-weight: 500;
    color: var(--dim);
    word-break: break-word;
    transition: background-color 0.18s ease, color 0.18s ease;
  }
  .on {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
</style>
