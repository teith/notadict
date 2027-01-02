// Icons on the home screen that open the app in one group or language.
import { backend } from './backend';
import { isLang, langLabel, lettersOf } from './groups.svelte';
import { t } from './i18n';
import { prefs } from './settings.svelte.ts';

/** Asks for an icon of this group, and says what to do when none can come. */
export async function addPin(id: string, onsay: (text: string) => void) {
  const group = prefs.groups.find((g) => g.id === id);
  const name = isLang(id) ? langLabel(id) : group?.name.trim() || t('groupUnnamed');
  // The home screen asks the reader in a window of its own, which takes the focus.
  let asked = false;
  const seen = () => (asked = true);
  addEventListener('blur', seen);
  document.addEventListener('visibilitychange', seen);
  try {
    if (!(await backend.pin!(id, name, lettersOf(id, group)).catch(() => false))) return onsay(t('groupPinNo'));
    await new Promise((done) => setTimeout(done, 2000));
    // Some phones accept the wish and drop it in silence until the app has a permission.
    if (!asked) onsay(t('groupPinQuiet'));
  } finally {
    removeEventListener('blur', seen);
    document.removeEventListener('visibilitychange', seen);
  }
}
