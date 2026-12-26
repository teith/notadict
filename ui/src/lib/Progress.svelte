<script lang="ts">
  // What was looked up, by days, words and dictionaries.
  import { backend, type Dict } from './backend';
  import { keep, kept } from './favorites.svelte.ts';
  import { count, date, number, t } from './i18n';
  import DictIcon from './DictIcon.svelte';
  import Icon from './Icon.svelte';
  import { prefs } from './settings.svelte.ts';
  import { dueCount } from './learn.svelte';
  import { clearStats, dayOf, daysAgo, stats, statsCsv, streak } from './stats.svelte';

  let { dicts, dark, onopen, onreview, onsay }: { dicts: Dict[]; dark: boolean; onreview: () => void; onopen: (word: string, e?: Event) => void; onsay: (text: string) => void } = $props();

  const WEEKS = 16;
  let s = $derived(stats.now);
  let waiting = $derived(dueCount());
  // Weeks are columns, and the last one ends with Sunday after today.
  const ahead = (7 - new Date().getDay()) % 7;
  const grid = Array.from({ length: WEEKS * 7 }, (_, i) => daysAgo(WEEKS * 7 - 1 - i - ahead));
  const today = dayOf(new Date());
  let chosen = $state(today);

  const sum = (days: number, at: 0 | 1) => Array.from({ length: days }, (_, i) => s.days[dayOf(daysAgo(i))]?.[at] ?? 0).reduce((a, b) => a + b, 0);
  const looked = (d: Date) => s.days[dayOf(d)]?.[0] ?? 0;
  let most = $derived(Math.max(4, ...grid.map(looked)));
  const shade = (n: number) => (n ? 0.25 + 0.75 * Math.sqrt(n / most) : 0);
  const long = (d: Date) => date(d, { day: 'numeric', month: 'long' });
  const month = (d: Date) => date(d, { month: 'short' });
  /** Up to 12000 words. */
  let words = $derived(Object.entries(s.words));
  let ofDay = $derived(words.filter(([, [, first, last]]) => first === chosen || last === chosen).map(([w]) => w).reverse());
  let hard = $derived(words.filter((w) => w[1][0] >= 3).sort((a, b) => b[1][0] - a[1][0] || b[1][2] - a[1][2]).slice(0, 12));
  let used = $derived(dicts.filter((d) => s.dicts[d.id]).sort((a, b) => s.dicts[b.id] - s.dicts[a.id]).slice(0, 8));

  async function save() {
    if (await backend.save('words.csv', statsCsv(s)).catch(() => false)) onsay(t('saved'));
  }
  function clear() {
    if (confirm(t('statsClearAsk'))) clearStats();
  }
</script>

