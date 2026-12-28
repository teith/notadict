<script lang="ts">
  import { t } from '../i18n';
  import Icon from '../Icon.svelte';
  import type { Host } from './options.svelte.ts';
  let { host }: { host: Host } = $props();
</script>

<button class="option" onclick={host.ondicts}><span>{t('groupsManage')}<small>{t('groupsManageAbout')}</small></span><Icon name="forward" /></button>
