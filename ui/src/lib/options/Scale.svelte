<script lang="ts">
  import { t } from '../i18n';
  import { prefs } from '../settings.svelte.ts';
</script>

<label class="option">
  <span>{t('fontSize')}<small>{t('fontSizeAbout')}</small></span><output>{prefs.scale}%</output>
  <input type="range" min="50" max="300" step="5" bind:value={prefs.scale} />
</label>

<style>
  output {
    color: var(--dim);
  }
  input {
    width: 100%;
    height: 32px;
    margin: 0 !important;
    accent-color: var(--accent);
  }
</style>
