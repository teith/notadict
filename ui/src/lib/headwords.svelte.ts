/** The list of all words of a dictionary as it was left, to come back to the same place of it. */
export class WordList {
  filter = $state('');
  /** The filter that the words were asked with; missing until there are some. */
  asked?: string;
  /** Words as they came, piece by piece. */
  pieces = $state.raw<string[][]>([]);
  /** Where the next piece begins. */
  next = $state.raw<number | null>(0);
  /** Of every piece in pixels, also of those not drawn now. */
  heights: number[] = [];
}
