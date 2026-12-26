import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import rtl from 'postcss-rtlcss';
import { Mode } from 'postcss-rtlcss/options';
import { defineConfig, type Plugin } from 'vite';
import * as drawn from './src/lib/icons.ts';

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

/** Icons are drawn here, and the app gets what comes out: see outline.ts. */
const icons: Plugin = {
  name: 'icons',
  load: (id) => id.endsWith('/lib/icons.ts') ? Object.entries(drawn).map(([name, value]) => `export const ${name} = ${JSON.stringify(value)};\n`).join('') : undefined,
};

/** Runs a part of the app. One that is not there yet is read first, and its importer waits for a promise of it. */
const runtime = `var parts = {}, told = {}, folder = document.currentScript.src.replace(/[^/]*$/, '');
function part(name, run) {
  var exports = {};
  run(require, exports);
  parts[name] = exports;
  if (told[name]) told[name](exports);
}
function require(name) {
  return parts[name] || (parts[name] = new Promise(function (done, fail) {
    var script = document.createElement('script');
    told[name] = done;
    script.src = folder + name;
    script.onerror = function () { delete parts[name]; fail(new Error(name)); };
    document.head.appendChild(script);
  }));
}
window.part = part;
`;
/**
 * The app itself must start on the WebView of Android 7, which knows no modules: what it begins with
 * are plain scripts, and the rest are scripts that it adds when it needs them.
 */
const plainScripts: Plugin = {
  name: 'plain-scripts',
  apply: 'build',
  generateBundle: { order: 'post', handler(_, files) {
    const chunks = Object.values(files).filter((f) => f.type === 'chunk'), entry = chunks.find((c) => c.isEntry)!;
    const wrapped = (c: (typeof chunks)[number]) => `part("./${c.fileName.replace(/.*\//, '')}", (function (require, exports) {\n${c.code}}));\n`;
    const begin = new Set<(typeof chunks)[number]>();
    // Each after those that it cannot do without.
    const add = (c: (typeof chunks)[number]) => {
      for (const name of c.imports) add(chunks.find((x) => x.fileName === name)!);
      begin.add(c);
    };
    add(entry);
    for (const c of chunks) {
      if (begin.has(c)) continue;
      const lost = c.imports.find((name) => !chunks.some((x) => x.fileName === name && begin.has(x)));
      if (lost) this.error(`${c.fileName} needs ${lost}, which may not be there yet`);
      c.code = wrapped(c);
    }
    // Browsers read scripts side by side, each on another core, so there are several of them.
    let code = `(function () {\n${runtime}})();\n`;
    const scripts: string[] = [];
    for (const c of begin) {
      code += wrapped(c);
      // Not worth a script of its own. And the entry has nothing in it but a call of the app.
      if (c !== entry && (code.length < 5000 || c.name === 'app')) {
        delete files[c.fileName];
        continue;
      }
      // Nearly all of it is called by the time the app is drawn. Otherwise browsers read each function
      // twice, and the second time when it is called, one by one. Works from Chrome 136 on.
      c.code = `//# allFunctionsCalledOnLoad\n${code}`;
      code = '';
      scripts.push(`<script defer src="./${c.fileName}"></script>`);
    }
    const page = files['index.html'];
    if (page?.type === 'asset') page.source = String(page.source).replace(/<script type="module".*?<\/script>/, scripts.join('\n    '));
    const read = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\/# sourceMappingURL.*/, '');
    this.emitFile({ type: 'asset', fileName: 'old.js', source: read('../node_modules/core-js-bundle/minified.js') + '\n' + read('./old.js') });
  } },
};

/** A site may be far away: its parts are asked for together, and not when each one is needed. */
const together: Plugin = {
  name: 'together',
  apply: 'build',
  transformIndexHtml: { order: 'post', handler: (_, { bundle }) =>
    Object.values(bundle ?? {}).filter((f) => f.type === 'chunk' && !f.isEntry)
      .map((f) => ({ tag: 'link', attrs: { rel: 'modulepreload', crossorigin: true, href: `./${f.fileName}` }, injectTo: 'head' as const })) },
};

export default defineConfig(({ mode }) => ({
  root: import.meta.dirname,
  base: './',
  plugins: [svelte(), icons, plainScopes, mode === 'web' ? together : plainScripts, { name: 'title', transformIndexHtml: (html: string) => html.replace('%NAME%', conf.productName) }],
  // Left and right change places under [dir=rtl], so styles are written for one direction only.
  css: { postcss: { plugins: [rtl({ mode: Mode.override })] } },
  define: { __APP_NAME__: JSON.stringify(conf.productName), __APP_VERSION__: JSON.stringify(conf.version) },
  resolve: {
    alias: { '#browser': fileURLToPath(new URL(`./src/lib/${mode === 'web' ? '' : 'no-'}browser.ts`, import.meta.url)) },
  },
  worker: { format: 'es' },
  build: mode === 'web'
    ? { outDir: '../dist/web', emptyOutDir: true, target: 'chrome80', cssCodeSplit: false }
    : {
        outDir: '../dist/app', emptyOutDir: true, target: 'chrome51', modulePreload: false, cssCodeSplit: false,
        rolldownOptions: {
          checks: { emptyImportMeta: false },
          output: {
            format: 'cjs', strictExecutionOrder: true,
            // Each takes along all that it needs, and the three come out nearly the same size.
            codeSplitting: { groups: [
              { name: 'svelte', test: /\/node_modules\/(svelte|esm-env|clsx)\//, priority: 2 },
              { name: 'card', test: /\/ui\/src\/lib\/Card\.svelte$/, priority: 1 },
              { name: 'app', test: /\/ui\/src\/(main\.ts|App\.svelte)$/ },
            ] },
          },
        },
      },
  server: { port: 1420, strictPort: true, host: process.env.TAURI_DEV_HOST || false },
}));
