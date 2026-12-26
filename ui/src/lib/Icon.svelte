<script lang="ts" module>
  import { icons, type IconName } from './icons';

  /** Arrows of a direction, which turn over where people read from right to left. */
  const sided = ['back', 'forward', 'undo', 'redo', 'list', 'words'];
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class={{ sided: sided.includes(name) }} viewBox="0 0 24 24" aria-hidden="true"><path d={icons[name]} /></svg>

<style>
  svg {
    width: 24px;
    height: 24px;
    fill: currentColor;
    display: block;
    flex: none;
  }
  :global([dir='rtl']) .sided {
    transform: scaleX(-1);
  }
</style>
