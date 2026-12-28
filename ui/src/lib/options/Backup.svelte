<script lang="ts">
  import { backend } from '../backend';
  import { pack, unpack } from '../backup';
  import { t } from '../i18n';
  import type { Host } from './options.svelte.ts';
  let { host }: { host: Host } = $props();

  let picker: HTMLInputElement;
  async function saveAll() {
    const name = `${__APP_NAME__} ${new Date().toISOString().slice(0, 10)}.json`;
    if (await pack().then((text) => backend.save(name, text)).catch(() => false)) host.onsay(t('saved'));
  }
  async function loadAll() {
    const text = await picker.files?.[0]?.text();
    picker.value = '';
    if (text === undefined || !confirm(t('backupAsk'))) return;
    // Everything on the screen comes from what was replaced.
    if (await unpack(text)) location.reload();
    else host.onsay(t('backupBad'));
  }
</script>

<div class="option">
  <span class="about"><small>{t('backupAbout')}</small></span>
  <button class="act" onclick={saveAll}>{t('save')}</button>
  <button class="act" onclick={() => picker.click()}>{t('backupLoad')}</button>
  <!-- Any file: Android has given such copies other types and names, like .json.txt. -->
  <input bind:this={picker} type="file" hidden onchange={loadAll} />
</div>

<style>
  .about {
    flex-basis: 100% !important;
  }
</style>
