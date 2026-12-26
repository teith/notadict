<script lang="ts">
  // A pull from the top of a scrolled page, which asks to look for changes.
  import { prefs } from './settings.svelte.ts';
  import Icon from './Icon.svelte';

  let { busy, onpull }: { busy: boolean; onpull: () => void } = $props();

  /** How far the circle has to come down. */
  const ENOUGH = 64;
  const REST = 52;
  let far = $state(0);
  let held = $state(false);
  /** The circle came by a pull; the button shows its work by itself. */
  let pulled = $state(false);
  $effect(() => {
    if (!busy) pulled = false;
  });
  let down = $derived(held ? far : pulled ? REST : 0);

  function listen(el: HTMLElement) {
    const box = el.closest('main')!;
    let x = 0, y = 0, ready = false;
    const start = (e: TouchEvent) => {
      // Rows are carried by their handles, also at the top.
      ready = !held && !busy && e.touches.length === 1 && box.scrollTop <= 0 && !(e.target as Element).closest('.grip, input, select');
      x = e.touches[0].clientX;
      y = e.touches[0].clientY;
      if (e.touches.length > 1) held = false;
    };
    const move = (e: TouchEvent) => {
      if (!ready && !held) return;
      const by = e.touches[0].clientY - y;
      if (!held) {
        // The first movement decides whether this is a pull or a scroll.
        ready = false;
        if (by <= 0 || by < Math.abs(e.touches[0].clientX - x) || !e.cancelable) return;
        held = true;
      }
      e.preventDefault();
      // It goes slower than the finger, and slower still near the end.
      far = Math.max(0, 110 * (1 - Math.exp(-by / 170)));
    };
    const end = (e: TouchEvent) => {
      ready = false;
      if (!held) return;
      held = false;
      if (e.type === 'touchend' && far >= ENOUGH) {
        pulled = true;
        if (!prefs.reader) navigator.vibrate?.(10);
        onpull();
      }
    };
    box.addEventListener('touchstart', start, { passive: true });
    box.addEventListener('touchmove', move, { passive: false });
    box.addEventListener('touchend', end);
    box.addEventListener('touchcancel', end);
    return () => {
      box.removeEventListener('touchstart', start);
      box.removeEventListener('touchmove', move);
      box.removeEventListener('touchend', end);
      box.removeEventListener('touchcancel', end);
    };
  }
</script>

<div class="pull" {@attach listen} aria-hidden="true">
  <span class={{ held, ready: held && far >= ENOUGH, shown: down > 0 }} style:transform={`translateY(${down - 48}px)`}>
    <i class={{ spin: pulled }} style:transform={held ? `rotate(${far * 4}deg)` : null}><Icon name="refresh" /></i>
  </span>
</div>

<style>
  .pull {
    position: sticky;
    /* The room for the bars, a padding of the page, is counted already. */
    top: 0;
    z-index: 3;
    height: 0;
    pointer-events: none;
  }
  span {
    position: absolute;
    top: 0;
    left: 50%;
    margin-left: -20px;
    width: 40px;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 20px;
    background: var(--m3-surface-highest);
    box-shadow: var(--shadow);
    color: var(--dim);
    opacity: 0;
    transition: transform 0.2s ease-out, opacity 0.2s ease-out, color 0.15s;
  }
  .held {
    transition: opacity 0.1s, color 0.15s;
  }
  .shown {
    opacity: 1;
  }
  .ready {
    color: var(--accent);
  }
  i {
    display: block;
  }
  i :global(svg) {
    width: 22px;
    height: 22px;
  }
</style>
