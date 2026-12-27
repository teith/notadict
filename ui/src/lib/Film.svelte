<script lang="ts">
  // A film of an electronic book: see film.ts. The clock of the sound leads, for one that has none too.
  import { onMount } from 'svelte';
  import { Pictures, split } from './film';
  import { PIECE, Sound } from './film-sound';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { opened } from './opened';

  let { data, onclose, onfail }: { data: string; onclose: () => void; onfail: () => void } = $props();

  let canvas: HTMLCanvasElement;
  let room = $state([0, 0]);
  let shape = $state([4, 3]);
  let length = $state(1);
  let now = $state(0);
  let playing = $state(false);
  let wide = $derived(Math.min(room[0], (room[1] * shape[0]) / shape[1]));

  onMount(() => {
    const close = () => onclose();
    opened.push(close);
    let stop: (() => void) | undefined;
    try {
      stop = show();
    } catch {
      onclose();
      onfail();
    }
    return () => {
      stop?.();
      opened.splice(opened.indexOf(close), 1);
    };
  });

  let toggle = $state.raw(() => {});
  let seek = $state.raw((_: number) => {});

  function show() {
    const file = atob(data), bytes = new Uint8Array(file.length);
    for (let i = 0; i < file.length; i++) bytes[i] = file.charCodeAt(i);
    const parts = split(bytes);
    const pictures = new Pictures(parts.pictures);
    let sound: Sound | undefined;
    try {
      sound = new Sound(parts.sound);
    } catch {
      // A silent film.
    }
    const { width, height, rate } = pictures;
    // In seconds, where the first sample stands.
    const lead = parts.lead + pictures.first / rate;
    [canvas.width, canvas.height] = [width, height];
    shape = [width * pictures.aspect, height];
    length = pictures.count / rate;
    const pen = canvas.getContext('2d')!, image = pen.createImageData(width, height);

    const context = new AudioContext();
    let out = context.createGain();
    /** What the clock shows when the film is at its beginning. */
    let zero = 0;
    /** The next piece of the sound. */
    let piece = 0;
    let frame = 0;
    let gone = false;
    let ready = pictures.read();

    function go(to: number) {
      // Takes back what is to be heard yet.
      out.disconnect();
      out = context.createGain();
      out.connect(context.destination);
      zero = context.currentTime - to;
      piece = sound ? Math.max(0, Math.ceil(((to - lead) * sound.rate) / PIECE)) : 0;
      pictures.seek(Math.floor(to * rate));
      ready = pictures.read();
      now = to;
    }
    /** Half a second ahead is enough for a slow phone. */
    function hear(time: number) {
      while (sound && piece < sound.count && lead + (piece * PIECE) / sound.rate < time + 0.5) {
        const pieces = Math.min(8, sound.count - piece);
        const buffer = context.createBuffer(sound.channels, pieces * PIECE, sound.rate);
        const lists = Array.from({ length: sound.channels }, (_, c) => buffer.getChannelData(c));
        for (let i = 0; i < pieces; i++) sound.read(piece + i, lists, i * PIECE);
        const source = context.createBufferSource();
        source.buffer = buffer;
        source.connect(out);
        const at = zero + lead + (piece * PIECE) / sound.rate, late = context.currentTime - at;
        if (late < buffer.duration) source.start(Math.max(0, at), Math.max(0, late));
        piece += pieces;
      }
    }
    function draw() {
      if (gone) return;
      frame = requestAnimationFrame(draw);
      const time = Math.max(0, context.currentTime - zero);
      if (playing) hear(time);
      let drawn = false;
      const begun = performance.now();
      while (ready && ready.shown / rate <= time && performance.now() - begun < 60) {
        const next = (ready.shown + 1) / rate;
        // Only the last one of those that are due is seen.
        if (next > time || !drawn) {
          pictures.paint(ready.planes, image.data);
          drawn = true;
        }
        ready = pictures.read(next < time - 0.1);
      }
      if (drawn) pen.putImageData(image, 0, 0);
      if (playing) now = Math.min(length, time);
      if (playing && time >= length) void context.suspend();
    }
    context.onstatechange = () => (playing = context.state === 'running');
    toggle = () => {
      if (playing) return void context.suspend();
      if (now >= length) go(0);
      void context.resume();
    };
    seek = go;
    go(0);
    playing = context.state === 'running';
    // Without a tap a browser may not let it begin. Then the button waits for one.
    void context.resume().catch(() => {});
    draw();
    // Nothing is drawn there, and the sound would run away.
    const hide = () => void (document.hidden && context.suspend());
    document.addEventListener('visibilitychange', hide);
    return () => {
      gone = true;
      document.removeEventListener('visibilitychange', hide);
      cancelAnimationFrame(frame);
      void context.close();
    };
  }
</script>

<div class="film" role="dialog" aria-modal="true" aria-label="▶">
  <button class="icon close" aria-label={t('close')} onclick={onclose}><Icon name="close" /></button>
  <div class="stage" role="presentation" bind:clientWidth={null, (w) => (room = [w!, room[1]])} bind:clientHeight={null, (h) => (room = [room[0], h!])} onclick={toggle}>
    <canvas bind:this={canvas} style:width="{wide}px" style:height="{(wide * shape[1]) / shape[0]}px"></canvas>
  </div>
  <div class="bar" dir="ltr">
    <button class="icon" aria-label={playing ? '⏸' : '▶'} onclick={toggle}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={playing ? 'M7 5h3.500v14H7ZM13.500 5H17v14h-3.500Z' : 'M8 5l11 7-11 7Z'} /></svg>
    </button>
    <input type="range" min="0" max={length} step="0.1" value={now} aria-label="▶" oninput={(e) => seek(+e.currentTarget.value)} />
  </div>
</div>

<style>
  .film {
    position: fixed;
    inset: 0;
    z-index: 6;
    display: flex;
    flex-direction: column;
    padding: var(--edge-top) 0 var(--edge-bottom);
    background: #000;
    color: #fff;
  }
  .close {
    align-self: flex-end;
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  canvas {
    flex: none;
  }
  .bar {
    display: flex;
    align-items: center;
    padding: 4px 16px 8px 8px;
  }
  .film .icon:active:not(:disabled) {
    background: #fff3;
  }
  svg {
    width: 24px;
    height: 24px;
    fill: currentColor;
  }
  input {
    flex: 1;
    min-width: 0;
  }
</style>
