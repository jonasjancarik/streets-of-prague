// Actual GLTFLoader + roofLookup on existing survey/custom assets; CPU only.
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import proj4 from 'proj4';
import ts from 'typescript';
import { readFileSync, writeFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { createHash } from 'node:crypto';
const root = new URL('../', import.meta.url), hashes = {};
const hash = b => createHash('sha256').update(b).digest('hex');
function source(path) {
  const b = readFileSync(new URL(path, root)); hashes[path] = hash(b); return b.toString();
}
function build(text, bindings) {
  const js = ts.transpileModule(text, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None } }).outputText;
  return new Function(...Object.keys(bindings), js)(...Object.values(bindings));
}
const roofSource = source('src/roofSurface.ts');
const roofLookup = build(roofSource.replace(/^import .*$/mg, '').replace(/\bexport /g, '') + '\nreturn roofLookup;', { THREE });
const customSource = source('src/customLandmark.ts'), ast = ts.createSourceFile('customLandmark.ts', customSource, ts.ScriptTarget.Latest, true);
const modelDecl = ast.statements.find(n => ts.isVariableStatement(n) && n.declarationList.declarations.some(d => d.name.getText(ast) === 'models'));
const models = build(modelDecl.getText(ast) + ';return models;', {});
const loadDecl = ast.statements.find(n => ts.isFunctionDeclaration(n) && n.name?.text === 'load');
globalThis.ProgressEvent ??= class extends Event { constructor(type, init) { super(type); Object.assign(this, init); } };
// Texture loading is bypassed: it cannot affect selected scene transforms,
// POSITION/index accessors, geometry bounds or the source roofLookup.
const loader = () => new GLTFLoader().register(() => ({ name: 'roof-cpu-textures', loadTexture: () => Promise.resolve(null) }));
async function parse(bytes) { return loader().parseAsync(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength), ''); }
class LocalLoader { async loadAsync(file) { return parse(readFileSync(new URL('public/' + file, root))); } }
const loadCustom = build(loadDecl.getText(ast).replace('import.meta.env.BASE_URL', "''") + ';return load;', { THREE, proj4, GLTFLoader: LocalLoader, cutAway: m => m });
const index = JSON.parse(readFileSync(new URL('public/data/centrum_now/index.json', root))), cases = [];
function record(label, path, bytes, scene, extra = {}) {
  scene.updateMatrixWorld(true);
  const parts = [], all = [];
  scene.traverse(m => {
    if (!m.isMesh) return;
    const query = roofLookup(m), p = m.geometry.attributes.position, n = m.geometry.index?.count ?? p.count;
    const bounds = m.geometry.boundingBox.clone().applyMatrix4(m.matrixWorld);
    parts.push({ bounds: [bounds.min.toArray(), bounds.max.toArray()], vertices: n });
    const vertex = i => new THREE.Vector3().fromBufferAttribute(p, m.geometry.index?.getX(i) ?? i).applyMatrix4(m.matrixWorld);
    // Centroids of every 17th triangle plus exact vertex/near-edge probes.
    for (let i = 0; i < n; i += 51) {
      const a = vertex(i), b = vertex(i + 1), c = vertex(i + 2);
      for (const [u, v] of [[1/3,1/3],[.1,.2],[.499999,.5]]) {
        const x = a.x + u * (b.x-a.x) + v * (c.x-a.x), y = -(a.z + u * (b.z-a.z) + v * (c.z-a.z));
        all.push([x,y]);
      }
    }
    for (const x of [bounds.min.x-1e-8,bounds.min.x,bounds.min.x+1e-8,bounds.max.x-1e-8,bounds.max.x,bounds.max.x+1e-8])
      for (const z of [bounds.min.z,(bounds.min.z+bounds.max.z)/2,bounds.max.z]) all.push([x,-z]);
    m.userData.roofOracle = query;
  });
  const probes = all.map(([x,y]) => { let z = -Infinity; scene.traverse(m => { if (m.isMesh) z = Math.max(z,m.userData.roofOracle(x,y)); }); return [x,y,z]; });
  cases.push({ label, path, asset_sha256: hash(bytes), asset_bytes: bytes.length, scene: scene.matrix.toArray(), parts, probes, ...extra });
}
for (const entry of JSON.parse(readFileSync(new URL('public/data/centrum_now/landmarks.json', root)))) {
  const path = 'data/centrum_now/' + entry.file, bytes = readFileSync(new URL('public/' + path, root)), { scene } = await parse(bytes);
  // Source landmarkModel performs no geometric placement on the survey scene.
  record(entry.name, path, bytes, scene);
}
for (const [name, model] of models) {
  const bytes = readFileSync(new URL('public/' + model.file, root)), scene = await loadCustom(model, index);
  record('custom:' + name, model.file, bytes, scene, { custom: name });
}
// Synthetic source inputs isolate interleaving, independent primitive bounds,
// negative scale, parent TRS and SNORM -32768's distinct bound/vertex behavior.
function glb(json, bin) {
  let j = Buffer.from(JSON.stringify(json)); j = Buffer.concat([j, Buffer.alloc((4-j.length%4)%4,32)]);
  bin = Buffer.concat([bin,Buffer.alloc((4-bin.length%4)%4)]);
  const b = Buffer.alloc(28+j.length+bin.length); b.writeUInt32LE(0x46546c67,0); b.writeUInt32LE(2,4); b.writeUInt32LE(b.length,8);
  b.writeUInt32LE(j.length,12); b.writeUInt32LE(0x4e4f534a,16); j.copy(b,20);
  b.writeUInt32LE(bin.length,20+j.length); b.writeUInt32LE(0x004e4942,24+j.length); bin.copy(b,28+j.length); return b;
}
for (const quantized of [false,true]) for (const reflected of [false,true]) {
  const stride = quantized ? 8 : 16, bin = Buffer.alloc(stride*6+12);
  const coords = quantized ? [[-32768,4096,-32768],[32767,4096,-32768],[-32768,16384,32767],[-32768,8192,-32768],[32767,8192,-32768],[-32768,24576,32767]] : [[-1,1,-1],[1,1,-1],[-1,2,1],[-1,3,-1],[1,3,-1],[-1,4,1]];
  coords.forEach((p,i) => p.forEach((v,a) => quantized ? bin.writeInt16LE(v,i*stride+a*2) : bin.writeFloatLE(v,i*stride+a*4)));
  for(let i=0;i<6;i++) bin.writeUInt16LE([0,2,1][i%3],stride*6+i*2);
  const json = {asset:{version:'2.0'}, ...(quantized ? {extensionsRequired:['KHR_mesh_quantization'],extensionsUsed:['KHR_mesh_quantization']} : {}),scene:0,scenes:[{nodes:[0]}],nodes:[{translation:[5.31,.2,-7.8],rotation:new THREE.Quaternion().setFromEuler(new THREE.Euler(.08,.37,-.1)).toArray(),children:[1]},{mesh:0,scale:[reflected?-1.2:1.2,.7,.9]}],meshes:[{primitives:[0,1].map(i=>({attributes:{POSITION:i},indices:i+2,mode:4}))}],buffers:[{byteLength:bin.length}],bufferViews:[{buffer:0,byteOffset:0,byteLength:stride*6,byteStride:stride},{buffer:0,byteOffset:stride*6,byteLength:12}],accessors:[0,1].map(i=>({bufferView:0,byteOffset:i*stride*3,componentType:quantized?5122:5126,count:3,type:'VEC3',...(quantized?{normalized:true}:{}),min:coords.slice(i*3,i*3+3).reduce((a,p)=>a.map((v,j)=>Math.min(v,p[j])),[Infinity,Infinity,Infinity]),max:coords.slice(i*3,i*3+3).reduce((a,p)=>a.map((v,j)=>Math.max(v,p[j])),[-Infinity,-Infinity,-Infinity])})).concat([0,1].map(i=>({bufferView:1,byteOffset:i*6,componentType:5123,count:3,type:'SCALAR'})))};
  const bytes = glb(json,bin), {scene} = await parse(bytes);
  record(`synthetic:${quantized}:${reflected}`,null,bytes,scene,{ bytes:Array.from(bytes) });
}
const encode = (_,v) => typeof v === 'number' && !Number.isFinite(v) ? String(v) : v;
hashes['three/GLTFLoader.js'] = hash(readFileSync(new URL('three/examples/jsm/loaders/GLTFLoader.js',new URL('../node_modules/',import.meta.url))));
writeFileSync(new URL('rust/tests/fixtures/landmark-roofs.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,node:process.versions.node,source_hashes:hashes,bbox:index.bbox_wgs84,ipr_ref:index.iprRef??180,cases,qualification:'Actual GLTFLoader geometry and source roofLookup on all 14 centrum survey GLBs, 8 custom overrides with actual customLandmark.load placement and 4 synthetic interleaved/hierarchy/normalization cases. Images and cutAway material decoration bypassed; no renderer, complete tile roof coverage, gameplay, GPU or performance qualification.'},encode)));
console.log(`Recorded ${cases.length} landmark scenes, ${cases.reduce((n,c)=>n+c.parts.length,0)} meshes and ${cases.reduce((n,c)=>n+c.probes.length,0)} source roof queries`);
