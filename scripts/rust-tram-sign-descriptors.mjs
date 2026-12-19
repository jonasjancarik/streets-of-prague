// Produce the real constructor's ordered tram sign catalogue. Nothing is
// placed on a kerb until the live world supplies both sides of the track.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import ts from 'typescript';

const root = resolve(import.meta.dirname, '..');
const hex = data => createHash('sha256').update(data).digest('hex');
function select(file, names) {
  const tree = ts.createSourceFile(file, readFileSync(resolve(root, 'src', file), 'utf8'), ts.ScriptTarget.Latest, true);
  return tree.statements.filter(s => names.includes(s.name?.text)
    || (ts.isVariableStatement(s) && s.declarationList.declarations.some(d => names.includes(d.name.text))))
    .map(s => s.getText(tree)).join('\n');
}
const code = select('trams.ts', ['DWELL', 'Loop', 'headsignAt', 'prepare']) + '\n'
  + select('tramstops.ts', ['SIDE', 'CLEAR', 'MERGE', 'RETRY', 'TramStops'])
  + '\nexport {prepare};';
const { outputText } = ts.transpileModule(code, {compilerOptions: {target:ts.ScriptTarget.ES2022, module:ts.ModuleKind.ESNext}});
const { prepare, TramStops } = await import('data:text/javascript;base64,' + Buffer.from(outputText).toString('base64'));
const raw = readFileSync(resolve(root, 'public/data/praha_now/lines.json'));
const december19 = hex(raw) === 'a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd';
if (!december19) assert.equal(hex(raw), '7a03cd482a0f20f4373db204cb29714cb092d74a4d1f1d34fab548b4e87227f4');
const lines = JSON.parse(raw).lines.map(prepare);
assert.equal(lines.length, 37);
assert.equal(lines.reduce((sum, l) => sum + l.halts.length, 0), 2552);
const stops = new TramStops({lines}, null);
const signs = stops.signs.map(({name, platform, routes}, key) => {
  const descriptor = { name, platform: platform ?? null, routes };
  return { key, descriptor, descriptor_sha256: hex(JSON.stringify(descriptor)) };
});
const input = {version:2, map:'praha_now', mode:'tram', catalog_sha256:hex(raw), signs};
const data = JSON.stringify(input);
assert(Buffer.byteLength(data) < 8 * 1024 * 1024);
console.log({signs:signs.length, maxRoutes:Math.max(...signs.map(s=>s.descriptor.routes.length)), sha256:hex(data)});
if (process.argv[2]) writeFileSync(resolve(process.argv[2]), data, {flag:'wx'});
