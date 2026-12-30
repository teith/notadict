/** The dictionary at the top of the screen, and how far into its card that is. */
export interface Spot {
  id: string;
  into: number;
}
export interface Step {
  word: string;
  scroll: number;
  /** The same place for a page made anew: articles that are not there yet are not as high as they will be. */
  spot?: Spot;
  /** Id of the dictionary whose link led here. */
  from?: string;
  /** Not a link: the word was chosen among all words of that dictionary. */
  listed?: boolean;
}
export interface Tab extends Step {
  id: number;
  /** Words read before in this tab, and those after going back. */
  back?: Step[];
  next?: Step[];
  /** The word was taken from the list of a dictionary, and the one before the list is a step back. */
  leafed?: boolean;
  /** The day it was seen last, as 20261224. Missing in tabs from before there was this. */
  used?: number;
  /** How the first article begins, and whose it is. */
  gist?: string;
  dict?: string;
}
/** Words a tab remembers. */
const LONG = 40;

/** The word of a tab is opened once more, maybe in another way: by a link of a dictionary, or from the search, where nothing of the link is left. */
export function reopen(tab: Tab, from?: string, listed = false) {
  tab.listed = listed;
  if (tab.from !== from) Object.assign(tab, { from, scroll: 0, gist: undefined, dict: undefined });
}
/** Puts another word into a tab. Leafing through a list is one step back, however long it was. */
export function turn(tab: Tab, word: string, from?: string, leafed = false, listed = false) {
  if (tab.word === word) return reopen(tab, from, listed);
  if (!leafed || !tab.leafed) tab.back = [...(tab.back ?? []), hereIn(tab)].slice(-LONG);
  tab.next = [];
  set(tab, { word, scroll: 0, from, listed });
  tab.leafed = leafed;
}
/** To the previous word of a tab, or to the next one. */
export function step(tab: Tab, by: -1 | 1) {
  const from = by < 0 ? tab.back : tab.next;
  const to = from?.pop();
  if (!to) return;
  const here = hereIn(tab);
  if (by < 0) (tab.next ??= []).push(here);
  else (tab.back ??= []).push(here);
  set(tab, to);
}
const hereIn = ({ word, scroll, spot, from, listed }: Tab): Step => ({ word, scroll, spot, from, listed });
const set = (tab: Tab, to: Step) => Object.assign(tab, { spot: undefined, from: undefined, listed: false, leafed: false }, to, { gist: undefined, dict: undefined });
