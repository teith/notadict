// A word on the screen, or one that waits in memory to come back at once.
import type { Found } from './backend';

export interface View {
  jump(id: string): void;
  /** To the next or the previous dictionary. */
  turn(by: number): void;
  /** One screen down or up. */
  flip(by: number): void;
  free(): void;
}

let last = 0;
export class WordPage {
  readonly key = ++last;
  /** For throwing away the page not seen for the longest time. */
  seen = 0;
  found = $state.raw<Found>();
  /** The dictionary being read. */
  current = $state('');
  /** Cards opened or closed on this page only. */
  opened = $state<Record<string, boolean>>({});
  /** All dictionaries, however many the settings allow at once. */
  everything = $state(false);
  /** Matches of the search on the page. */
  hits = $state<Record<string, number>>({});
  /** How many times pictures were loaded into the articles of each dictionary. */
  pictures = $state<Record<string, number>>({});
  /** The first recording of each dictionary. */
  voices: Record<string, string> = {};
  /** Has not been read aloud yet. */
  fresh = true;
  /** The part of the article a link leads to, and how many times it was followed. */
  place = $state({ name: '', times: 0 });
  /** How many times it was followed when each dictionary last went there. */
  went: Record<string, number> = {};
  /** Where to go when enough of the page is there. */
  want: number;
  scroll: number;
  view?: View;

  constructor(readonly tab: number, readonly word: string, scroll = 0) {
    this.want = this.scroll = scroll;
  }
}
