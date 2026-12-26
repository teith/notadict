const begin = () => import('./start');
const page = window as { first?: unknown; paint?(): void; arrive?(first: unknown): void };

// A page may be loaded before there is a word for it, see Spare.kt. Then everything is read, and
// nothing runs: settings, dictionaries and the theme are to be those of the moment the word comes.
if (page.first === null) {
  page.arrive = (first) => {
    page.first = first;
    page.paint!();
    void begin();
  };
  void (window as any).__TAURI_INTERNALS__.invoke('shown');
} else void begin();
