<script lang="ts">
  // The whole app in five lines.
  import { t, type Key } from './i18n';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';
  import { prefs } from './settings.svelte.ts';

  let { onclose }: { onclose: () => void } = $props();
  const lines: [IconName, Key, Key][] = $derived([
    ['search', 'helpType', 'helpTypeAbout'],
    ...(prefs.tapWord ? [['touch', 'helpTap', 'helpTapAbout'] as [IconName, Key, Key]] : []),
    prefs.holdTab ? ['plus', 'helpHold', 'helpHoldAbout'] : prefs.holdBrief ? ['touch', 'helpHold', 'setHoldBriefAbout'] : ['touch', 'helpHold', 'helpHoldSelect'],
    ...(prefs.swipeTab ? [['plus', 'setSwipeTab', 'setSwipeTabAbout'] as [IconName, Key, Key]] : []),
    ['back', 'helpBack', 'helpBackAbout'],
    ['more', 'helpMore', 'helpMoreAbout'],
  ]);
</script>

<ul>
  {#each lines as [icon, name, about] (name)}
    <li><i><Icon name={icon} /></i><span><b>{t(name)}</b>{t(about)}</span></li>
  {/each}
</ul>
<button class="primary" onclick={onclose}>{t('helpDone')}</button>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0 24px;
  }
  li {
    display: flex;
    margin-bottom: 14px;
  }
  i {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    margin-right: 14px;
    border-radius: 20px;
    background: var(--soft);
    color: var(--accent);
  }
  span {
    flex: 1;
    min-width: 0;
    color: var(--dim);
    font-size: 15px;
  }
  b {
    display: block;
    color: var(--fg);
    font-size: 16px;
  }
  .primary {
    display: block;
    margin: 4px 24px 8px;
    width: calc(100% - 48px);
  }
</style>