<h1>{t('progress')}</h1>
{#if waiting}
  <button class="review" onclick={onreview}><span>{count('reviewDue', waiting)}</span><b>{t('reviewStart')}</b></button>
{/if}
{#if !words.length}
  <p class="empty">{t(prefs.stats ? 'progressEmpty' : 'progressOff')}</p>
{:else}
  <div class="numbers">
    <p><b>{number(s.days[today]?.[0] ?? 0)}</b>{t('progressToday')}</p>
    <p><b>{number(sum(7, 0))}</b>{t('progressWeek')}</p>
    <p><b>{number(streak(s))}</b>{t('progressStreak')}</p>
    <p><b>{number(words.length)}</b>{t('progressAll')}</p>
  </div>

  <section class="calendar">
    <div class="months">{#each grid as d, i (i)}{#if i % 7 === 0 && d.getDate() <= 7}<span style:margin-inline-start={`${(i / 7 / WEEKS) * 100}%`}>{month(d)}</span>{/if}{/each}</div>
    <div class="grid">
      {#each Array(WEEKS) as _, w (w)}
        <div class="week">
          {#each grid.slice(w * 7, w * 7 + 7) as d (dayOf(d))}
            <button class={{ on: chosen === dayOf(d) }} disabled={dayOf(d) > today} aria-label={`${long(d)}: ${count('words', looked(d))}`} onclick={() => (chosen = dayOf(d))}><i style:opacity={shade(looked(d))}></i></button>
          {/each}
        </div>
      {/each}
    </div>
    <p class="day"><b>{chosen === today ? t('today') : long(grid.find((d) => dayOf(d) === chosen)!)}</b> {count('words', s.days[chosen]?.[0] ?? 0)}{#if s.days[chosen]?.[1]}, {t('progressNew', number(s.days[chosen][1]))}{/if}</p>
    {#if ofDay.length}<div class="pieces">{#each ofDay.slice(0, 40) as w (w)}<button onclick={(e) => onopen(w, e)}>{w}</button>{/each}</div>{/if}
  </section>

  {#if hard.length}
    <h2>{t('progressHard')}</h2>
    <section>
      {#each hard as [w, [n]] (w)}
        <div class="row">
          <button class="word" onclick={(e) => onopen(w, e)}>{w}<small>{count('times', n)}</small></button>
          <button class={['icon', { on: kept(w) }]} aria-label={t('favoritesAdd')} disabled={kept(w)} onclick={() => { keep(w); onsay(t('kept', w)); }}><Icon name="star" /></button>
        </div>
      {/each}
    </section>
  {/if}
  {#if used.length}
    <h2>{t('progressDicts')}</h2>
    <section class="used">
      {#each used as d (d.id)}
        <div class="dict">
          <DictIcon id={d.id} name={d.name} {dark} ready={d.state === 'ready'} />
          <div>
            <p><span>{d.name}</span><small>{count('times', s.dicts[d.id])}</small></p>
            <div class="track"><i style:width={`${(s.dicts[d.id] / s.dicts[used[0].id]) * 100}%`}></i></div>
          </div>
        </div>
      {/each}
    </section>
  {/if}
  <div class="tools"><button onclick={save}>{t('statsSave')}</button><button onclick={clear}>{t('statsClear')}</button></div>
  <p class="local">{t('progressLocal')}</p>
{/if}

<style>
  h1 {
    font-size: 26px;
    margin: 10px 24px 14px;
  }
  h2 {
    margin: 20px 24px 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--m3-primary);
  }
  .review {
    display: flex;
    align-items: center;
    width: calc(100% - 24px);
    min-height: 60px;
    margin: 0 12px 16px;
    padding: 8px 10px 8px 18px;
    border-radius: 20px;
    background: var(--m3-surface-high);
    text-align: left;
  }
  .review span {
    flex: 1;
    min-width: 0;
  }
  .review b {
    padding: 9px 18px;
    border-radius: 20px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 15px;
    font-weight: 600;
  }
  .empty,
  .local {
    color: var(--dim);
    text-align: center;
    line-height: 1.5;
  }
  .empty {
    margin: 14vh auto;
    padding: 0 40px;
    max-width: 380px;
  }
  .local {
    margin: 0 24px 24px;
    font-size: 13px;
  }
  .numbers {
    display: flex;
    margin: 0 12px 12px;
  }
  .numbers p {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0 4px;
    text-align: center;
    font-size: 12px;
    line-height: 1.25;
    color: var(--dim);
  }
  .numbers b {
    display: block;
    margin-bottom: 2px;
    font-size: 28px;
    line-height: 1.2;
    font-weight: 650;
    color: var(--accent);
  }
  section {
    margin: 0 12px;
    border-radius: 20px;
    background: var(--m3-surface-high);
    overflow: hidden;
  }
  .calendar {
    padding: 12px 14px 14px;
  }
  .months {
    position: relative;
    height: 1.5em;
    font-size: 12px;
    color: var(--dim);
  }
  .months span {
    position: absolute;
  }
  .grid {
    display: flex;
    margin: 0 -1.5px;
  }
  .week {
    flex: 1;
    min-width: 0;
  }
  .week button {
    display: block;
    position: relative;
    width: 100%;
    padding: 0 0 100%;
    opacity: 1;
  }
  .week button:disabled {
    visibility: hidden;
  }
  .week button::before,
  .week i {
    content: '';
    position: absolute;
    top: 1.5px;
    right: 1.5px;
    bottom: 1.5px;
    left: 1.5px;
    border-radius: 4px;
    background: var(--soft);
  }
  .week i {
    background: var(--accent);
  }
  .week .on::after {
    content: '';
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
    border: 2px solid var(--fg);
    border-radius: 6px;
  }
  .day {
    margin: 12px 2px 0;
    font-size: 14px;
    color: var(--dim);
  }
  .day b {
    margin-right: 4px;
    color: var(--fg);
  }
  .pieces {
    display: flex;
    flex-wrap: wrap;
    margin: 8px -3px -3px;
  }
  .pieces button {
    margin: 3px;
    min-height: 34px;
    max-width: 100%;
    padding: 4px 12px;
    border-radius: 17px;
    background: var(--soft);
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    align-items: center;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .word {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 6px 4px 6px 16px;
    text-align: left;
    overflow-wrap: anywhere;
  }
  small {
    margin-left: 12px;
    color: var(--dim);
    font-size: 13px;
    white-space: nowrap;
  }
  .row .icon {
    height: 44px;
    color: var(--dim);
  }
  .row .icon.on {
    color: var(--accent);
    opacity: 1;
  }
  .used {
    padding: 4px 16px;
  }
  .dict {
    display: flex;
    align-items: center;
    padding: 10px 0;
  }
  .dict > div {
    flex: 1;
    min-width: 0;
    margin-left: 12px;
  }
  .used p {
    display: flex;
    align-items: baseline;
    margin: 0 0 6px;
    font-size: 15px;
    line-height: 1.3;
  }
  /* Long names take up to three lines, the rest is cut. */
  .used span {
    flex: 1;
    min-width: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    word-break: break-word;
  }
  .track {
    height: 6px;
    border-radius: 3px;
    background: var(--soft);
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    min-width: 6px;
    border-radius: 3px;
    background: var(--accent);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    padding: 18px 16px 10px;
  }
  .tools button {
    min-height: 36px;
    padding: 0 14px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
  }
</style>
