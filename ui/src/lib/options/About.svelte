<script lang="ts">
  import { backend } from '../backend';
  import { t } from '../i18n';
  import Icon from '../Icon.svelte';

  const source = 'https://github.com/teith/notadict';
  let licences = $state('');
  async function load() {
    // Not in the script of the app: it is long, and seldom read.
    licences ||= await fetch('licenses.txt').then((r) => r.text()).catch(String);
  }
</script>

<p class="option"><span>{__APP_NAME__} {__APP_VERSION__}{__TRIAL__ && ` (${__TRIAL__})`}<small>{t('aboutLicence')}</small></span></p>
<button class="option" onclick={() => backend.open(source)}><span>{t('aboutSource')}<small dir="ltr">{source.slice(8)}</small></span><Icon name="forward" /></button>
<details ontoggle={load}>
  <summary class="option"><span>{t('aboutLicences')}</span></summary>
  {#if licences}<pre dir="ltr">{licences}</pre>{/if}
</details>

<style>
  p {
    margin: 0;
  }
  pre {
    margin: 0;
    padding: 0 16px 16px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--dim);
    font-size: 12px;
  }
</style>
