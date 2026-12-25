import {
  argbFromHex,
  Hct,
  hexFromArgb,
  MaterialDynamicColors,
  SchemeExpressive,
  SchemeMonochrome,
  SchemeNeutral,
  SchemeTonalSpot,
  SchemeVibrant,
  type DynamicScheme,
} from '@material/material-color-utilities';

export interface AccentPreset {
  id: string;
  labelKey:
    | 'accentIndigo'
    | 'accentBlue'
    | 'accentTeal'
    | 'accentGreen'
    | 'accentAmber'
    | 'accentRose'
    | 'accentPurple'
    | 'accentSlate';
  hex: string;
}

export const ACCENT_PRESETS: readonly AccentPreset[] = [
  { id: 'indigo', labelKey: 'accentIndigo', hex: '#4F5BD5' },
  { id: 'blue', labelKey: 'accentBlue', hex: '#1A73E8' },
  { id: 'teal', labelKey: 'accentTeal', hex: '#12655F' },
  { id: 'green', labelKey: 'accentGreen', hex: '#2E7D32' },
  { id: 'amber', labelKey: 'accentAmber', hex: '#EF6C00' },
  { id: 'rose', labelKey: 'accentRose', hex: '#D81B60' },
  { id: 'purple', labelKey: 'accentPurple', hex: '#7C4DFF' },
  { id: 'slate', labelKey: 'accentSlate', hex: '#546E7A' },
];

/** The colour of the icon. */
const BRAND = '#12655F';

export const PALETTE_STYLES = [
  { id: 0, labelKey: 'paletteTonalSpot' },
  { id: 1, labelKey: 'paletteExpressive' },
  { id: 2, labelKey: 'paletteVibrant' },
  { id: 3, labelKey: 'paletteNeutral' },
  { id: 4, labelKey: 'paletteMonochrome' },
] as const;

export interface M3ColorScheme {
  primary: string;
  onPrimary: string;
  primaryContainer: string;
  onPrimaryContainer: string;
  secondary: string;
  onSecondary: string;
  secondaryContainer: string;
  onSecondaryContainer: string;
  tertiary: string;
  onTertiary: string;
  tertiaryContainer: string;
  onTertiaryContainer: string;
  background: string;
  onBackground: string;
  surface: string;
  onSurface: string;
  surfaceVariant: string;
  onSurfaceVariant: string;
  surfaceDim: string;
  surfaceBright: string;
  surfaceContainerLowest: string;
  surfaceContainerLow: string;
  surfaceContainer: string;
  surfaceContainerHigh: string;
  surfaceContainerHighest: string;
  outline: string;
  outlineVariant: string;
  inverseSurface: string;
  inverseOnSurface: string;
  inversePrimary: string;
  error: string;
  onError: string;
  errorContainer: string;
  onErrorContainer: string;
}

export interface SystemDynamicColors {
  supported: boolean;
  seed?: string;
  light?: Partial<M3ColorScheme>;
  dark?: Partial<M3ColorScheme>;
}

export interface SystemFontInfo {
  available: boolean;
  /** Changes when another font is chosen in the system. */
  id?: string;
  /** One file draws all weights. */
  variable?: boolean;
  /** One file with one weight: the browser makes the bold itself. */
  single?: boolean;
  cyrFallback?: boolean;
  /** The same two about the font that draws Cyrillic instead. */
  cyrVariable?: boolean;
  cyrSingle?: boolean;
}

export interface ThemeConfig {
  dark: boolean;
  useDynamicColor: boolean;
  accentColor: string;
  paletteStyle: number;
  amoledBlack: boolean;
  highContrast: boolean;
  /** Colours the reader has chosen by hand; they win over any scheme. */
  own?: OwnColors;
}

export interface OwnColors {
  bg?: string;
  card?: string;
  accent?: string;
}

