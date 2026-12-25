<script lang="ts">
  import type { Snippet } from 'svelte';
  import { prefs } from './settings.svelte.ts';
  let { title = '', onclose, children }: { title?: string; onclose: () => void; children: Snippet } = $props();
  let sheet: HTMLElement;
  $effect(() => sheet.focus());

  // Pulled down by its top, it closes, as sheets of the system do.
  let from: number | undefined;
  let since = 0;
  let pulled = $state(0);
  let held = $state(false);
  function down(e: PointerEvent) {
    if (prefs.reader || !e.isPrimary || e.button) return;
    from = e.clientY;
    since = e.timeStamp;
    held = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (from !== undefined) pulled = Math.max(0, e.clientY - from);
  }
  function up(e: PointerEvent) {
    if (from === undefined) return;
    // A slow phone may tell of no movement in between.
    if (e.type === 'pointerup') move(e);
    from = undefined;
    held = false;
    const fast = pulled > 24 && pulled / (e.timeStamp - since) > 0.5;
    if (e.type === 'pointerup' && (pulled > Math.min(96, sheet.offsetHeight / 3) || fast)) onclose();
    else pulled = 0;
  }
</script>

<div class="shade" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class={['sheet', { held }]} bind:this={sheet} role="dialog" aria-modal="true" aria-label={title} tabindex="-1"
    style:transform={pulled ? `translateY(${pulled}px)` : null}>
    <div class="top" role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      {#if !prefs.reader}<i></i>{/if}
      {#if title}<h2 dir="auto">{title}</h2>{/if}
    </div>
    {@render children()}
  </div>
</div>

<style>
  .shade {
    position: fixed;
    inset: 0;
    z-index: 5;
    background: #0007;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    animation: fade 0.15s;
  }
  .sheet {
    width: 100%;
    max-width: 520px;
    max-height: 82%;
    overflow-y: auto;
    overscroll-behavior: contain;
    background: var(--m3-surface-container);
    border-radius: 28px 28px 0 0;
    padding: 0 0 12px;
    padding: 0 0 calc(12px + env(safe-area-inset-bottom));
    transition: transform 0.18s ease-out;
    animation: rise 0.18s ease-out;
    outline: 0;
  }
  .sheet.held {
    transition: none;
  }
  .top {
    position: sticky;
    top: 0;
    z-index: 1;
    min-height: 12px;
    padding-top: 12px;
    background: var(--m3-surface-container);
    touch-action: none;
  }
  i {
    display: block;
    width: 36px;
    height: 4px;
    margin: 0 auto;
    /* Room for a finger. */
    box-sizing: content-box;
    padding-bottom: 14px;
    border-radius: 2px;
    background-color: var(--m3-outline-variant);
    background-clip: content-box;
  }
  h2 {
    margin: 0;
    padding: 4px 24px 10px;
    font-size: 18px;
  }
  @media (min-width: 900px) {
    .shade {
      align-items: center;
    }
    .sheet {
      border-radius: 24px;
      max-width: 420px;
    }
  }
  @media (prefers-reduced-motion) {
    .shade,
    .sheet {
      animation: none;
    }
  }
  @keyframes fade {
    from {
      background: #0000;
    }
  }
  @keyframes rise {
    from {
      transform: translateY(40px);
      opacity: 0;
    }
  }
</style>
