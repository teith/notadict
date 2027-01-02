<script lang="ts">
  // Open words as cards or as a list. Swiping one aside closes it.
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { prefs } from './settings.svelte.ts';
  import type { Tab } from './tabs';

  let { tabs, tab, onseen, onopen, onclose, onnew }: {
    tabs: Tab[];
    /** The one being read. */
    tab: number;
    /** Those on the screen, whenever it comes to rest. */
    onseen: (t: Tab[]) => void;
    onopen: (t: Tab) => void;
    onclose: (t: Tab) => void;
    onnew: () => void;
  } = $props();

  let grid: HTMLElement;
  $effect(() => {
    void tabs.length;
    void prefs.tabsAll;
    const box = grid.parentElement!;
    let resting = 0;
    const rest = (ms: number) => {
      clearTimeout(resting);
      resting = window.setTimeout(() => {
        const cards = grid.querySelectorAll<HTMLElement>('.card');
        onseen(tabs.filter((_, i) => {
          const r = cards[i]?.getBoundingClientRect();
          return r && r.bottom > 0 && r.top < innerHeight;
        }));
      }, ms);
    };
    const scrolled = () => rest(150);
    box.addEventListener('scroll', scrolled, { passive: true });
    rest(0);
    return () => {
      clearTimeout(resting);
      box.removeEventListener('scroll', scrolled);
    };
  });

  let held = $state(0);
  let shift = $state(0);
  let start = { x: 0, y: 0 };
  let moved = false;

  function down(e: PointerEvent, id: number) {
    held = id;
    shift = 0;
    moved = false;
    start = { x: e.clientX, y: e.clientY };
  }
  function move(e: PointerEvent) {
    // Screens of electronic ink cannot keep up with a finger.
    if (!held || prefs.reader) return;
    const x = e.clientX - start.x;
    if (!moved && Math.abs(x) > 10) {
      moved = true;
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }
    if (moved) shift = x;
  }
  function up(e: PointerEvent, item: Tab) {
    // On a busy phone a quick swipe ends before its movement is reported.
    move(e);
    const away = held && Math.abs(shift) > 90;
    held = 0;
    shift = 0;
    if (away) onclose(item);
  }
</script>

<div bind:this={grid} class={['grid', { list: prefs.tabsAll === 'list' }]}>
  {#each tabs as item (item.id)}
    <div class={['card', { on: item.id === tab, held: held === item.id }]} style:transform={held === item.id && shift ? `translateX(${shift}px)${prefs.tabsAll === 'list' ? '' : ` rotate(${shift / 40}deg)`}` : null}
      style:opacity={held === item.id ? Math.max(0.2, 1 - Math.abs(shift) / 260) : null} role="presentation"
      onpointerdown={(e) => down(e, item.id)} onpointermove={move} onpointerup={(e) => up(e, item)} onpointercancel={() => { held = 0; shift = 0; }}>
      <button class="open" onclick={() => !moved && onopen(item)}><b dir="auto">{item.word}</b><span>{item.gist ?? ''}</span><small dir="auto">{item.dict ?? ''}</small></button>
      <button class="icon" aria-label={t('tabClose', item.word)} onclick={() => onclose(item)}><Icon name="close" /></button>
    </div>
  {/each}
  <button class="new" onclick={onnew}><Icon name="plus" />{t('tabNew')}</button>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    grid-gap: 12px;
    padding: 4px 14px 24px;
    overflow-x: hidden;
  }
  .card,
  .new {
    position: relative;
    height: 168px;
    border-radius: 18px;
  }
  .card {
    background: var(--card);
    box-shadow: var(--shadow);
    touch-action: pan-y;
    transition: transform 0.18s, opacity 0.18s;
  }
  .card.held {
    transition: none;
    z-index: 1;
  }
  .card.on {
    box-shadow: 0 0 0 2.5px var(--accent);
  }
  .open {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    width: 100%;
    height: 100%;
    padding: 14px 14px 12px;
    text-align: left;
    border-radius: inherit;
  }
  b {
    font-size: 19px;
    line-height: 1.25;
    padding-right: 26px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .open span {
    flex: 1;
    min-height: 0;
    margin: 5px 0;
    overflow: hidden;
    font-size: 14px;
    line-height: 1.35;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }
  .card .icon {
    position: absolute;
    top: 2px;
    right: 0;
    width: 44px;
    height: 44px;
    color: var(--dim);
  }
  .new {
    display: flex;
    flex-direction: column;
    font-size: 14px;
    align-items: center;
    justify-content: center;
    border: 2px dashed var(--off);
    color: var(--dim);
  }
  .list {
    grid-template-columns: minmax(0, 1fr);
    grid-gap: 8px;
  }
  .list .card {
    height: 66px;
  }
  .list .new {
    flex-direction: row;
    height: 52px;
  }
  .list .new :global(svg) {
    margin-right: 8px;
  }
  /* The word and its dictionary, then how the article begins. */
  .list .open {
    display: grid;
    grid-template-columns: minmax(0, 1fr) fit-content(40%);
    align-content: center;
    align-items: baseline;
    padding: 0 48px 0 16px;
  }
  .list b {
    font-size: 17px;
    padding-right: 10px;
  }
  .list .open span {
    grid-area: 2 / 1 / 3 / 3;
    margin: 2px 0 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .list small {
    grid-area: 1 / 2 / 2 / 3;
  }
  .list .card .icon {
    top: 11px;
    right: 2px;
  }
</style>
