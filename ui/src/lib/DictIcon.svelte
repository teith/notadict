<script module lang="ts">
  import { backend, type Dict, type Picture } from './backend';
  import { ownIcon } from './own-icons.svelte.ts';

  /** Those that have no picture. */
  let bare = new Set<string>();
  /** For the app to call with every new list. */
  export const learn = (dicts: Dict[]) => void (bare = new Set(dicts.filter((d) => !d.picture).map((d) => d.id)));

  const address = (i: Picture) => (i ? `data:${i.mime};base64,${i.data}` : '');
  const known = new Map<string, string>();
  /** Some have come with the word and need no waiting. */
  function there(id: string) {
    if (bare.has(id)) return '';
    const came = backend.icon?.(id);
    return known.get(id) ?? (came === undefined ? undefined : address(came));
  }
  const asked = new Map<string, Promise<string>>();
  function find(id: string) {
    let icon = asked.get(id);
    if (!icon) {
      icon = backend.call('icon', { id }).then(address);
      // Asked again later: the dictionary may not be ready yet.
      icon.then((src) => known.set(id, src), () => asked.delete(id));
      asked.set(id, icon);
    }
    return icon;
  }
</script>

<script lang="ts">
  // The picture that the reader has chosen, the dictionary's own one, or the first letter of its name.
  let { id, name, dark, ready = true, size = 32 }: { id: string; name: string; dark: boolean; ready?: boolean; size?: number } = $props();

  let mine = $derived(ownIcon(id));
  let src = $derived(mine || there(id) || '');
  $effect(() => {
    if (!ready || mine) return;
    const now = there(id);
    if (now !== undefined) return void (src = now);
    let stale = false;
    find(id).then((s) => !stale && (src = s), () => {});
    return () => (stale = true);
  });
  let hue = $derived(parseInt(id.slice(0, 6), 16) % 360);
  let letter = $derived(([...name].find((c) => /\d/.test(c) || c.toLowerCase() !== c.toUpperCase() || c > '\u05d0') ?? '?').toUpperCase());
</script>

{#if src}
  <img {src} alt="" decoding="sync" style:width={`${size}px`} style:height={`${size}px`} onerror={() => (src = '')} />
{:else}
  <span aria-hidden="true" style:width={`${size}px`} style:height={`${size}px`} style:font-size={`${size * 0.5}px`}
    style:background={`hsl(${hue}, ${dark ? '32%, 26%' : '58%, 87%'})`} style:color={`hsl(${hue}, ${dark ? '50%, 80%' : '60%, 27%'})`}>{letter}</span>
{/if}

<style>
  img,
  span {
    flex: none;
    border-radius: 28%;
  }
  img {
    object-fit: contain;
  }
  span {
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 650;
  }
</style>
