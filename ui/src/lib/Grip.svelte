<script lang="ts" module>
  /** Where the arrow points: away from the edge that the window stands at. */
  export const ways = { top: 'M4 3l14 4 14-4', bottom: 'M4 7l14-4 14 4' };
</script>

<script lang="ts">
  // The strip a popup is held by. A touch moves the window to the other side of
  // the screen; a finger that drags it is followed by the system, see Windows.kt.
  import { backend } from './backend';
  import { t } from './i18n';
  import { prefs } from './settings.svelte.ts';

  let { side = $bindable() }: { side: 'top' | 'bottom' } = $props();
  function dock(top: boolean) {
    side = top ? 'top' : 'bottom';
    backend.dock(top, !prefs.reader);
  }
  Object.assign(window, { dockPopup: dock });
</script>

<button aria-label={t(side === 'top' ? 'popupDown' : 'popupUp')} onclick={() => dock(side !== 'top')}>
  <svg viewBox="0 0 36 10" aria-hidden="true"><path d={ways[side]} /></svg>
</button>

<style>
  button {
    /* Bars that hide go behind it. */
    position: relative;
    z-index: 4;
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 100%;
    /* The same as in Windows.kt. */
    height: 26px;
    margin-bottom: -6px;
    color: var(--dim);
    touch-action: none;
  }
  button:active {
    color: var(--accent);
  }
  svg {
    width: 36px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
