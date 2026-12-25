<script lang="ts">
  // APKUpdater-style DropDownSetting: clean accent value + chevron on the row,
  // opening a Material 3 Expressive bottom sheet with radio-style choices.
  import { opened } from './opened';
  import Sheet from './Sheet.svelte';

  type ChoiceValue = string | number;

  let {
    label,
    about,
    value,
    choices,
    onchange,
  }: {
    label: string;
    about?: string;
    value: ChoiceValue;
    choices: readonly (readonly [ChoiceValue, string])[];
    onchange: (next: ChoiceValue) => void;
  } = $props();

  let open = $state(false);
  let current = $derived(choices.find(([v]) => v === value)?.[1] ?? String(value));

  $effect(() => {
    if (!open) return;
    const close = () => (open = false);
    opened.push(close);
    return () => {
      const i = opened.indexOf(close);
      if (i >= 0) opened.splice(i, 1);
    };
  });

  function pick(v: ChoiceValue) {
    onchange(v);
    open = false;
  }
</script>

<div class="picker-host">
  <button type="button" class="option picker-row" aria-haspopup="listbox" aria-expanded={open} onclick={() => (open = true)}>
    <span class="label">
      {label}
      {#if about}<small>{about}</small>{/if}
    </span>
    <span class="value">
      <b>{current}</b>
      <svg class="chev" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 10l5 5 5-5z" /></svg>
    </span>
  </button>

  {#if open}
    <Sheet title={label} onclose={() => (open = false)}>
      <div class="choices" role="listbox" aria-label={label}>
        {#each choices as [v, text] (v)}
          {const selected = $derived(v === value)}
          <button type="button" role="option" aria-selected={selected} class={['choice', { selected }]} onclick={() => pick(v)}>
            <span>{text}</span>
            {#if selected}
              <svg class="chk" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5 10 17.5 19 7.5" /></svg>
            {/if}
          </button>
        {/each}
      </div>
    </Sheet>
  {/if}
</div>

<style>
  .picker-host {
    display: block;
  }
  .picker-row {
    cursor: pointer;
    flex-wrap: nowrap !important;
    justify-content: space-between;
    border-radius: inherit;
    background: transparent;
  }
  .picker-row:active {
    background: var(--m3-surface-highest) !important;
  }
  .label {
    flex: 1 1 0 !important;
    min-width: 0;
  }
  .value {
    flex: 0 0 auto !important;
    max-width: 48%;
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    min-width: 0;
    color: var(--m3-primary);
    font-size: 14px;
    font-weight: 500;
    text-align: right;
  }
  .value b {
    font-weight: inherit;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chev {
    width: 20px;
    height: 20px;
    flex: none;
    fill: var(--m3-on-surface-variant);
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 4px 12px 8px;
  }
  .choice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    min-height: 48px;
    padding: 10px 16px;
    border-radius: 14px;
    text-align: left;
    font-size: 15px;
    color: var(--fg);
    transition: background-color 0.16s ease;
  }
  .choice:active {
    background: var(--m3-surface-highest);
  }
  .choice.selected {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .choice span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .chk {
    width: 20px;
    height: 20px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
