<script lang="ts">
  // Which tabs to close: those that nobody has looked at for some time, all but one, or all.
  import { number, t } from './i18n';
  import { prefs } from './settings.svelte.ts';
  import { dayOf, daysAgo, stats } from './stats.svelte.ts';
  import type { Tab } from './tabs';

  let { tabs, tab, onclose }: { tabs: Tab[]; /** The one being read. */ tab: number; onclose: (gone: Tab[]) => void } = $props();

  const today = dayOf(new Date());
  /** Tabs from before their days were written down: the word was looked up on a known day, or never if it only waited. */
  const seen = (x: Tab) => x.used ?? (prefs.stats ? stats.now.words[x.word]?.[2] ?? 0 : today);
  const idle = (days: number) => tabs.filter((x) => x.id !== tab && seen(x) <= dayOf(daysAgo(days)));

  let current = $derived(tabs.find((x) => x.id === tab));
  let rows = $derived.by(() => {
    const all: [string, Tab[]][] = [[t('tabsIdleDay'), idle(1)], [t('tabsIdleWeek'), idle(7)], [t('tabsIdleMonth'), idle(30)]];
    if (current) all.push([t('tabsOthers', current.word), tabs.filter((x) => x !== current)]);
    return [...all.filter(([, some]) => some.length), [t('tabsCloseAll'), tabs] as [string, Tab[]]];
  });
</script>

{#each rows as [name, some] (name)}
  <button onclick={() => onclose(some)}>
    <span>{name}{#if some !== tabs}<small dir="auto">{some.slice(0, 12).map((x) => x.word).join(', ')}</small>{/if}</span><b>{number(some.length)}</b>
  </button>
{/each}

<style>
  button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 52px;
    padding: 8px 24px;
    text-align: left;
  }
  button:active {
    background: var(--soft);
  }
  span {
    flex: 1;
    min-width: 0;
  }
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    color: var(--dim);
  }
  b {
    margin-left: 14px;
    color: var(--dim);
    font-weight: 600;
  }
</style>
