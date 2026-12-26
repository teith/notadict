// Counts the colours of the app. The library for that is large and slow to begin with, so what
// has come out is kept, and a start does without it, see settings.svelte.ts.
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
import { ink, parseHexColor, resolveAccentHex, type M3ColorScheme, type OwnColors, type SystemDynamicColors, type ThemeConfig } from './theme';

/** Schemes already counted: articles, the app and the settings ask for the same ones. */
const made = new Map<string, M3ColorScheme>();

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

  const mdc = new MaterialDynamicColors();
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
