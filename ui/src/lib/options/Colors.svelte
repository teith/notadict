<script lang="ts">
  import { t } from '../i18n';
  import Picker from '../Picker.svelte';
  import { activeScheme, painted, prefs, systemDynamic } from '../settings.svelte.ts';
  import ThemeSwitch from './ThemeSwitch.svelte';
  import { ACCENT_PRESETS, isLightHex, PALETTE_STYLES, parseHexColor, resolveAccentHex } from '../theme';

  /** Colours by hand, over the scheme. */
  let ownOpen = $state(false);
  let ownTheme = $state<'light' | 'dark'>(document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light');
  let ownNow = $derived.by(() => {
    const s = activeScheme(ownTheme === 'dark');
    return { bg: s.background, card: s.surfaceContainer, accent: s.primary };
  });

  let pickerOpen = $state(false);
  let hexInput = $state(
    ACCENT_PRESETS.some((p) => p.id.toLowerCase() === prefs.accentColor.toLowerCase()) ? '' : prefs.accentColor,
  );
  let hexError = $state(false);

  let currentPreset = $derived(ACCENT_PRESETS.find((p) => p.id.toLowerCase() === prefs.accentColor.toLowerCase()));
  /** Set in "Your own colours", where it wins over the presets. */
  let byHand = $derived(prefs[painted.theme].accent);
  let accentLabel = $derived(byHand ? t('ownColors') : currentPreset ? t(currentPreset.labelKey) : prefs.accentColor.toUpperCase());
  let swatchHex = $derived(byHand ?? resolveAccentHex(prefs.accentColor));
  let previewHex = $derived(parseHexColor(hexInput));
  let showManualPalette = $derived(!systemDynamic.supported || !prefs.useDynamicColor);

  const themes: readonly ['' | 'dark' | 'light', 'themeSystem' | 'themeDark' | 'themeLight'][] = [
    ['', 'themeSystem'],
    ['dark', 'themeDark'],
    ['light', 'themeLight'],
  ];

  /** What was chosen by hand gives way to a newer choice of the same colour. */
  function drop(...keys: ('bg' | 'card' | 'accent')[]) {
    for (const theme of ['light', 'dark'] as const) for (const key of keys) delete prefs[theme][key];
  }

  function pickOwn(key: 'bg' | 'card' | 'accent', color: string) {
    prefs[ownTheme][key] = color;
    // Two sources of one colour: the switch must not say that the wallpaper is in use.
    if (key === 'accent') prefs.useDynamicColor = false;
  }

  function selectPreset(id: string) {
    drop('accent');
    prefs.accentColor = id;
    hexInput = '';
    hexError = false;
  }

  function applyHex() {
    const parsed = parseHexColor(hexInput);
    if (!parsed) {
      hexError = true;
      return;
    }
    drop('accent');
    prefs.accentColor = parsed;
    hexInput = parsed;
    hexError = false;
  }
</script>

<div class="option theme-row">
  <span class="label">{t('setTheme')}</span>
  <div class="segmented" role="radiogroup" aria-label={t('setTheme')}>
    {#each themes as [value, key] (value)}
      <button
        type="button"
        role="radio"
        aria-checked={prefs.theme === value}
        class={['seg', { on: prefs.theme === value }]}
        onclick={() => (prefs.theme = value)}
      >
        {#if prefs.theme === value}
          <svg class="chk" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5 10 17.5 19 7.5" /></svg>
        {/if}
        <span>{t(key)}</span>
      </button>
    {/each}
  </div>
</div>

{#if systemDynamic.supported}
  <label class="option">
    <span>{t('useDynamicColor')}<small>{t('useDynamicColorAbout')}</small></span>
    <input type="checkbox" role="switch" bind:checked={() => prefs.useDynamicColor, (on) => { if (on) drop('accent'); prefs.useDynamicColor = on; }} />
  </label>
{/if}

{#if showManualPalette}
  <button type="button" class="option accent-trigger" aria-expanded={pickerOpen} onclick={() => (pickerOpen = !pickerOpen)}>
    <span>{t('accentColor')}<small>{accentLabel}</small></span>
    <i class="swatch" style:background={swatchHex}></i>
  </button>

  {#if pickerOpen}
    <div class="option accent-panel">
      <div class="grid">
        {#each ACCENT_PRESETS as p (p.id)}
          {const selected = $derived(!byHand && p.id === currentPreset?.id)}
          <button type="button" class={['chip', { selected }]} onclick={() => selectPreset(p.id)}>
            <span class="dot" style:background={p.hex}>
              {#if selected}
                <svg class="chk" style:stroke={isLightHex(p.hex) ? '#111' : '#fff'} viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M5 12.5 10 17.5 19 7.5" />
                </svg>
              {/if}
            </span>
            <small>{t(p.labelKey)}</small>
          </button>
        {/each}
      </div>
      <div class="hex-row">
        <span class="hex-preview" style:background={previewHex ?? 'var(--m3-surface-highest)'}></span>
        <input
          type="text"
          maxlength="7"
          autocomplete="off"
          autocapitalize="characters"
          spellcheck="false"
          placeholder="#4F5BD5"
          aria-label={t('accentCustomHex')}
          bind:value={hexInput}
          oninput={() => (hexError = false)}
          onkeydown={(e) => e.key === 'Enter' && applyHex()}
        />
        <button type="button" class="hex-apply" disabled={!hexInput.trim()} onclick={applyHex}>{t('apply')}</button>
      </div>
      {#if hexError}<p class="hex-err">{t('accentCustomHexInvalid')}</p>{/if}
    </div>
  {/if}

  <Picker
    label={t('paletteStyle')}
    value={prefs.paletteStyle}
    choices={PALETTE_STYLES.map((style) => [style.id, t(style.labelKey)] as const)}
    onchange={(v) => (prefs.paletteStyle = Number(v))}
  />
{/if}

<label class="option">
  <span>{t('amoledBlack')}<small>{t('amoledBlackAbout')}</small></span>
  <input type="checkbox" role="switch" bind:checked={() => prefs.amoledBlack, (on) => { if (on) { delete prefs.dark.bg; delete prefs.dark.card; } prefs.amoledBlack = on; }} />
</label>

<label class="option">
  <span>{t('highContrast')}<small>{t('highContrastAbout')}</small></span>
  <input type="checkbox" role="switch" bind:checked={prefs.highContrast} />
</label>

<button type="button" class="option accent-trigger" aria-expanded={ownOpen} onclick={() => (ownOpen = !ownOpen)}>
  <span>{t('ownColors')}<small>{t('ownColorsAbout')}</small></span>
  <svg class={['chev', { up: ownOpen }]} viewBox="0 0 24 24" aria-hidden="true"><path d="M7 10l5 5 5-5z" /></svg>
</button>
{#if ownOpen}
  <ThemeSwitch bind:theme={ownTheme} />
  {#each [['bg', 'colorBg'], ['card', 'colorCard'], ['accent', 'colorAccent']] as const as [key, name] (key)}
    <div class="option">
      <span>{t(name)}</span>
      {#if prefs[ownTheme][key]}<button type="button" class="act" onclick={() => delete prefs[ownTheme][key]}>{t('reset')}</button>{/if}
      <input class="color" type="color" aria-label={t(name)} value={ownNow[key]} oninput={(e) => pickOwn(key, e.currentTarget.value)} />
    </div>
  {/each}
{/if}

<style>
  .color {
    width: 52px;
    height: 36px;
    padding: 0;
    border: 0;
    background: none;
  }
  .chev {
    width: 20px;
    height: 20px;
    flex: none;
    fill: var(--dim);
  }
  .up {
    transform: rotate(180deg);
  }
  /* They stand one under another, so the room between is above, not beside. */
  :global(.nogap) .theme-row > * + *,
  :global(.nogap) .accent-panel > * + * {
    margin: 10px 0 0 !important;
  }
  .theme-row {
    flex-direction: column;
    align-items: stretch !important;
    gap: 10px !important;
    padding-top: 12px !important;
    padding-bottom: 12px !important;
  }
  .theme-row .label {
    flex: none !important;
    font-weight: 500;
  }
  .segmented {
    display: flex;
    width: 100%;
    height: 40px;
    border-radius: 20px;
    border: 1px solid var(--m3-outline);
    overflow: hidden;
  }
  .seg {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 0 8px;
    font-size: 14px;
    font-weight: 500;
    color: var(--fg);
    background: transparent;
    transition: background-color 0.2s, color 0.2s;
  }
  .seg + .seg {
    border-left: 1px solid var(--m3-outline);
  }
  .seg.on {
    background: var(--m3-secondary-container);
    color: var(--m3-on-secondary-container);
    font-weight: 600;
  }
  .seg span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chk {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
  .accent-trigger {
    cursor: pointer;
  }
  .swatch {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1.5px solid var(--m3-outline-variant);
    flex: none;
  }
  .accent-panel {
    flex-direction: column;
    align-items: stretch !important;
    gap: 12px !important;
    padding-top: 14px !important;
    padding-bottom: 14px !important;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px 4px;
    width: 100%;
  }
  .chip {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 6px 2px;
    border-radius: 12px;
    transition: background-color 0.15s;
  }
  .chip:active {
    background: var(--m3-surface-highest);
  }
  .dot {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1.5px solid var(--m3-outline-variant);
    transition: transform 0.15s, border-color 0.15s;
  }
  .chip.selected .dot {
    border: 2.5px solid var(--fg);
    transform: scale(1.06);
  }
  .chip .chk {
    width: 20px;
    height: 20px;
  }
  .chip small {
    margin: 5px 0 0 !important;
    font-size: 11px !important;
    color: var(--dim);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hex-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
  }
  .hex-preview {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 1px solid var(--m3-outline-variant);
    flex: none;
  }
  .hex-row input {
    flex: 1;
    min-width: 0;
    height: 40px;
    padding: 0 12px;
    border: 1px solid var(--m3-outline-variant);
    border-radius: 12px;
    background: var(--m3-surface-container);
    color: var(--fg);
    font: 14px monospace;
  }
  .hex-apply {
    height: 40px;
    padding: 0 14px;
    border-radius: 20px;
    background: var(--m3-primary-container);
    color: var(--m3-on-primary-container);
    font-size: 14px;
    font-weight: 600;
    flex: none;
  }
  .hex-err {
    margin: 0;
    font-size: 12px;
    color: var(--bad);
  }
</style>
