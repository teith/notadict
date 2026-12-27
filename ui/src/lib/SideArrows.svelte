<script lang="ts">
  // Turning pages with thumbs: a button at each side of the screen, for those who cannot or do not want to swipe.
  import { t } from './i18n';
  import Icon from './Icon.svelte';

  let { by, off, onturn, onfar }: { by: 'pages' | 'dicts'; off: boolean; onturn: (by: -1 | 1) => void; /** After a long press: as far as it goes. */ onfar: (by: -1 | 1) => void } = $props();
</script>

<button class="up" disabled={off} aria-label={t(by === 'dicts' ? 'previousDict' : 'pageUp')} onclick={() => onturn(-1)} oncontextmenu={(e) => (e.preventDefault(), onfar(-1))}><i><Icon name={by === 'dicts' ? 'prevDict' : 'up'} /></i></button>
<button class="down" disabled={off} aria-label={t(by === 'dicts' ? 'nextDict' : 'pageDown')} onclick={() => onturn(1)} oncontextmenu={(e) => (e.preventDefault(), onfar(1))}><i><Icon name={by === 'dicts' ? 'nextDict' : 'down'} /></i></button>

<style>
  /* What is pressed is taller than what is seen, but no wider: words are beside it. */
  button {
    position: absolute;
    bottom: 26%;
    z-index: 2;
    width: 30px;
    height: 120px;
    display: flex;
    align-items: center;
  }
  .up {
    left: 0;
    left: var(--words, 0);
  }
  .down {
    right: 0;
  }
  i {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 76px;
    border: 1px solid var(--off);
    background: var(--card);
    color: var(--accent);
  }
  .up i {
    border-left: 0;
    border-radius: 0 14px 14px 0;
  }
  .down i {
    margin-left: auto;
    border-right: 0;
    border-radius: 14px 0 0 14px;
  }
  i :global(svg) {
    width: 22px;
    height: 22px;
  }
  button:active i {
    background: var(--accent);
    color: var(--on-accent);
  }
</style>
