// Actual source near wheel/cabin pages, CPU only. No browser or native JS bridge.
import { registerHooks } from 'node:module';
import { gzipSync } from 'node:zlib';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
const root = new URL('../', import.meta.url);
registerHooks({ load(url, context, next) {
  if (!url.endsWith('.ts')) return next(url, context);
  let source = readFileSync(new URL(url), 'utf8').replaceAll('import.meta.env', '({})');
  if (url.endsWith('/car.ts')) source += '\nexport { bodyGeometry };';
  return { format: 'module', shortCircuit: true, source: ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext } }).outputText };
}});
globalThis.location ??= { search: '' };
globalThis.self ??= globalThis;
globalThis.localStorage ??= { getItem: () => null, setItem: () => {} };
globalThis.ProgressEvent ??= class extends Event { constructor(t, i) { super(t); Object.assign(this, i); } };
const THREE = await import('three');
const { GLTFLoader } = await import('three/examples/jsm/loaders/GLTFLoader.js');
const { bodyGeometry, loadCars } = await import('../src/car.ts');
const base = readFileSync(new URL('public/e0af0444/cars.glb', root));
const scene = (await new GLTFLoader().setMeshoptDecoder((await import('three/examples/jsm/libs/meshopt_decoder.module.js')).MeshoptDecoder).parseAsync(base.buffer.slice(base.byteOffset, base.byteOffset + base.byteLength), '')).scene;
scene.updateMatrixWorld(true);
await loadCars('data:model/gltf-binary;base64,' + base.toString('base64'));
const classes = [['police',undefined],['police','ram'],['police_city',undefined],['police_city','ram']];
const sha = b => createHash('sha256').update(b).digest('hex');
const payloads = [], bodies = [];
let offset = 0;
for (const [type,box] of classes) {
  const g = bodyGeometry(type, box, true), node = scene.getObjectByName(type);
  const attrs = ['position', 'normal', 'color', 'hinge', 'painted'].map(n => g.getAttribute(n));
  if (!node || !g.index || attrs.some(a => !a || a.count !== attrs[0].count)) throw Error(`Incomplete source close ${type}`);
  const n = attrs[0].count, vertices = Buffer.alloc(n * 52), indices = Buffer.alloc(g.index.count * 4);
  for (let i = 0; i < n; i++) {
    let k = i * 52;
    for (const a of attrs) for (let c = 0; c < a.itemSize; c++, k += 4) {
      const v = a.array[i * a.itemSize + c];
      if (!Number.isFinite(v)) throw Error(`Nonfinite ${type} attribute`);
      vertices.writeFloatLE(v, k);
    }
  }
  for (let i = 0; i < g.index.count; i++) indices.writeUInt32LE(g.index.getX(i), i * 4);
  g.computeBoundingBox();
  bodies.push({ class: 'police', key:type+(box?'_ram':''), vertex_offset: offset, vertex_count: n, index_offset: offset + vertices.length,
    index_count: g.index.count, groups: g.groups.length ? g.groups.map(g => ({ start: g.start, count: g.count, material: g.materialIndex })) : [{ start: 0, count: g.index.count, material: 0 }],
    wheel_mounts: node.userData.wheelMounts, cabin_layout: node.userData.cabinLayout,
    bounds: [g.boundingBox.min.toArray(), g.boundingBox.max.toArray()] });
  payloads.push(vertices, indices); offset += vertices.length + indices.length;
  g.dispose();
}
const payload = Buffer.concat(payloads);
const files = ['src/car.ts', 'src/streetWheels.ts', 'src/passengerCabin.ts', 'src/registrationPlates.ts', 'src/sedanFinish.ts'];
const metadata = { format: 'sop-police-v1', source_stage: 'source-street-wheels-pre-formed-police', three_revision: THREE.REVISION,
  cars_sha256: sha(base), source_hashes: Object.fromEntries(files.map(f => [f, sha(readFileSync(new URL(f, root)))])),
  generator_sha256: sha(readFileSync(fileURLToPath(import.meta.url))), payload_sha256: sha(payload), bodies };
const json = Buffer.from(JSON.stringify(metadata)), header = Buffer.alloc(64);
header.write('SOPCOP01'); header.writeUInt32LE(1, 8); header.writeUInt32LE(json.length, 12); header.writeUInt32LE(payload.length, 16); header.writeUInt32LE(4, 20);
createHash('sha256').update(json).update(payload).digest().copy(header, 32);
const result = Buffer.concat([header, json, payload]);
if (result.length > 16 * 1024 * 1024 || json.length > 256 * 1024) throw Error('Near traffic cache budget exceeded');
const output = process.argv[2] ? path.resolve(process.argv[2]) : fileURLToPath(new URL('rust/assets/police-near-v1.bin.gz', root));
mkdirSync(path.dirname(output), { recursive: true }); writeFileSync(output, output.endsWith('.gz')?gzipSync(result,{level:9}):result);
console.log(JSON.stringify({ output, bytes: result.length, payload_bytes: payload.length, metadata_bytes: json.length, sha256: sha(result), bodies: bodies.map(b => ({ class: b.class, vertices: b.vertex_count, indices: b.index_count, groups: b.groups })) }, null, 2));
