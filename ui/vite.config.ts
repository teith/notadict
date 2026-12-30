import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import rtl from 'postcss-rtlcss';
import { Mode } from 'postcss-rtlcss/options';
import { build, defineConfig, type Plugin, type Rolldown } from 'vite';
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

/** Runs a module that Node cannot run by itself: the library that counts colours is written for bundlers. */
async function run(entry: string): Promise<object> {
  const built = await build({ configFile: false, logLevel: 'error', build: { write: false, minify: false, lib: { entry, formats: ['es'] } } });
  return import(`data:text/javascript,${encodeURIComponent((built as Rolldown.RolldownOutput[])[0].output[0].code)}`);
}

/** Icons are drawn here and the first colours counted, and the app gets what comes out: see outline.ts and colors.ts. */
const ready: Plugin = {
  name: 'ready',
  async load(id) {
    const all = id.endsWith('/lib/icons.ts') ? drawn : id.endsWith('/lib/colors.ts') ? await run(id) : undefined;
    return all && Object.entries(all).map(([name, value]) => `export const ${name} = ${JSON.stringify(value)};\n`).join('');
  },
};

interface Node { type: string; start: number; end: number; name?: string; left?: Node; argument?: Node }
/** Calls `f` with every node of a script. */
function visit(node: unknown, f: (x: Node) => void) {
  if (!node || typeof node !== 'object') return;
  if ('type' in node) f(node as Node);
  for (const v of Object.values(node)) visit(v, f);
}

/**
 * Android 7 knows no private fields. What replaces them there, for each a map from objects to values,
 * took a good part of the time until the first frame, on new browsers too. So they become plain ones.
 */
