// Run the game's own street and overhead builders. Both use the bin atlas.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import ts from 'typescript';

registerHooks({ load(url, ctx, next) {
  if (!url.endsWith('.ts')) return next(url, ctx);
  const compilerOptions = { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext };
  const { outputText } = ts.transpileModule(readFileSync(new URL(url), 'utf8'), { compilerOptions });
  return { format: 'module', shortCircuit: true, source: outputText };
} });
const { furnitureModels } = await import('../src/furnitureModels.ts');
const { furnitureOverview } = await import('../src/furnitureOverview.ts');
const { KIND, FLAT_FURNITURE, KNOCKABLE } = await import('../src/map/furniture.ts');
const root = new URL('../', import.meta.url);
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
function writeBank(name, kinds, flat, knockable = false) {
  const parts = [], meshes = [];
  for (const [view, models] of [['street', furnitureModels()], ['overview', furnitureOverview()]]) {
    const attributes = ['position', 'normal', 'color'];
    if (view === 'street') attributes.push('uv');
    for (const kind of kinds) {
      assert.equal(FLAT_FURNITURE.has(kind), flat);
      assert.equal(KNOCKABLE.has(kind), knockable);
      const g = models[kind], count = g.attributes.position.count;
      assert.equal(g.index, null);
      assert.deepEqual(Object.keys(g.attributes).sort(), [...attributes].sort());
      g.computeBoundingBox();
      const stride = view === 'street' ? 44 : 36;
      const bytes = Buffer.alloc(count * stride);
      let at = 0;
      for (let i = 0; i < count; i++) for (const key of attributes) {
        const a = g.attributes[key];
        assert.equal(a.count, count);
        for (let k = 0; k < a.itemSize; k++) {
          const value = a.array[i * a.itemSize + k];
          assert(Number.isFinite(value));
          at = bytes.writeFloatLE(value, at);
        }
      }
      assert.equal(at, bytes.length);
      meshes.push({ view, kind, count, stride, bounds: [g.boundingBox.min.toArray(), g.boundingBox.max.toArray()] });
      parts.push(bytes);
    }
  }
  const data = Buffer.concat(parts);
  const files = ['src/furnitureModels.ts', 'src/furnitureOverview.ts', 'src/map/furniture.ts', 'scripts/rust-generate-furniture-paving.mjs'];
  if (knockable) files.push('src/looseFurniture.ts');
  const metadata = { meshes, bytes: data.length, sha256: sha(data),
    source_hashes: Object.fromEntries(files.map(f => [f, sha(readFileSync(new URL(f, root)))])) };
  writeFileSync(new URL(`rust/assets/${name}-v1.bin`, root), data);
  writeFileSync(new URL(`rust/assets/${name}-v1.json`, root), JSON.stringify(metadata, null, 2) + '\n');
  console.log(JSON.stringify({ meshes, bytes: data.length, sha256: metadata.sha256 }));
}
writeBank('furniture-paving', [KIND.stolperstein, KIND.treeGrate], true);
writeBank('furniture-fixed', [KIND.wallPostBox, KIND.advertisingColumn, KIND.drinkingFountain], false);
writeBank('furniture-street-props', [
  KIND.planter, KIND.bikeStand, KIND.parkingMachine, KIND.bollard,
  KIND.postBox, KIND.cabinet, KIND.posterCase,
  KIND.paper, KIND.plastic, KIND.cartons, KIND.metal, KIND.glass, KIND.clearGlass,
], false, true);
