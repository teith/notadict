<script lang="ts">
  // The bars are arranged on small pictures of the screens they stand on:
  // a button is pressed or dragged right where it will be.
  import { arrange, bar, buttons, places, type ButtonId, type Place } from './bars.svelte';
  import { fit } from './fit';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { language } from './language.svelte';
  import { panelOn, prefs } from './settings.svelte.ts';

  /** Why a button is not seen for now. */
  const idle = (place: Place, id: ButtonId) =>
    id === 'groups' && place === 'top' && !prefs.groups.length && !prefs.inLang ? 'barGroups' : id === 'words' && !panelOn() ? 'barPanelOff' : undefined;
  /** The button that was pressed. Without `id` it was the plus of the bar. */
  let chosen = $state.raw<{ place: Place; id?: ButtonId }>();
  let list = $derived(chosen ? bar(chosen.place) : []);
  let at = $derived(chosen?.id ? list.indexOf(chosen.id) : -1);

  const name = (id: ButtonId) => t(buttons[id][1]);
  const isFull = (place: Place) => bar(place).length >= places[place].most;
  const isLocked = (place: Place, id: ButtonId) => places[place].locked.includes(id);
  const other = (place: Place): Place | undefined => ({ top: 'bottom', bottom: 'top', main: undefined } as const)[place];
  /** What the bar can take: not what is already around the article. */
  const free = (place: Place) => {
    const beside = other(place);
    return places[place].offer.filter((id) => !bar(place).includes(id) && !(beside && bar(beside).includes(id)));
  };
  const accepts = (from: Place, to: Place, id: ButtonId) =>
    from === to || (other(from) === to && !isLocked(from, id) && !isFull(to) && places[to].offer.includes(id) && !bar(to).includes(id));

  /** `index` is the place among the other buttons. */
  function put(id: ButtonId, from: Place, to: Place, index: number) {
    const rest = bar(to).filter((x) => x !== id);
    if (from !== to) arrange(from, bar(from).filter((x) => x !== id));
    arrange(to, [...rest.slice(0, index), id, ...rest.slice(index)]);
    chosen = { place: to, id };
  }
  function add(place: Place, id: ButtonId) {
    const now = bar(place);
    // The menu stays at the edge, where it is looked for.
    put(id, place, place, now[now.length - 1] === 'more' ? now.length - 1 : now.length);
  }
  function remove(place: Place, id: ButtonId) {
    arrange(place, bar(place).filter((x) => x !== id));
    chosen = undefined;
  }

  // ---- dragging

  let held = $state.raw<{ place: Place; id: ButtonId; x: number; y: number }>();
  let shift = $state.raw<{ x: number; y: number }>();
  let goal = $state.raw<{ place: Place; index: number }>();
  let screens: HTMLElement;

  function down(e: PointerEvent, place: Place, id: ButtonId) {
    if (e.button) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    held = { place, id, x: e.clientX, y: e.clientY };
    shift = goal = undefined;
  }
  function move(e: PointerEvent) {
    if (!held) return;
    const { place, id, x, y } = held;
    if (!shift && Math.abs(e.clientX - x) + Math.abs(e.clientY - y) < 8) return;
    shift = { x: e.clientX - x, y: e.clientY - y };
    goal = undefined;
    for (const el of screens.querySelectorAll<HTMLElement>('[data-bar]')) {
      const box = el.getBoundingClientRect();
      const to = el.dataset.bar as Place;
      if (e.clientY < box.top - 20 || e.clientY > box.bottom + 20 || !accepts(place, to, id)) continue;
      const rest = [...el.querySelectorAll<HTMLElement>('[data-id]')].filter((b) => b.dataset.id !== id);
      const before = rest.filter((b) => {
        const r = b.getBoundingClientRect();
        const middle = (r.left + r.right) / 2;
        return language.rtl ? middle > e.clientX : middle < e.clientX;
      });
      goal = { place: to, index: before.length };
    }
  }
  function up(e: PointerEvent) {
    if (!held) return;
    const { place, id } = held;
    if (e.type === 'pointerup') {
      if (shift && goal) put(id, place, goal.place, goal.index);
      else if (!shift) press(place, id);
    }
    held = shift = goal = undefined;
  }
  const press = (place: Place, id?: ButtonId) => (chosen = chosen?.place === place && chosen.id === id ? undefined : { place, id });
  /** Where the line that shows the new place stands: before this button or after the last one. */
  function edge(place: Place, id: ButtonId) {
    if (goal?.place !== place) return '';
    const rest = bar(place).filter((x) => x !== held?.id);
    return rest[goal.index] === id ? 'before' : goal.index === rest.length && rest[rest.length - 1] === id ? 'after' : '';
  }
  function fitted(el: HTMLElement) {
    void [bar('main'), bar('bottom'), prefs.captions, language.code];
    fit(el);
  }
