// The colours that the app comes with. This module only runs when the app is built: to count them was
// half of what a slow phone had to do for its first start.
import { buildColorScheme } from './scheme';

const own = (dark: boolean) => {
  // As in settings.svelte.ts. Whoever has chosen something else gets the colours counted.
  const config = { dark, useDynamicColor: false, accentColor: 'teal', paletteStyle: 0, amoledBlack: false, highContrast: false, own: {} };
  return { config, scheme: buildColorScheme(config) };
};
export const dark = own(true);
export const light = own(false);
