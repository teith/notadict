<script lang="ts">
  import { backend } from '../backend';
  import { t } from '../i18n';
  import { prefs } from '../settings.svelte.ts';

  function set(to: number) {
    prefs.tickPower = to;
    if (to) backend.tick(to);
  }
</script>

<label class="option">
  <span>{t('setTick')}<small>{t('setTickAbout')}</small></span><output>{prefs.tickPower ? `${prefs.tickPower}%` : t('off')}</output>
  <input type="range" min="0" max="100" step="5" value={prefs.tickPower} oninput={(e) => set(Number(e.currentTarget.value))} />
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
