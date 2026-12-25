// Which buttons the bars hold, and in what order.
import type { Key } from './i18n';
import type { IconName } from './Icon.svelte';
import { prefs } from './settings.svelte.ts';

/** Every button there is: its picture, what it does, and a caption short enough to stand under it. */
export const buttons = {
  search: ['search', 'search', 'searchShort'],
  toc: ['contents', 'dictsHere', 'tocShort'],
  words: ['words', 'allWords', 'kindWords'],
  speak: ['speak', 'speak', 'speakShort'],
  prev: ['undo', 'wordBack', 'wordBackShort'],
  next: ['redo', 'wordForward', 'wordForwardShort'],
  star: ['star', 'favoritesAdd', 'starShort'],
  note: ['note', 'noteAdd', 'noteText'],
  find: ['find', 'findOnPage', 'findShort'],
  copy: ['copy', 'copyWordAny', 'copyShort'],
  copyArticle: ['copy', 'copyArticle', 'copyArticleShort'],
  share: ['share', 'shareArticle', 'shareShort'],
  groups: ['books', 'groups', 'groupShort'],
  newTab: ['plus', 'tabNew', 'tabNewShort'],
  tabs: ['grid', 'tabsAll', 'tabs'],
  pageDown: ['down', 'pageDown', 'pageDownShort'],
  pageUp: ['up', 'pageUp', 'pageUpShort'],
  nextDict: ['nextDict', 'nextDict', 'nextDictShort'],
  prevDict: ['prevDict', 'previousDict', 'previousDictShort'],
  smaller: ['smaller', 'textSmaller', 'smaller'],
  bigger: ['bigger', 'textBigger', 'bigger'],
  theme: ['theme', 'theme', 'setTheme'],
  paste: ['paste', 'paste', 'pasteShort'],
  random: ['shuffle', 'random', 'randomShort'],
  review: ['cards', 'review', 'review'],
  home: ['search', 'searchShort', 'searchShort'],
  favorites: ['star', 'favorites', 'favorites'],
  progress: ['chart', 'progress', 'progress'],
  dicts: ['books', 'dicts', 'dicts'],
  settings: ['gear', 'settings', 'settings'],
  more: ['more', 'moreShort', 'moreShort'],
} satisfies Record<string, [IconName, Key, Key]>;
export type ButtonId = keyof typeof buttons;

/** The bar of sections, and the two around an article. */
export type Place = 'main' | 'top' | 'bottom';
export const places: Record<Place, {
  start: ButtonId[];
  /** More would not fit on a small phone. */
  most: number;
  /** Without these there would be no way to some parts of the app. */
  locked: ButtonId[];
  offer: ButtonId[];
}> = {
  top: {
    start: ['groups', 'star'],
    most: 3,
    locked: [],
    offer: ['groups', 'star', 'speak', 'words', 'toc', 'prev', 'next', 'note', 'find', 'copy', 'copyArticle', 'share', 'newTab', 'tabs', 'smaller', 'bigger', 'theme'],
  },
  bottom: {
    start: ['search', 'words', 'toc', 'speak', 'prev', 'more'],
    most: 6,
    locked: ['more'],
    offer: ['search', 'words', 'toc', 'speak', 'prev', 'next', 'star', 'note', 'find', 'copy', 'copyArticle', 'share', 'groups', 'newTab', 'tabs', 'pageDown', 'pageUp', 'nextDict', 'prevDict',
      'smaller', 'bigger', 'theme', 'paste', 'random', 'favorites', 'progress', 'dicts', 'settings', 'more'],
  },
  main: {
    start: ['home', 'favorites', 'progress', 'dicts', 'settings', 'more'],
    most: 7,
    locked: ['home', 'more'],
    offer: ['home', 'favorites', 'progress', 'dicts', 'settings', 'review', 'random', 'paste', 'newTab', 'tabs', 'groups', 'theme', 'pageDown', 'pageUp', 'more'],
  },
};

/** What stands in a bar now. */
export function bar(place: Place): ButtonId[] {
  const own = prefs.bars[place];
  if (!own) return places[place].start;
  // A copy of the settings may come from another version.
  const list = own.list.filter((id) => id in buttons);
  for (const id of places[place].locked) if (!list.includes(id)) list.push(id);
  return list;
}
export const arrange = (place: Place, list: ButtonId[]) => (prefs.bars[place] = { list });
