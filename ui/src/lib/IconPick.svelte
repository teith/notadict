<script lang="ts">
  // The icon of a dictionary, and another one in its place.
  import type { Dict } from './backend';
  import DictIcon from './DictIcon.svelte';
  import { t } from './i18n';
  import { dropIcon, ownIcon, takeIcon } from './own-icons.svelte.ts';
  import { painted } from './settings.svelte.ts';

  let { dict, onsay }: { dict: Dict; onsay: (text: string) => void } = $props();

  let picker: HTMLInputElement;
  async function take() {
    const file = picker.files?.[0];
    picker.value = '';
    if (file) await takeIcon(dict.id, file).catch(() => onsay(t('iconBad')));
  }
</script>

<div>
  <DictIcon id={dict.id} name={dict.name} dark={painted.theme === 'dark'} ready={dict.state === 'ready'} size={32} />
  <button class="pick" onclick={() => picker.click()}>{t('iconPick')}</button>
  {#if ownIcon(dict.id)}<button onclick={() => dropIcon(dict.id)}>{t('iconReset')}</button>{/if}
  <input bind:this={picker} type="file" accept="image/*" hidden onchange={take} />
</div>

<style>
  div {
    display: flex;
    align-items: center;
    padding: 4px 16px 4px 24px;
  }
  button {
    min-height: 44px;
    padding: 0 8px;
    color: var(--accent);
    font-size: 15px;
    font-weight: 500;
  }
  .pick {
    flex: 1;
    padding-left: 14px;
    text-align: left;
  }
</style>