export function parseHexColor(raw: string): string | null {
  const cleaned = raw.trim().replace(/^#/, '');
  if (!/^[0-9a-fA-F]{6}$/.test(cleaned)) return null;
  return `#${cleaned.toUpperCase()}`;
}

/** Android does not understand #fff. */
const sixDigits = (hex: string) => hex.replace(/^#(.)(.)(.)$/, '#$1$1$2$2$3$3');

export function resolveAccentHex(accent: string): string {
  // A backup may hold anything.
  const accentKey = String(accent);
  const preset = ACCENT_PRESETS.find((p) => p.id.toLowerCase() === accentKey.toLowerCase());
  if (preset) return preset.hex;
  return parseHexColor(accentKey) ?? BRAND;
}

export function isLightHex(hex: string): boolean {
  const clean = parseHexColor(hex);
  if (!clean) return false;
  const r = parseInt(clean.slice(1, 3), 16) / 255;
  const g = parseInt(clean.slice(3, 5), 16) / 255;
  const b = parseInt(clean.slice(5, 7), 16) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.45;
}

/** Schemes already counted: articles, the app and the settings ask for the same ones. */
const made = new Map<string, M3ColorScheme>();
const mdc = new MaterialDynamicColors();

function dynamicSchemeFromSeed(
  seedHex: string,
  isDark: boolean,
  paletteStyle: number,
  highContrast: boolean,
): M3ColorScheme {
  const key = [seedHex, isDark, paletteStyle, highContrast].join();
  const known = made.get(key);
  if (known) return known;
  const hct = Hct.fromInt(argbFromHex(seedHex));
  const contrast = highContrast ? 1.0 : 0.0;
  let scheme: DynamicScheme;
  switch (paletteStyle) {
    case 1:
      scheme = new SchemeExpressive(hct, isDark, contrast, '2025');
      break;
    case 2:
      scheme = new SchemeVibrant(hct, isDark, contrast, '2025');
      break;
    case 3:
      scheme = new SchemeNeutral(hct, isDark, contrast, '2025');
      break;
    case 4:
      scheme = new SchemeMonochrome(hct, isDark, contrast, '2025');
      break;
    default:
      scheme = new SchemeTonalSpot(hct, isDark, contrast, '2025');
      break;
  }

  const pick = (token: { getArgb: (s: DynamicScheme) => number }) => hexFromArgb(token.getArgb(scheme));
  const colors = {
    primary: pick(mdc.primary()),
    onPrimary: pick(mdc.onPrimary()),
    primaryContainer: pick(mdc.primaryContainer()),
    onPrimaryContainer: pick(mdc.onPrimaryContainer()),
    secondary: pick(mdc.secondary()),
    onSecondary: pick(mdc.onSecondary()),
    secondaryContainer: pick(mdc.secondaryContainer()),
    onSecondaryContainer: pick(mdc.onSecondaryContainer()),
    tertiary: pick(mdc.tertiary()),
    onTertiary: pick(mdc.onTertiary()),
    tertiaryContainer: pick(mdc.tertiaryContainer()),
    onTertiaryContainer: pick(mdc.onTertiaryContainer()),
    background: pick(mdc.background()),
    onBackground: pick(mdc.onBackground()),
    surface: pick(mdc.surface()),
    onSurface: pick(mdc.onSurface()),
    surfaceVariant: pick(mdc.surfaceVariant()),
    onSurfaceVariant: pick(mdc.onSurfaceVariant()),
    surfaceDim: pick(mdc.surfaceDim()),
    surfaceBright: pick(mdc.surfaceBright()),
    surfaceContainerLowest: pick(mdc.surfaceContainerLowest()),
    surfaceContainerLow: pick(mdc.surfaceContainerLow()),
    surfaceContainer: pick(mdc.surfaceContainer()),
    surfaceContainerHigh: pick(mdc.surfaceContainerHigh()),
    surfaceContainerHighest: pick(mdc.surfaceContainerHighest()),
    outline: pick(mdc.outline()),
    outlineVariant: pick(mdc.outlineVariant()),
    inverseSurface: pick(mdc.inverseSurface()),
    inverseOnSurface: pick(mdc.inverseOnSurface()),
    inversePrimary: pick(mdc.inversePrimary()),
    error: pick(mdc.error()),
    onError: pick(mdc.onError()),
    errorContainer: pick(mdc.errorContainer()),
    onErrorContainer: pick(mdc.onErrorContainer()),
  };
  // A finger on the palette asks for a new colour many times a second.
  if (made.size > 20) made.clear();
  made.set(key, colors);
  return colors;
}

function withAmoledBlack(scheme: M3ColorScheme): M3ColorScheme {
  return {
    ...scheme,
    background: '#000000',
    surface: '#000000',
    surfaceDim: '#000000',
    surfaceContainerLowest: '#000000',
    surfaceContainerLow: '#0A0A0C',
    surfaceContainer: '#121215',
    surfaceContainerHigh: '#1A1A1E',
    surfaceContainerHighest: '#222227',
  };
}

export function buildColorScheme(config: ThemeConfig, system?: SystemDynamicColors): M3ColorScheme {
  let base: M3ColorScheme;
  const accent = config.own?.accent;
  if (!accent && config.useDynamicColor && system?.supported && system.seed) {
    const seed = parseHexColor(system.seed) ?? resolveAccentHex(config.accentColor);
    const nativeOverlay = !config.highContrast ? (config.dark ? system.dark : system.light) : undefined;
    base = dynamicSchemeFromSeed(seed, config.dark, 0, config.highContrast);
    if (nativeOverlay) {
      base = { ...base, ...nativeOverlay };
    }
  } else {
    base = dynamicSchemeFromSeed(
      resolveAccentHex(accent ?? config.accentColor),
      config.dark,
      config.paletteStyle,
      config.highContrast,
    );
  }
  return withOwn(config.dark && config.amoledBlack ? withAmoledBlack(base) : base, config.own);
}

function withOwn(scheme: M3ColorScheme, own: OwnColors = {}): M3ColorScheme {
  return {
    ...scheme,
    ...(own.bg && { background: own.bg, surface: own.bg }),
    ...(own.card && { surfaceContainer: own.card, surfaceContainerHigh: own.card }),
    ...(own.accent && { primary: own.accent, onPrimary: ink(own.accent) }),
  };
}

/** Black or white, whichever is readable on the colour. */
export function ink(color: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? '#111' : '#fff';
}

const CSS_VARS = [
  '--m3-primary',
  '--m3-on-primary',
  '--m3-primary-container',
  '--m3-on-primary-container',
  '--m3-secondary',
  '--m3-on-secondary',
  '--m3-secondary-container',
  '--m3-on-secondary-container',
  '--m3-tertiary',
  '--m3-on-tertiary',
  '--m3-tertiary-container',
  '--m3-on-tertiary-container',
  '--m3-bg',
  '--m3-on-bg',
  '--m3-surface',
  '--m3-on-surface',
  '--m3-surface-variant',
  '--m3-on-surface-variant',
  '--m3-surface-dim',
  '--m3-surface-bright',
  '--m3-surface-lowest',
  '--m3-surface-low',
  '--m3-surface-container',
  '--m3-surface-high',
  '--m3-surface-highest',
  '--m3-outline',
  '--m3-outline-variant',
  '--m3-inverse-surface',
  '--m3-inverse-on-surface',
  '--m3-inverse-primary',
  '--m3-error',
  '--m3-on-error',
  '--m3-error-container',
  '--m3-on-error-container',
  '--bg',
  '--card',
  '--soft',
  '--line',
  '--fg',
  '--dim',
  '--accent',
  '--on-accent',
  '--off',
  '--bad',
  '--shadow',
] as const;

export function applySchemeToRoot(
  root: HTMLElement,
  scheme: M3ColorScheme,
  dark: boolean,
  reader: boolean,
  own: OwnColors = {},
): string {
  root.dataset.theme = dark ? 'dark' : 'light';
  root.classList.toggle('reader', reader);

  if (reader) {
    for (const v of CSS_VARS) root.style.removeProperty(v);
    // Black on white is in app.css; what was chosen by hand stays here too.
    const set = (names: string[], v?: string) => v && names.forEach((name) => root.style.setProperty(name, v));
    set(['--bg', '--m3-bg'], own.bg);
    set(['--card', '--m3-surface-container', '--m3-surface-high'], own.card);
    set(['--accent', '--m3-primary'], own.accent);
    set(['--on-accent', '--m3-on-primary'], own.accent && ink(own.accent));
    return sixDigits(getComputedStyle(root).getPropertyValue('--bg').trim()) || (dark ? '#0a0f0e' : '#ffffff');
  }

  const map: Record<(typeof CSS_VARS)[number], string> = {
    '--m3-primary': scheme.primary,
    '--m3-on-primary': scheme.onPrimary,
    '--m3-primary-container': scheme.primaryContainer,
    '--m3-on-primary-container': scheme.onPrimaryContainer,
    '--m3-secondary': scheme.secondary,
    '--m3-on-secondary': scheme.onSecondary,
    '--m3-secondary-container': scheme.secondaryContainer,
    '--m3-on-secondary-container': scheme.onSecondaryContainer,
    '--m3-tertiary': scheme.tertiary,
    '--m3-on-tertiary': scheme.onTertiary,
    '--m3-tertiary-container': scheme.tertiaryContainer,
    '--m3-on-tertiary-container': scheme.onTertiaryContainer,
    '--m3-bg': scheme.background,
    '--m3-on-bg': scheme.onBackground,
    '--m3-surface': scheme.surface,
    '--m3-on-surface': scheme.onSurface,
    '--m3-surface-variant': scheme.surfaceVariant,
    '--m3-on-surface-variant': scheme.onSurfaceVariant,
    '--m3-surface-dim': scheme.surfaceDim,
    '--m3-surface-bright': scheme.surfaceBright,
    '--m3-surface-lowest': scheme.surfaceContainerLowest,
    '--m3-surface-low': scheme.surfaceContainerLow,
    '--m3-surface-container': scheme.surfaceContainer,
    '--m3-surface-high': scheme.surfaceContainerHigh,
    '--m3-surface-highest': scheme.surfaceContainerHighest,
    '--m3-outline': scheme.outline,
    '--m3-outline-variant': scheme.outlineVariant,
    '--m3-inverse-surface': scheme.inverseSurface,
    '--m3-inverse-on-surface': scheme.inverseOnSurface,
    '--m3-inverse-primary': scheme.inversePrimary,
    '--m3-error': scheme.error,
    '--m3-on-error': scheme.onError,
    '--m3-error-container': scheme.errorContainer,
    '--m3-on-error-container': scheme.onErrorContainer,
    // Legacy Notadict token mappings for seamless compatibility across all screens.
    '--bg': scheme.background,
    '--card': scheme.surfaceContainer,
    '--soft': scheme.surfaceContainerHighest,
    '--line': scheme.outlineVariant,
    '--fg': scheme.onSurface,
    '--dim': scheme.onSurfaceVariant,
    '--accent': scheme.primary,
    '--on-accent': scheme.onPrimary,
    '--off': scheme.outline,
    '--bad': scheme.error,
    '--shadow': dark ? 'none' : '0 1px 2px rgba(0,0,0,0.06), 0 2px 6px rgba(0,0,0,0.04)',
  };

  for (const [k, v] of Object.entries(map)) {
    root.style.setProperty(k, v);
  }
  return scheme.background;
}

/** The font of the system as `variable` on the root. */
export function buildSystemFontCss(info: SystemFontInfo | undefined, baseUrl: string | undefined, variable: string): string {
  if (!info?.available || !baseUrl) return '';
  const face = (family: string, key: string, weight: string | number) =>
    `@font-face{font-family:'${family}';src:url('${baseUrl}sysfont/${key}?${info.id ?? ''}');font-weight:${weight};font-style:normal;font-display:swap;}`;
  const faces = (family: string, prefix: string, weights: number[], variable?: boolean, single?: boolean) =>
    variable ? [face(family, `${prefix}400`, '100 900')] : (single ? [400] : weights).map((w) => face(family, `${prefix}${w}`, w));
  const all = faces('SystemAppFont', '', [400, 500, 600, 700], info.variable, info.single);
  if (info.cyrFallback) all.push(...faces('SystemAppFontCyr', 'cyr', [400, 700], info.cyrVariable, info.cyrSingle));
  const stack = `'SystemAppFont',${info.cyrFallback ? "'SystemAppFontCyr'," : ''}system-ui,-apple-system,Roboto,'Noto Sans',sans-serif`;
  return `${all.join('')}:root{${variable}:${stack};}`;
}

export function applySystemFont(info: SystemFontInfo | undefined, baseUrl: string | undefined): void {
  const id = 'notadict-sys-font';
  let el = document.getElementById(id) as HTMLStyleElement | null;
  const css = buildSystemFontCss(info, baseUrl, '--app-font');
  if (!css) {
    el?.remove();
    return;
  }
  if (!el) {
    el = document.createElement('style');
    el.id = id;
    document.head.appendChild(el);
  }
  if (el.textContent !== css) el.textContent = css;
}

/**
 * What articles take from the theme: variables only. Styles of dictionaries and
 * of the reader win over them, and the page stays transparent on its card.
 */
export function articleThemeCss(scheme: M3ColorScheme, dark: boolean, reader: boolean, own: OwnColors = {}): string {
  if (reader) {
    return `:root{--notadict-fg:${dark ? '#fff' : '#000'}!important;--notadict-dim:${dark ? '#ccc' : '#333'}!important${own.accent ? `;--notadict-link:${own.accent}!important` : ''}}*{transition:none!important;animation:none!important}`;
  }
  // As in frame.css, so that these come out equal to its own and win by order alone.
  const root = dark ? ':root[data-theme=dark]' : ':root';
  return `${root}{--notadict-fg:${scheme.onSurface};--notadict-dim:${scheme.onSurfaceVariant};--notadict-link:${scheme.primary};--notadict-line:${scheme.outlineVariant}}`;
}
