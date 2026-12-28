<script lang="ts">
  // What a word may be, "machen" or "Macht" for "macht": a button for each above the list of
  // related words. One tap is enough, as nothing is opened by it.
  let { names, chosen, label = (name) => name, onchoose }: {
    names: string[];
    chosen: string;
    label?: (name: string) => string;
    onchoose: (name: string) => void;
  } = $props();
</script>

<div>
  {#each names as name (name)}<button dir="auto" aria-pressed={name === chosen} data-name={label(name)} onclick={() => name !== chosen && onchoose(name)}>{label(name)}</button>{/each}
</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 2px 0 12px var(--indent, 0);
  }
  button {
    max-width: 100%;
    min-height: 36px;
    padding: 5px 10px;
    border: 1px solid var(--line);
    border-radius: 18px;
    font-size: var(--letters);
    line-height: 1.25;
    text-align: left;
    overflow-wrap: anywhere;
  }
  button[aria-pressed='true'] {
    border-color: transparent;
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
  }
</style>
