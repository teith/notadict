// Writes ui/public/licenses.txt: the licence of the app and those of everything inside it.
// Run it after a change of dependencies: node scripts/licenses.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const run = (...args) => execFileSync('cargo', args, { encoding: 'utf8', maxBuffer: 1 << 28 });
const read = (file) => readFileSync(file, 'utf8').replace(/\r\n?/g, '\n').trim();

const dirs = new Map(JSON.parse(run('metadata', '--format-version', '1')).packages
  .filter((p) => p.source).map((p) => [`${p.name} ${p.version}`, { dir: dirname(p.manifest_path), licence: p.license ?? 'see the text' }]));
const inside = new Set();
for (const [crate, target] of [['dict-app', 'aarch64-linux-android'], ['dict-app', 'armv7-linux-androideabi'], ['dict-wasm', 'wasm32-unknown-unknown']]) {
  for (const line of run('tree', '-p', crate, '-e', 'normal', '--target', target, '--prefix', 'none', '--format', '{p}').split('\n')) {
    const m = line.match(/^(\S+) v(\S+)/);
    if (m && dirs.has(`${m[1]} ${m[2]}`)) inside.add(`${m[1]} ${m[2]}`);
  }
}
const parts = [...inside].map((name) => ({ name, ...dirs.get(name) }));
for (const name of ['svelte', '@tauri-apps/api', '@material/material-color-utilities']) {
  const dir = join('node_modules', name);
  const p = JSON.parse(read(join(dir, 'package.json')));
  parts.push({ name: `${name} ${p.version}`, dir, licence: p.license });
}
parts.push({ name: 'lsd2dsl', dir: 'crates/core/tests/fixtures/lsd', licence: 'MIT' });
parts.push({ name: 'pl_mpeg', dir: 'third_party/pl_mpeg', licence: 'MIT' });
parts.sort((a, b) => a.name.localeCompare(b.name, 'en'));

/** Many share the same text word for word. */
const texts = new Map();
for (const p of parts) {
  const files = existsSync(p.dir) ? readdirSync(p.dir, { withFileTypes: true }).filter((f) => f.isFile() && /^(un)?licen[cs]e|^copying|^notice|^copyright/i.test(f.name)) : [];
  for (const f of files) {
    const text = read(join(p.dir, f.name));
    if (text) texts.set(text, [...(texts.get(text) ?? []), p.name]);
  }
}
const line = '='.repeat(72);
const out = [
  'notadict is free software under the GNU General Public License, version 3 or any later version.',
  'It comes with ABSOLUTELY NO WARRANTY. Source code: https://github.com/teith/notadict',
  '', line, 'Inside the app', line, '',
  ...parts.map((p) => `${p.name}: ${p.licence}`),
  'AndroidX, Kotlin libraries, OkHttp, Okio: Apache-2.0',
  '', line, 'notadict: GNU General Public License', line, '', read('LICENSE'), '',
  ...[...texts].flatMap(([text, names]) => [line, [...new Set(names)].join(', '), line, '', text, '']),
];
writeFileSync('ui/public/licenses.txt', out.join('\n'));
const bare = parts.filter((p) => ![...texts.values()].some((names) => names.includes(p.name)));
console.log(`${parts.length} parts, ${texts.size} texts`);
if (bare.length) console.log('no text of their own:', bare.map((p) => `${p.name} (${p.licence})`).join(', '));
const wrong = parts.filter((p) => /GPL-2\.0(?!-or-later)|^see/.test(p.licence));
if (wrong.length) {
  console.error('do not fit GPL-3.0-or-later:', wrong.map((p) => p.name).join(', '));
  process.exit(1);
}
