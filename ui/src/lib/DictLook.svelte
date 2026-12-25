<script lang="ts">
  // How articles of one dictionary look, when that differs from the rest.
  import { t } from './i18n';
  import { prefs, type View } from './settings.svelte.ts';

  let { id }: { id: string } = $props();

  let view = $derived<View>(prefs.views[id] ?? {});
  let css = $derived(view.css ?? '');
  let js = $derived(view.js ?? '');
  let changed = $derived(Object.keys(view).length > 0);

  function set(of: string, part: View) {
    const next: View = { ...prefs.views[of], ...part };
    // Only what differs is kept.
    if (next.colors === undefined) delete next.colors;
    if (next.pictures === undefined) delete next.pictures;
    if (!next.scale || next.scale === 100) delete next.scale;
    if (!next.css?.trim()) delete next.css;
    if (!next.js?.trim()) delete next.js;
    if (Object.keys(next).length) prefs.views[of] = next;
    else delete prefs.views[of];
  }
  // Open articles load anew after a change, so not on every letter.
  let wait = 0;
  let typed: View = {};
  function type(part: View) {
    const of = id;
    clearTimeout(wait);
    typed = { ...typed, ...part };
    wait = window.setTimeout(() => {
      set(of, typed);
      typed = {};
    }, 500);
  }
  function reset() {
    clearTimeout(wait);
    typed = {};
    delete prefs.views[id];
  }
</script>

<details>
  <summary>{t('viewTitle')}{#if changed}<i></i>{/if}</summary>
  <label>
    <span>{t('setColors')}</span>
    <select value={String(view.colors ?? '')} onchange={(e) => set(id, { colors: e.currentTarget.value === '' ? undefined : Number(e.currentTarget.value) })}>
      <option value="">{t('viewAs')}</option>
      <option value="0">{t('colorsOwn')}</option>
      <option value="1">{t('colorsDark')}</option>
      <option value="2">{t('colorsAll')}</option>
    </select>
  </label>
  {#if (view.colors ?? prefs.colors) > 0}
    <label>
      <span>{t('setPictures')}</span>
      <select value={String(view.pictures ?? '')} onchange={(e) => set(id, { pictures: e.currentTarget.value === '' ? undefined : e.currentTarget.value === 'true' })}>
        <option value="">{t('viewAs')}</option>
        <option value="true">{t('picturesLight')}</option>
        <option value="false">{t('colorsOwn')}</option>
      </select>
    </label>
  {/if}
  <label>
    <span>{t('viewSize')}</span><output>{view.scale ?? 100}%</output>
    <input type="range" min="50" max="200" step="5" value={view.scale ?? 100} onchange={(e) => set(id, { scale: Number(e.currentTarget.value) })} />
  </label>
  <label>
    <span>{t('viewCss')}<small>{t('viewCssAbout')}</small></span>
    <textarea rows="5" spellcheck="false" autocapitalize="off" placeholder={'a { color: #304ffe }\n@media (prefers-color-scheme: dark) {\n  a { color: #9fc2ff }\n}'}
      value={css} oninput={(e) => type({ css: e.currentTarget.value })}></textarea>
  </label>
  {#if prefs.scripts}
    <label>
      <span>{t('viewJs')}<small>{t('viewJsAbout')}</small></span>
      <textarea rows="5" spellcheck="false" autocapitalize="off" dir="ltr" placeholder={"document.querySelectorAll('details')\n  .forEach((d) => (d.open = true));"}
        value={js} oninput={(e) => type({ js: e.currentTarget.value })}></textarea>
    </label>
  {/if}
  {#if changed}<button onclick={reset}>{t('viewReset')}</button>{/if}
</details>

<style>
  summary {
    min-height: 50px;
    padding: 14px 24px;
    cursor: pointer;
  }
  summary i {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin: 0 8px;
    border-radius: 50%;
    background: var(--accent);
    vertical-align: middle;
  }
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    padding: 6px 24px 10px;
    font-size: 15px;
  }
  span {
    flex: 1;
  }
  small {
    display: block;
    color: var(--dim);
    font-size: 13px;
  }
  output {
    color: var(--dim);
  }
  select,
  input,
  textarea {
    width: 100%;
  }
  textarea {
    padding: 10px 12px;
    border: 0;
    border-radius: 12px;
    background: var(--soft);
    color: var(--fg);
    font: 13px/1.5 monospace;
    resize: vertical;
  }
  button {
    min-height: 44px;
    padding: 0 24px;
    color: var(--accent);
    font-weight: 600;
  }
</style>
