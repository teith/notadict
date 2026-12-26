import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import rtl from 'postcss-rtlcss';
import { Mode } from 'postcss-rtlcss/options';
import { defineConfig, type Plugin } from 'vite';

// The name lives in one place, the Tauri config.
const conf = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'));

/** Svelte scopes styles with `:where(.svelte-x)`, which came in Chrome 88. */
const plainScopes: Plugin = {
  name: 'plain-scopes',
  enforce: 'post',
  generateBundle: {
    order: 'post',
    handler(_, files) {
      for (const f of Object.values(files)) {
        if (f.type === 'asset' && f.fileName.endsWith('.css')) f.source = String(f.source).replace(/:where\((\.svelte-\w+)\)/g, '$1');
      }
    },
  },
};

/** The app itself must start on the WebView of Android 7, which knows no modules. */
const plainScript: Plugin = {
  name: 'plain-script',
  apply: 'build',
  generateBundle(_, files) {
    // Nearly everything is called by the time the app is drawn. Otherwise browsers read each function
    // twice, and the second time when it is called, one by one. Works from Chrome 136 on.
    for (const f of Object.values(files)) if (f.type === 'chunk') f.code = `//# allFunctionsCalledOnLoad\n${f.code}`;
    const read = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\/# sourceMappingURL.*/, '');
    this.emitFile({ type: 'asset', fileName: 'old.js', source: read('../node_modules/core-js-bundle/minified.js') + '\n' + read('./old.js') });
  },
  transformIndexHtml: { order: 'post', handler: (html) => html.replace(/<script type="module"( crossorigin)?/, '<script defer') },
};

export default defineConfig(({ mode }) => ({
  root: import.meta.dirname,
  base: './',
  plugins: [svelte(), plainScopes, mode === 'web' ? { name: 'modules' } : plainScript, { name: 'title', transformIndexHtml: (html: string) => html.replace('%NAME%', conf.productName) }],
  // Left and right change places under [dir=rtl], so styles are written for one direction only.
  css: { postcss: { plugins: [rtl({ mode: Mode.override })] } },
  define: { __APP_NAME__: JSON.stringify(conf.productName), __APP_VERSION__: JSON.stringify(conf.version) },
  resolve: {
    alias: { '#browser': fileURLToPath(new URL(`./src/lib/${mode === 'web' ? '' : 'no-'}browser.ts`, import.meta.url)) },
  },
  worker: { format: 'es' },
  build: mode === 'web'
    ? { outDir: '../dist/web', emptyOutDir: true, target: 'chrome80' }
    : { outDir: '../dist/app', emptyOutDir: true, target: 'chrome51', modulePreload: false, cssCodeSplit: false, rolldownOptions: { checks: { emptyImportMeta: false }, output: { format: 'iife' } } },
  server: { port: 1420, strictPort: true, host: process.env.TAURI_DEV_HOST || false },
}));
