<script lang="ts">
  import { t } from '../i18n';
  import { prefs } from '../settings.svelte.ts';

  // Open articles load anew after a change, so not on every letter.
  let wait = 0;
  function type(text: string) {
    clearTimeout(wait);
    wait = window.setTimeout(() => (prefs.js = text), 500);
  }
</script>

<label class="option">
  <span>{t('jsOn')}<small>{t('customJsAbout')}</small></span>
  <input type="checkbox" role="switch" bind:checked={prefs.scripts} />
</label>
{#if prefs.scripts}
  <label class="option">
    <span class="about"><small>{t('jsOnAbout')}</small></span>
    <textarea rows="6" spellcheck="false" autocapitalize="off" dir="ltr" aria-label={t('customJs')} placeholder={"document.querySelectorAll('details')\n  .forEach((d) => (d.open = true));"}
      value={prefs.js} oninput={(e) => type(e.currentTarget.value)}></textarea>
  </label>
{/if}

<style>
  .about {
    flex-basis: 100% !important;
  }
  textarea {
    width: 100%;
    margin: 0 !important;
    font: 13px/1.5 monospace;
    padding: 10px 12px;
    border: 0;
    border-radius: 12px;
    background: var(--m3-surface-container);
    color: var(--fg);
    resize: vertical;
  }
</style>
