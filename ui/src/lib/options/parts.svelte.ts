// The categories of settings. The app knows them before it has read the settings themselves, see more.ts.
import type { Key } from '../i18n';
import type { IconName } from '../Icon.svelte';

export const parts = [
  { id: 'look', icon: 'theme', name: 'setLook', about: 'partLook' },
  { id: 'article', icon: 'bigger', name: 'setArticle', about: 'partArticle' },
  { id: 'panel', icon: 'words', name: 'setPanel', about: 'partPanel' },
  { id: 'touch', icon: 'touch', name: 'setTouch', about: 'partTouch' },
  { id: 'bars', icon: 'bars', name: 'setBars', about: 'partBars' },
  { id: 'search', icon: 'search', name: 'setSearch', about: 'partSearch' },
  { id: 'data', icon: 'clock', name: 'setData', about: 'partData' },
] as const satisfies readonly { id: string; icon: IconName; name: Key; about: Key }[];
export type PartId = (typeof parts)[number]['id'];

/** What is typed in the search of settings. */
export const asked = $state({ query: '' });
