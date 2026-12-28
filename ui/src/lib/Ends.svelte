<script lang="ts">
  // A button to the end of a long list, or back to its start: whichever way somebody scrolls.
  // It is there while the list moves and a little longer, so it never stays over the words.
  import { t } from './i18n';
  import Icon from './Icon.svelte';

  let { box, raised, onfar }: { box: HTMLElement; /** A message stands where the button would. */ raised: boolean; onfar: (by: -1 | 1) => void } = $props();

  let by = $state<-1 | 1>(1);
  let shown = $state(false);
  let hiding: ReturnType<typeof setTimeout> | undefined;

  function look() {
    const { scrollTop, scrollHeight, clientHeight } = box;
    clearTimeout(hiding);
    // Close to where it leads a finger is quicker.
    shown = scrollHeight > 3 * clientHeight && (by < 0 ? scrollTop : scrollHeight - clientHeight - scrollTop) > clientHeight;
    if (shown) hiding = setTimeout(() => (shown = false), 2500);
  }
  $effect(() => {
    const at = box;
    let last = at.scrollTop;
    const moved = () => {
      if (at.scrollTop !== last) by = at.scrollTop < last ? -1 : 1;
      last = at.scrollTop;
      look();
    };
    at.addEventListener('scroll', moved, { passive: true });
    // Once at the start, for otherwise nobody would know. The rows need a moment to come.
    const first = setTimeout(look, 400);
    return () => {
      at.removeEventListener('scroll', moved);
      clearTimeout(first);
      clearTimeout(hiding);
    };
  });
</script>

<button class={{ shown, raised }} tabindex={shown ? 0 : -1} aria-hidden={!shown} aria-label={t(by < 0 ? 'listStart' : 'listEnd')} onclick={() => onfar(by)}><Icon name={by < 0 ? 'prevDict' : 'nextDict'} /></button>

<style>
  /* In the middle: the buttons of the rows are at the side. */
  button {
    position: absolute;
    left: 50%;
    bottom: calc(var(--below) + 12px);
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    height: 48px;
    margin-left: -24px;
    border-radius: 16px;
    background: var(--m3-primary-container);
    color: var(--m3-on-primary-container);
    box-shadow: var(--bar-shadow);
    opacity: 0;
    visibility: hidden;
    transition: opacity 0.18s ease, visibility 0.18s;
  }
  .raised {
    bottom: calc(var(--below) + 68px);
  }
  .shown {
    opacity: 1;
    visibility: visible;
  }
  button:active {
    background: var(--m3-primary);
    color: var(--m3-on-primary);
  }
</style>