const plainFields: Plugin = {
  name: 'plain-fields',
  transform: { order: 'post', handler(code, id) {
    if (!/\/node_modules\/svelte\/|\.svelte(\.ts)?$/.test(id) || !/[.\s]#\w/.test(code)) return;
    const fields: Node[] = [], asked = new Set<Node | undefined>();
    visit(this.parse(code), (x) => {
      if (x.type === 'PrivateIdentifier') fields.push(x);
      // `#field in object`
      if (x.type === 'BinaryExpression') asked.add(x.left);
    });
    for (const x of fields.sort((a, b) => b.start - a.start)) {
      code = code.slice(0, x.start) + (asked.has(x) ? `'$${x.name}'` : `$${x.name}`) + code.slice(x.end);
    }
    return { code, map: null };
  } },
};

/**
 * A part of the app runs when somebody needs it for the first time. One that is not there yet is read
 * first, and its importer waits for a promise of it.
 */
const runtime = `var parts = {}, waiting = {}, told = {}, folder = document.currentScript.src.replace(/[^/]*$/, '');
function part(name, run, now) {
  waiting[name] = run;
  if (now) take(name);
  if (told[name]) told[name](take(name));
}
function take(name) {
  var run = waiting[name], exports = parts[name] = {};
  delete waiting[name];
  run(require, exports);
  return exports;
}
function require(name) {
  return waiting[name] ? take(name) : parts[name] || (parts[name] = new Promise(function (done, fail) {
    var script = document.createElement('script');
    told[name] = done;
    script.src = folder + name;
    script.onerror = function () { delete parts[name]; fail(new Error(name)); };
    document.head.appendChild(script);
  }));
}
window.part = part;
`;

/** How the bundler writes what a part gives to others: a function for each name. */
const GIVEN = /Object\.defineProperty\(exports,\s*["'`]([\w$]+)["'`],\s*\{\s*enumerable:\s*(?:!0|true),\s*get:\s*function\s*\(\)\s*\{\s*return ([\w$]+);?\s*\}\s*\}\)/;
/**
 * It does so because a name may get another value. Most never do and are given as they are here, for
 * older browsers read each function on its own when it is called.
 */
function given(code: string, tree: unknown) {
  const changed = new Set<string>();
  visit(tree, (x) => {
    const to = /^(AssignmentExpression|For(In|Of)Statement)$/.test(x.type) ? x.left : x.type === 'UpdateExpression' ? x.argument : undefined;
    // Better too many than too few: names of other scopes are taken along.
    if (to?.type !== 'MemberExpression') visit(to, (y) => y.name && changed.add(y.name));
  });
  // At the end of a part all names have their values.
  return code.replace(new RegExp(`(?:${GIVEN.source}[,;\\s]*)+$`), (end) =>
    end.replace(new RegExp(GIVEN, 'g'), (all, name, own) => changed.has(own) ? all : `exports.${name}=${own}`));
}

/**
 * The app itself must start on the WebView of Android 7, which knows no modules: what it begins with
 * are plain scripts, and the rest are scripts that it adds when it needs them.
 */
const plainScripts: Plugin = {
  name: 'plain-scripts',
  apply: 'build',
  generateBundle: { order: 'post', handler(_, files) {
    const chunks = Object.values(files).filter((f) => f.type === 'chunk'), entry = chunks.find((c) => c.isEntry)!;
    const called = (name: string) => chunks.find((c) => c.fileName === name)!;
    const wrapped = (c: (typeof chunks)[number]) =>
      `part("./${c.fileName.replace(/.*\//, '')}", (function (require, exports) {\n${given(c.code, this.parse(c.code))}})${c === entry ? ', true' : ''});\n`;
    const begin = new Set<(typeof chunks)[number]>();
    // Each after those that it cannot do without.
    const add = (c: (typeof chunks)[number]) => {
      for (const name of c.imports) add(called(name));
      begin.add(c);
    };
    // The entry asks for the app when its texts are there, and by then the app should have been read.
    for (const name of entry.dynamicImports) add(called(name));
    add(entry);
    for (const c of chunks) {
      if (begin.has(c)) continue;
      const lost = c.imports.find((name) => !begin.has(called(name)));
      if (lost) this.error(`${c.fileName} needs ${lost}, which may not be there yet`);
      c.code = wrapped(c);
    }
    // Browsers read scripts side by side, each on another core, so there are several of them.
    let code = `(function () {\n${runtime}})();\n`;
    const scripts: string[] = [];
    for (const c of begin) {
      code += wrapped(c);
      // Not worth a script of its own. And the entry has little more in it than a call of the app.
      if (c !== entry && (code.length < 5000 || c.name === 'app')) {
        delete files[c.fileName];
        continue;
      }
      // Nearly all of it is called by the time the app is drawn. Otherwise browsers read each function
      // twice, and the second time when it is called, one by one. Works from Chrome 136 on.
      c.code = `//# allFunctionsCalledOnLoad\n${code}`;
      code = '';
      scripts.push(c.fileName);
    }
    const page = files['index.html'];
    if (page?.type === 'asset') {
      const html = String(page.source), style = html.match(/<link rel="stylesheet"[^>]*>/)![0];
      // What the first screen shows stands in the page, and there may be much of it, see `open` in lib.rs. All
      // files are asked for before it. The style has to stay behind it, or scripts there would wait for the style.
      const early = [
        style.replace('"stylesheet"', '"preload" as="style"'),
        ...scripts.map((name) => `<link rel="preload" as="script" href="./${name}">`),
        ...scripts.map((name) => `<script defer src="./${name}"></script>`),
      ];
      page.source = html.replace(/<script type="module".*?<\/script>\s*/, '')
        .replace(/<meta charset.*?>/, (charset) => [charset, ...early].join('\n    '))
        // Nobody sees the icon of a page there, but WebView gets it and draws it as soon as it can.
        .replace(/(<link rel="icon" href=)"[^"]*"/, '$1"data:,"');
    }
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
  plugins: [svelte(), ready, plainFields, plainScopes, mode === 'web' ? together : plainScripts, { name: 'title', transformIndexHtml: (html: string) => html.replace('%NAME%', conf.productName) }],
  // Left and right change places under [dir=rtl], so styles are written for one direction only.
  css: { postcss: { plugins: [rtl({ mode: Mode.override })] } },
  define: { __APP_NAME__: JSON.stringify(conf.productName), __APP_VERSION__: JSON.stringify(conf.version),
    // Trial builds share one version number, so "About" tells them apart.
    __TRIAL__: JSON.stringify(process.env.NOTADICT_TRIAL ?? '') },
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
          transform: { assumptions: { setPublicClassFields: true, noDocumentAll: true } },
          output: {
            format: 'cjs',
            // Each takes along all that it needs, and the three come out nearly the same size.
            // What older browsers lack comes first of all.
            codeSplitting: { groups: [
              { name: 'svelte', test: /\/node_modules\/(svelte|esm-env|clsx)\/|\/ui\/src\/old\.ts$/, priority: 2 },
              { name: 'card', test: /\/ui\/src\/lib\/Card\.svelte$/, priority: 1 },
              { name: 'app', test: /\/ui\/src\/App\.svelte$/ },
            ] },
          },
        },
      },
  server: { port: 1420, strictPort: true, host: process.env.TAURI_DEV_HOST || false },
}));
