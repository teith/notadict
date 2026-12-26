export interface Step {
  word: string;
  scroll: number;
  /** Id of the dictionary whose link led here. */
  from?: string;
}
export interface Tab extends Step {
  id: number;
  /** Words read before in this tab, and those after going back. */
  back?: Step[];
  next?: Step[];
  /** The word was taken from the list of a dictionary, and the one before the list is a step back. */
  leafed?: boolean;
  /** How the first article begins, and whose it is. */
  gist?: string;
  dict?: string;
}
/** Words a tab remembers. */
const LONG = 40;

/** Puts another word into a tab. Leafing through a list is one step back, however long it was. */
export function turn(tab: Tab, word: string, from?: string, leafed = false) {
  if (tab.word === word) {
    if (from) tab.from = from;
    return;
  }
  if (!leafed || !tab.leafed) tab.back = [...(tab.back ?? []), hereIn(tab)].slice(-LONG);
  tab.next = [];
  set(tab, { word, scroll: 0, from });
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
const hereIn = ({ word, scroll, from }: Tab): Step => ({ word, scroll, from });
const set = (tab: Tab, to: Step) => Object.assign(tab, { from: undefined, leafed: false }, to, { gist: undefined, dict: undefined });
