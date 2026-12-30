<script lang="ts">
  // Settings in cards. Those that draw a card of their own come under their names, some others under a common one.
  import { t } from '../i18n';
  import Picker from '../Picker.svelte';
  import { prefs } from '../settings.svelte.ts';
  import { aboutOf, type Host, type Option } from './options.svelte.ts';

  /** `found`: these come from the search, out of their places, so only cards that need a name have one. */
  let { options, host, found = false }: { options: Option[]; host: Host; found?: boolean } = $props();

  const isBlock = (o: Option) => o.kind === 'view' && !!o.block;
  let cards = $derived.by(() => {
    const all: Option[][] = [];
    for (const o of options) {
      const last = all[all.length - 1];
      if (last && !isBlock(o) && !isBlock(last[0]) && (found || o.head === last[0].head)) last.push(o);
      else all.push([o]);
    }
    return all;
  });
  const set = (key: string, value: unknown) => ((prefs as Record<string, unknown>)[key] = value);
</script>

{#each cards as card (card[0].name)}
  {const head = $derived(isBlock(card[0]) ? card[0].name : found ? undefined : card[0].head)}
  {#if head}<h3>{t(head)}</h3>{/if}
  <section class={['grouped', { apart: !head }]}>
    {#each card as o (o.name)}
      {#if o.kind === 'view'}
        <o.view {host} />
      {:else if o.kind === 'choose'}
        <Picker
          label={t(o.name)}
          about={aboutOf(o) ? t(aboutOf(o)!) : undefined}
          value={o.now?.() ?? prefs[o.key]}
          choices={o.choices()}
          onchange={(v) => (o.set ?? ((to) => set(o.key, to)))(v)}
        />
      {:else}
        <label class="option">
          <span>{t(o.name)}{#if aboutOf(o)}<small>{t(aboutOf(o)!)}</small>{/if}</span>
          <input type="checkbox" role="switch" checked={o.now?.() ?? prefs[o.key]} onchange={(e) => (o.set ?? ((on) => set(o.key, on)))(e.currentTarget.checked)} />
        </label>
      {/if}
    {/each}
  </section>
{/each}

<style>
  h3 {
    margin: 18px 24px 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--m3-primary);
    letter-spacing: 0.01em;
  }
  /* Android 16 / Material 3 Expressive grouped settings rows */
  section {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
    margin: 0 12px 12px;
  }
  /* Without a name only the gap tells it from the card before. */
  section + .apart {
    margin-top: 24px;
  }
  /* One row, also for the components in this folder. */
  section > :global(*) {
    border-radius: var(--group-inner);
    background: var(--m3-surface-high);
    transition: background-color 0.2s ease;
  }
  section > :global(:first-child) {
    border-top-left-radius: var(--group-outer);
    border-top-right-radius: var(--group-outer);
  }
  section > :global(:last-child) {
    border-bottom-left-radius: var(--group-outer);
    border-bottom-right-radius: var(--group-outer);
  }
  section > :global(:only-child) {
    border-radius: var(--group-outer);
  }
  section :global(.option) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    width: 100%;
    min-height: 60px;
    padding: 10px 16px;
    text-align: left;
  }
  section > :global(details) > :global(.option) {
    background: transparent;
    border-radius: inherit;
  }
  /* With large letters what is on the right goes to the next line. */
  section :global(.option > span) {
    flex: 1 1 6em;
    min-width: 0;
    word-break: break-word;
  }
  section :global(.option small) {
    display: block;
    margin-top: 2px;
    color: var(--dim);
    font-size: 13px;
  }
  section :global(.option .act) {
    min-height: 36px;
    margin: 0;
    padding: 6px 14px;
    border-radius: 12px;
    border: 1px solid var(--m3-outline-variant);
    background: transparent;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
    transition: background-color 0.16s ease;
  }
  section :global(.option .act:active:not(:disabled)) {
    background: var(--m3-surface-highest);
  }
  :global(.nogap) section :global(.option > * + *) {
    margin-left: 12px;
  }
</style>
