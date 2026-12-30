import { fetchPicture, type Backend } from './backend';

export function browser(): Backend {
  const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
  const waiting = new Map<number, { ok: (v: any) => void; fail: (e: string) => void; progress?: (n: string, p: number) => void }>();
  let last = 0;
  worker.onmessage = ({ data }) => {
    const w = waiting.get(data.id);
    if (!w) return;
    if ('progress' in data) return w.progress?.(data.name, data.progress);
    waiting.delete(data.id);
    if ('error' in data) w.fail(data.error);
    else w.ok(data.result);
  };
  const send = (method: string, args: unknown, progress?: (n: string, p: number) => void) =>
    new Promise<any>((ok, fail) => {
      waiting.set(++last, { ok, fail, progress });
      worker.postMessage({ id: last, method, args });
    });
  return {
    copies: true,
    call: (method, args) => send(method, args),
    add: async (files, progress) => {
      if (!files?.length) return false;
      await send('import', files, progress);
      return true;
    },
    place: async () => null,
    openFolder: async () => false,
    remove: (paths) => send('remove', paths),
    folders: async () => [],
    forgetFolder: async () => {},
    speak: async (text, lang) => {
      if (!('speechSynthesis' in window)) throw 'no speech';
      const u = new SpeechSynthesisUtterance(text);
      u.lang = lang;
      speechSynthesis.cancel();
      speechSynthesis.speak(u);
    },
    open: (url) => void window.open(url, '_blank', 'noopener'),
    picture: fetchPicture,
    paste: () => navigator.clipboard.readText(),
    copy: (text) => navigator.clipboard.writeText(text),
    share: async (title, text) => {
      if (!navigator.share) return false;
      // Closing the list of apps is not a failure.
      await navigator.share({ title, text }).catch(() => {});
      return true;
    },
    languageNames: async () => ({}),
    save: async (name, text) => {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
      a.download = name;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
      return false;
    },
    theme: (_, color) => document.querySelector('meta[name=theme-color]')?.setAttribute('content', color),
    start: async () => ({ query: new URLSearchParams(location.search).get('q') ?? undefined }),
    onQuery: () => {},
    onNight: () => {},
    onSystemColors: () => {},
    onSystemFont: () => {},
    popupFull: () => {},
    dock: () => {},
    reading: () => {},
    follow: () => {},
    volumeKeys: () => {},
    tick: (how) => void navigator.vibrate?.({ light: 8, medium: 16, strong: 30 }[how]),
    busy: async () => true,
    openMain: () => {},
    close: () => {},
  };
}
