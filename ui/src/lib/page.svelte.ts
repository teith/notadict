// A word on the screen, or one that waits in memory to come back at once.
import type { Found } from './backend';
import { prefs } from './settings.svelte.ts';
import type { Spot } from './tabs';

export interface View {
  /** `mine`: the reader asked for this dictionary. */
  jump(id: string, mine?: boolean): void;
  /** To the next or the previous dictionary. */
  turn(by: number): void;
  /** One screen down or up. */
  flip(by: number): void;
  /** To the very end of the page or to its start. */
  edge(by: number): void;
  /** To the last dictionary or to the first one. */
  far(by: number): void;
  /** Folds all dictionaries, or unfolds them when none is open. */
  sweep(): void;
  free(): void;
  /** The dictionary with an open article at this height of the window, or the nearest one. */
  at(y: number): string;
  /**
   * The text is about to change its size: remembers the line at this height of the window, or the
   * first one. The answer keeps it in its place for a moment, and is called before every change.
   */
  steady(y?: number): Promise<() => void>;
  /** Remembers how high the card of a dictionary stands; the answer puts it there again when others came or went. */
  hold(id: string): () => void;
}

/** How many cards a page has before there is a word for it, as many as are loaded at once. */
export const SEATS = 3;

let last = 0;
export class WordPage {
  /** Another page with the same key takes its place and its cards. */
  key = ++last;
  /** For throwing away the page not seen for the longest time. */
  seen = 0;
  /** What the core has found, in the usual order. */
  answer = $state.raw<Found>();
  /** That it is being looked for. */
  asked?: Promise<Found | undefined>;
  /** The same with the dictionary of the link in front. */
  found = $derived.by(() => {
    const at = this.link ? (this.answer?.dicts.findIndex((d) => d.id === this.link) ?? -1) : -1;
    if (!this.answer || at < 1) return this.answer;
    const { dicts } = this.answer;
    return { ...this.answer, dicts: [dicts[at], ...dicts.filter((_, i) => i !== at)] };
  });
  /** Dictionaries on the page; a button brings the rest. */
  shown = $derived.by(() => {
    const dicts = this.found?.dicts ?? [];
    if (this.everything) return dicts;
    // Without the word in that dictionary the others are better than nothing.
    if (!this.listed && prefs.linkDict === 'only' && this.link && dicts[0]?.id === this.link) return dicts.slice(0, 1);
    return prefs.stopAfter ? dicts.slice(0, prefs.stopAfter) : dicts;
  });
  /** The dictionaries that have got the cards which were there before the word. */
  seats: string[] = [];
  /** How many articles have come together with the answer. */
  made = 0;
  /** The dictionary being read. */
  current = $state('');
  /** The one that the reader has gone to by hand since the word was opened. */
  reached = $state('');
  /** Cards opened or closed on this page only. */
  opened = $state<Record<string, boolean>>({});
  /** Whether all others are open, once they were folded or unfolded together. */
  all = $state<boolean>();
  /** Where the dictionary being read was before that, and where the page came to stand. */
  folded?: { id: string; top: number; at: number };
  /** All dictionaries, however many the settings allow at once. */
  everything = $state(false);
  /** Matches of the search on the page. */
  hits = $state<Record<string, number>>({});
  /** The first recording of each dictionary. */
  voices: Record<string, string> = {};
  /** Opened, not returned to, and not read aloud yet. */
  fresh = true;
  /** Made before anybody has chosen it: only what will be seen at first is loaded until then. */
  ahead = false;
  /** The part of the article a link leads to, and how many times it was followed. */
  place = $state({ name: '', times: 0 });
  /** How many times it was followed when each dictionary last went there. */
  went: Record<string, number> = {};
  /** The word comes from the list of that dictionary: it is the first one, whatever is set for links. */
  listed = $state(false);
  private get link() {
    return (this.listed || prefs.linkDict) && this.from;
  }
  /** Where to go when enough of the page is there. */
  want: number;
  scroll: number;
  view?: View;

  constructor(readonly tab: number, readonly word: string, scroll = 0, /** Id of the dictionary whose link led here. */ readonly from?: string, public spot?: Spot) {
    this.want = this.scroll = scroll;
  }
}
