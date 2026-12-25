<script lang="ts">
  import { t } from '../i18n';
  import { prefs } from '../settings.svelte.ts';
  import ThemeSwitch from './ThemeSwitch.svelte';

  let theme = $state<'light' | 'dark'>(document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light');
</script>

<ThemeSwitch bind:theme />
<label class="option">
  <span><small>{t('customCssAbout')}</small></span>
  <textarea rows="5" spellcheck="false" autocapitalize="off" aria-label={t('customCss')} placeholder={'.heads h3 { font-size: 1.6em }\na { color: #304ffe }'}
    bind:value={prefs[theme === 'light' ? 'cssLight' : 'cssDark']}></textarea>
</label>

<style>
  span {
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
