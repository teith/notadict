<script lang="ts">
  import { t } from '../i18n';
  import { prefs } from '../settings.svelte.ts';
</script>

<div class="option"><span>{t('panelWidth')}<small>{t('panelWidthAbout')}</small></span>{#if prefs.panelWidth}<button class="act" onclick={() => (prefs.panelWidth = 0)}>{t('reset')}</button>{/if}</div>
