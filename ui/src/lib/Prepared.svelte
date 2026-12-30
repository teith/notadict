<script lang="ts">
  // What dictionaries are prepared for besides looking words up: two things that do not depend on
  // each other, and what all of them know together, each with a switch of its own and with what has become of it.
  import { backend, type Dict } from './backend';
  import { number, t } from './i18n';
  import { languageName } from './lang';
  import { cannot, failed, learnRead, now, over, read, wanted, wish, type Kind } from './prepare.svelte.ts';
  import { prefs, tiedOn, webOn } from './settings.svelte.ts';

  let { dicts }: { dicts: Dict[] } = $props();

  let ready = $derived(dicts.filter((d) => d.enabled && d.state === 'ready'));
  // Whatever is indexed anew has lost what was prepared.
  let state = $derived(ready.map((d) => `${d.id} ${d.words}`).join());
  $effect(() => {
    void state;
    void learnRead();
  });

  let kinds = $derived.by(() => {
    const some = ready.filter(wanted);
    const size = number(Math.max(1, Math.round(some.reduce((n, d) => n + (d.texts ? 0 : d.size), 0) / 2e6)));
    return [
      row('related', t('prepRelated'), t('prepRelatedAbout'), tiedOn(), ready, (d) => read.has(d.id), over.related),
      ...(tiedOn() && prefs.panelAllTied ? [web()] : []),
      row('texts', t('prepTexts'), t('prepTextsAbout', size), prefs.textsAhead, some, (d) => d.texts, some.every((d) => d.texts || cannot(d))),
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
      : !on ? t('prepWebAbout') : over.web ? t('prepAll') : t('prepWaits');
    return { kind: 'web' as Kind, name: t('prepWeb'), on, part, lines: [line] };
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
      : [about, done ? count : ''];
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
      {#if k.part !== undefined}<i style:transform={`scaleX(${k.part})`}></i>{/if}
    </li>
  {/each}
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
