<script lang="ts">
  import { t } from '../i18n';
  import { resetPrefs } from '../settings.svelte.ts';
  import type { Host } from './options.svelte.ts';
  let { host }: { host: Host } = $props();

  function run() {
    if (!confirm(t('resetAllAsk'))) return;
    resetPrefs();
    host.onsay(t('resetAllDone'));
  }
</script>

<div class="option">
  <span>{t('resetAll')}<small>{t('resetAllAbout')}</small></span>
  <button class="act" onclick={run}>{t('reset')}</button>
</div>