</script>

{#snippet piece(place: Place, id: ButtonId)}
  {const mine = $derived(held?.place === place && held.id === id && !!shift)}
  <button class={['piece', edge(place, id), { chosen: chosen?.place === place && chosen.id === id, held: mine, any: id === 'prev' || id === 'next', idle: idle(place, id) }]}
    data-id={id} aria-label={name(id)} aria-pressed={chosen?.place === place && chosen.id === id} style:transform={mine ? `translate(${shift!.x}px, ${shift!.y}px)` : null}
    onpointerdown={(e) => down(e, place, id)} onpointermove={move} onpointerup={up} onpointercancel={up}
    onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); press(place, id); } }}>
    <i><Icon name={buttons[id][0]} /></i>{#if place !== 'top' && prefs.captions}<small data-cap={id === 'prev' || id === 'next' ? 'any' : ''}>{t(buttons[id][2])}</small>{/if}
  </button>
{/snippet}
{#snippet plus(place: Place)}
  {#if !isFull(place) || (chosen?.place === place && !chosen.id)}
    <button class={['plus', { chosen: chosen?.place === place && !chosen.id }]} aria-label={t('barMore')} aria-expanded={chosen?.place === place && !chosen.id} onclick={() => press(place)}><i><Icon name="plus" /></i></button>
  {/if}
{/snippet}
{#snippet panel(mine: Place[])}
  {#if chosen && mine.includes(chosen.place)}
    {const { place, id } = $derived(chosen)}
    {const beside = $derived(other(place))}
    <div class="panel">
      {#if id}
        <p><b>{name(id)}</b>{#if idle(place, id)}<small>{t(idle(place, id)!)}</small>{:else if isLocked(place, id)}<small>{t('barLocked', name(id))}</small>{/if}</p>
        <div class="acts">
          <button aria-label={t('barLeft')} disabled={at <= 0} onclick={() => put(id, place, place, at - 1)}><Icon name="back" /></button>
          <button aria-label={t('barRight')} disabled={at === list.length - 1} onclick={() => put(id, place, place, at + 1)}><Icon name="forward" /></button>
          {#if beside && accepts(place, beside, id)}
            <button onclick={() => put(id, place, beside, beside === 'bottom' ? bar(beside).length - 1 : bar(beside).length)}><Icon name={beside === 'top' ? 'up' : 'down'} />{t(beside === 'top' ? 'pageUpShort' : 'pageDownShort')}</button>
          {/if}
          {#if !isLocked(place, id)}<button class="bad" onclick={() => remove(place, id)}><Icon name="close" />{t('barTake')}</button>{/if}
        </div>
      {:else}
        <p><b>{t('barMore')}</b>{#if isFull(place)}<small>{t('barFull')}</small>{/if}</p>
        <div class="acts">
          {#each free(place) as x (x)}<button disabled={isFull(place)} onclick={() => add(place, x)}><Icon name={buttons[x][0]} />{name(x)}</button>{/each}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

<p class="hint">{t('barHint')}</p>
<div bind:this={screens}>
  <h2>{t('barWhereWord')}</h2>
  <div class="screen">
    <div class="pill" data-bar="top"><Icon name="back" /><b class="word">{t('helpWord')}</b>{#each bar('top') as id (id)}{@render piece('top', id)}{/each}{@render plus('top')}</div>
    <div class="text" aria-hidden="true"><i></i><i></i><i></i></div>
    <div class={['foot', { bold: !prefs.captions }]} data-bar="bottom" {@attach fitted}>{#each bar('bottom') as id (id)}{@render piece('bottom', id)}{/each}{@render plus('bottom')}</div>
  </div>
  {@render panel(['top', 'bottom'])}

  <h2>{t('barWhereMain')}</h2>
  <p class="hint kept">{t('barKept', t('moreShort'))}</p>
  <div class="screen">
    <div class="text" aria-hidden="true"><i class="title"></i><i></i></div>
    <div class={['foot', { bold: !prefs.captions }]} data-bar="main" {@attach fitted}>{#each bar('main') as id (id)}{@render piece('main', id)}{/each}{@render plus('main')}</div>
  </div>
  {@render panel(['main'])}
</div>

<label class="captions"><span>{t('barCaptions')}</span><input type="checkbox" role="switch" bind:checked={prefs.captions} /></label>
{#if Object.keys(prefs.bars).length}<button class="plain" onclick={() => { prefs.bars = {}; chosen = undefined; }}>{t('barReset')}</button>{/if}

<style>
  .hint {
    margin: 2px 24px 0;
    color: var(--dim);
    font-size: 14px;
  }
  .kept {
    margin: -4px 24px 8px;
  }
  h2 {
    margin: 16px 24px 8px;
    font-size: 15px;
    font-weight: 600;
  }
  .screen {
    margin: 0 10px;
    border: 1.5px solid var(--off);
    border-radius: 22px;
    background: var(--bg);
  }
  .pill {
    display: flex;
    align-items: center;
    height: 48px;
    margin: 8px 8px 0;
    padding: 0 6px 0 10px;
    border-radius: 24px;
    background: var(--m3-surface-high);
    color: var(--dim);
  }
  .word {
    flex: 1;
    min-width: 0;
    padding-left: 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg);
    font-size: 18px;
    font-weight: 400;
  }
  .text {
    padding: 16px 20px 18px;
  }
  .text i {
    display: block;
    height: 7px;
    width: 88%;
    margin-bottom: 9px;
    border-radius: 4px;
    background: var(--soft);
  }
  .text i:last-child {
    width: 60%;
    margin-bottom: 0;
  }
  .text .title {
    width: 38%;
    height: 14px;
    border-radius: 7px;
  }
  .foot {
    display: flex;
    align-items: center;
    min-height: 58px;
    margin: 0 8px 8px;
    padding: 2px 4px;
    border-radius: 26px;
    background: var(--m3-surface-high);
  }
  .piece {
    position: relative;
    flex: 1;
    min-width: 0;
    height: 52px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--fg);
    touch-action: none;
    cursor: grab;
  }
  .pill .piece {
    flex: 0 0 44px;
    height: 44px;
  }
  .piece i {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 48px;
    max-width: 100%;
    height: 28px;
    border-radius: 14px;
  }
  .pill .piece i {
    width: 40px;
    height: 40px;
    border-radius: 20px;
  }
  .bold i {
    height: 40px;
    border-radius: 20px;
  }
  .piece small {
    max-width: calc(100% - 4px);
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: inherit;
    line-height: 1.3;
    font-weight: 500;
  }
  /* Every button is as wide as its caption needs, and what is left is shared. */
  .snug .piece {
    flex: 1 1 auto;
    padding: 0 3px;
  }
  .snug .any {
    flex-basis: 40px;
    width: 40px;
  }
  .snug .piece i {
    width: 34px;
  }
  .snug .piece small {
    max-width: 100%;
  }
  .idle {
    opacity: 0.45;
  }
  .chosen i {
    background: var(--accent);
    color: var(--on-accent);
  }
  .held {
    z-index: 4;
    opacity: 0.85;
  }
  .held i {
    background: var(--accent);
    color: var(--on-accent);
  }
  .before::before,
  .after::after {
    content: '';
    position: absolute;
    top: 4px;
    bottom: 4px;
    width: 3px;
    border-radius: 2px;
    background: var(--accent);
  }
  .before::before {
    left: -2px;
  }
  .after::after {
    right: -2px;
  }
  .plus {
    flex: none;
    width: 40px;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
  }
  .plus i {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: 1.5px dashed var(--accent);
    border-radius: 15px;
  }
  .plus :global(svg) {
    width: 18px;
    height: 18px;
  }
  .panel {
    margin: 8px 10px 0;
    padding: 12px 10px 8px 14px;
    border-radius: 18px;
    background: var(--card);
    box-shadow: var(--shadow);
  }
  .panel p {
    margin: 0 0 6px;
  }
  .panel small {
    display: block;
    color: var(--dim);
    font-size: 13px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
  }
  .acts button {
    display: flex;
    align-items: center;
    min-height: 42px;
    margin: 0 6px 6px 0;
    padding: 4px 13px;
    border-radius: 21px;
    background: var(--soft);
    font-size: 15px;
    text-align: left;
  }
  .acts :global(svg) {
    width: 20px;
    height: 20px;
  }
  .acts button:not([aria-label]) :global(svg) {
    margin-right: 7px;
  }
  .acts .bad {
    color: var(--bad);
  }
  .captions {
    display: flex;
    align-items: center;
    min-height: 54px;
    margin: 18px 10px 0;
    padding: 0 14px;
    border-radius: 18px;
    background: var(--card);
    box-shadow: var(--shadow);
  }
  .captions span {
    flex: 1;
  }
  .plain {
    display: block;
    margin: 16px auto 0;
  }
  .captions:last-child,
  .plain:last-child {
    margin-bottom: 28px;
  }
</style>
