<script lang="ts">
  // What dictionaries are prepared for besides looking words up: two things that do not depend on
  // each other, and what all of them know together, each with a switch of its own and with what has become of it.
  import { backend, type Dict, type Room } from './backend';
  import { number, problem, size, t } from './i18n';
  import { languageName } from './lang';
  import { cannot, clear, failed, learnRead, now, over, read, roomOf, wanted, wish, type Kind } from './prepare.svelte.ts';
  import { prefs, tiedOn, webOn } from './settings.svelte.ts';

  let { dicts, onsay }: { dicts: Dict[]; onsay: (text: string) => void } = $props();

  let ready = $derived(dicts.filter((d) => d.enabled && d.state === 'ready'));
  // Whatever is indexed anew has lost what was prepared.
  let known = $derived(ready.map((d) => `${d.id} ${d.words}`).join());
  $effect(() => {
    void known;
    void learnRead();
  });

  /** What the files take. It grows with each dictionary that gets ready. */
  let room = $state.raw<Room>();
  let grows = $derived(`${known} ${read.size} ${dicts.filter((d) => d.texts).length} ${over.web}`);
  $effect(() => {
    void grows;
    let gone = false;
    backend.call('room', {}).then((r) => !gone && (room = r), () => {});
    return () => (gone = true);
  });
  let clearing = $state<Kind>();
  async function empty(kind: Kind, name: string) {
    if (!confirm(t(kind === 'web' ? 'prepClearWeb' : 'prepClearAsk', name))) return;
    clearing = kind;
    try {
      room = await clear(kind);
    } catch (e) {
      onsay(t('error', problem(e)));
    }
    clearing = undefined;
  }

  let kinds = $derived.by(() => {
    const some = ready.filter(wanted);
    const left = some.filter((d) => !d.texts && !cannot(d));
    // Nothing more will take any room. Single dictionaries may have been made ready while the switch is off.
    const about = left.length || !some.length ? t('prepTextsAbout', roomOf(left)) : t(some.every((d) => d.texts) ? 'prepAll' : 'prepFailed');
    return [
      row('related', t('prepRelated'), t('prepRelatedAbout'), tiedOn(), ready, (d) => read.has(d.id), over.related),
      ...(tiedOn() && prefs.panelAllTied ? [web()] : []),
      row('texts', t('prepTexts'), about, prefs.textsAhead, some, (d) => d.texts, !left.length),
    ];
  });
  function turn(kind: Kind, on: boolean) {
    wish(kind, on);
    // It takes long, so it will be left alone with it.
    if (on) backend.askToTell?.();
  }
  /** It is of all dictionaries, and comes after them. */
  function web() {
    const on = webOn(), part = now.kind === 'web' ? now.part : undefined;
    const line = part !== undefined ? t('prepNow', `${Math.round(part * 100)}%${now.id ? `: ${languageName(now.id)}` : ''}`)
      : !on ? t('prepWebAbout') : over.web ? t('prepAll') : t(over.later ? 'prepLater' : 'prepWaits');
    const short = on && over.web && over.short.length ? [t('prepShort', over.short.map(languageName).join(', '))] : [];
    return { kind: 'web' as Kind, name: t('prepWeb'), on, part, lines: [line, ...short] };
  }
  /** `over`: nothing more will come. */
  function row(kind: Kind, name: string, about: string, on: boolean, all: Dict[], has: (d: Dict) => boolean, over: boolean) {
    const done = all.filter(has).length;
    const count = t('prepReady', `${number(done)} / ${number(all.length)}`);
    // A single dictionary may be made ready while the switch is off.
    const work = now.kind === kind ? now : undefined;
    const lines = work ? [t('prepNow', `${Math.round(work.part * 100)}%: ${dicts.find((d) => d.id === work.id)?.name ?? ''}`), all.length > 1 ? count : '']
      : on && done === all.length ? [t('prepAll')]
      // It may also wait for the end of the start or for a quiet moment, and then there is no turn to wait for.
      : on ? [over ? t('prepFailed') : now.kind ? t('prepWaits') : '', count]
      : [about, done && done < all.length ? count : ''];
    return { kind, name, on, part: work?.part, lines: lines.filter(Boolean) };
  }
</script>

<ul class="grouped">
  {#each kinds as k (k.kind)}
    <li>
      <label>
        <span><b>{k.name}</b>{#each k.lines as line, i (i)}<small class={{ one: k.on || k.part !== undefined }}>{line}</small>{/each}</span>
        <input type="checkbox" role="switch" checked={k.on} onchange={(e) => turn(k.kind, e.currentTarget.checked)} />
      </label>
      {#if room?.[k.kind]}<button disabled={!!clearing} onclick={() => empty(k.kind, k.name)}>{t('prepClear', size(room[k.kind]))}</button>{/if}
      {#if k.part !== undefined}<i style:transform={`scaleX(${k.part})`}></i>{/if}
    </li>
  {/each}
  {#if room?.words}<li class="rest">{t('prepWords', size(room.words))}</li>{/if}
</ul>

<style>
  ul {
    margin: 0 12px 12px;
    padding: 0;
    border-radius: var(--group-outer);
    list-style: none;
    overflow: hidden;
  }
  li {
    position: relative;
    background: var(--m3-surface-high);
  }
  li + li {
    margin-top: 2px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    /* Room for the two lines: nothing below moves when one of them goes. */
    min-height: 80px;
    padding: 9px 14px 11px 18px;
  }
  span {
    flex: 1;
    min-width: 0;
  }
  b {
    display: block;
    font-size: 16px;
    font-weight: 500;
  }
  small {
    display: block;
    margin-top: 1px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  button {
    display: block;
    min-height: 44px;
    margin-top: -8px;
    padding: 0 18px 6px;
    color: var(--accent);
    font-size: 14px;
  }
  button:disabled {
    opacity: 0.5;
  }
  .rest {
    padding: 12px 18px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.35;
  }
  .one {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  input {
    flex: none;
  }
  i {
    position: absolute;
    right: 18px;
    bottom: 0;
    left: 18px;
    height: 3px;
    border-radius: 2px;
    background: var(--accent);
    transform-origin: left;
    transition: transform 0.3s linear;
  }
</style>
