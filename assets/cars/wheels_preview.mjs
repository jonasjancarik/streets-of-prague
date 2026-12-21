// The wheels of src/streetWheels.ts as loose vertices, for studio.py (wheels=FILE).
//   node assets/cars/wheels_preview.mjs FILE KIND x radius z width …
import { registerHooks } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import ts from 'typescript';
registerHooks({ load(url, ctx, next) {
  if (!url.endsWith('.ts')) return next(url, ctx);
  return { format: 'module', shortCircuit: true, source: ts.transpileModule(readFileSync(new URL(url), 'utf8'), {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext } }).outputText };
} });
const { buildStreetWheels } = await import('../../src/streetWheels.ts');
const [file, kind, ...mounts] = process.argv.slice(2);
const out = [];
for (const g of buildStreetWheels(kind, mounts.map(Number))) {
  const at = g.index ? Array.from(g.index.array) : Array.from({ length: g.attributes.position.count }, (_, i) => i);
  for (const i of at) for (const [name, size] of [['position', 3], ['normal', 3], ['color', 3], ['hinge', 3], ['painted', 1]])
    for (let c = 0; c < size; c++) out.push(g.attributes[name]?.array[i * size + c] ?? 0);
}
writeFileSync(file, Buffer.from(new Float32Array(out).buffer));
console.log(kind, out.length / 39, 'triangles');
