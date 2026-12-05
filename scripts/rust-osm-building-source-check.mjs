// Actual no-IPR Source producer check; no renderer/device, generated snapshot or corpus.
import assert from 'node:assert/strict';
import {gunzipSync} from 'node:zlib';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import vm from 'node:vm';
const root=resolve(import.meta.dirname,'..'),data=resolve(process.argv.find(a=>a.startsWith('--data='))?.slice(7)??join(root,'public/data/ujezd_now'));
const require=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json')),ts=require('typescript'),cache=new Map(),hash=b=>createHash('sha256').update(b).digest('hex');
function load(path){path=resolve(path);if(cache.has(path))return cache.get(path);const exports={};cache.set(path,exports);const raw=readFileSync(path,'utf8');const js=ts.transpileModule(raw,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;vm.runInNewContext(js,{exports,require:n=>n.startsWith('.')?load(resolve(dirname(path),n)):require(n),console,Float32Array,Float64Array,Uint32Array,Uint8Array,performance},{filename:path});return exports;}
const raw=readFileSync(join(data,'tiles/3_0.json'));assert(raw.length<=512*1024);const t=JSON.parse(raw);assert(!t.ipr&&t.buildings.length===3&&t.walk.length===8);
const {buildBuildings}=load(join(root,'src/map/buildings.ts')),{planDetails,partArrays}=load(join(root,'src/map/roofDetails.ts'));
const buildings=t.buildings.filter(b=>b.own),{mesh,stats,sites,flatSurfaces}=buildBuildings({...t,size:[t.box[2]-t.box[0],t.box[3]-t.box[1]],origin:[-t.box[0],-t.box[1]],buildings});
const body=mesh.geometry.getAttribute('position'),normal=mesh.geometry.getAttribute('normal'),details=sites.map(s=>partArrays(planDetails(s),s.z,()=>0)),nDetails=details.reduce((n,a)=>n+a.position.length/9,0);
assert(body.count>0&&normal.count===body.count&&[...body.array].every(Number.isFinite));const box=[Infinity,Infinity,Infinity,-Infinity,-Infinity,-Infinity];for(let i=0;i<body.count;i++)for(let j=0;j<3;j++){const v=body.array[3*i+j];box[j]=Math.min(box[j],v);box[j+3]=Math.max(box[j+3],v);}
assert.equal(stats.failed,0);assert.equal(stats.flat+stats.skeleton+stats.gabled,3);assert(flatSurfaces.length>0&&sites.length>0);
// The actual accepted roof point uses tiles.ts's minimum-footprint ground,
// not local ground + an assumed clearance. No game, renderer or new corpus.
const index=JSON.parse(readFileSync(join(data,'index.json'))),terrain=load(join(root,'src/terrain.ts'));
const h=gunzipSync(readFileSync(join(data,'tiles/3_0.height.bin.gz'))),buffer=h.buffer.slice(h.byteOffset,h.byteOffset+h.byteLength),n=index.terrain.n,ref=index.iprRef;
const sample=terrain.heightSampler(terrain.decodeHeights(buffer,n,ref,index.terrain.unit),t.box,n,index.terrain.step,terrain.pointLabels(buffer,n),terrain.terraceAt(t.terraces),terrain.flatTerraces(t.terraces,ref),terrain.stepLineIndex(t.stepLines,ref,terrain.lineReach(index.terrain.step),index.terrain.unit));
const building=buildings.find(b=>b.id==='way/381228759'),base=Math.min(...building.rings[0].map(p=>sample(...p))),point=[170,-516];
const {roofLookup}=load(join(root,'src/roofSurface.ts'));mesh.updateMatrixWorld(true);
const relative=roofLookup(mesh)(...point),roofRule={point,building:building.id,height:building.h,minimum_footprint_ground:base,local_ground:sample(...point),relative_roof:relative,expected_top:Math.fround(Math.fround(relative)+base)};
assert.equal(relative,Math.fround(building.h));assert(base<sample(...point)-4&&roofRule.expected_top<sample(...point)+8);
const {onPolygons}=load(join(root,'src/map/geo.ts')),onHouse=onPolygons([building.rings]);
const bridge=t.walk.find(e=>e.id==='288418407>12770927529>0'),continuation=t.walk.find(e=>e.id==='288418423>12770927529>0');
assert(bridge?.bridge&&bridge.level===1&&!continuation?.bridge&&!(t.passages?.length));
assert(continuation.pts.every(p=>onHouse(...p)),'the actual graph continuation crosses the Source house footprint');
const levelBytes=gunzipSync(readFileSync(join(data,'tiles/3_0.levels.bin.gz'))),levelBuffer=levelBytes.buffer.slice(levelBytes.byteOffset,levelBytes.byteOffset+levelBytes.byteLength);
const levelSample=terrain.heightSampler(terrain.decodeLevels(levelBuffer,n,t.structures.length,ref)[0],t.box,n,index.terrain.step);
const bridgeJoin={bridge:bridge.id,continuation:continuation.id,building:building.id,passages:t.passages??[],height_sha256:hash(h),levels_sha256:hash(levelBytes),points:[[166.33,-520.3],[166.2148141792226,-519.4570365845929],[169.78,-516.23]].map(p=>({point:p,inside_house:onHouse(...p),terrain:sample(...p),unmasked_deck:levelSample(...p)}))};
const paths=['src/map/buildings.ts','src/map/skeleton.ts','src/map/roofRules.ts','src/map/roofDetails.ts','src/facades.ts','src/map/geo.ts','src/terrain.ts','src/tileWorker.ts','src/tiles.ts'];console.log(JSON.stringify({profile:'actual_ujezd_no_ipr_3_0',tile:[3,0],source_sha256:Object.fromEntries(paths.map(p=>[p,hash(readFileSync(join(root,p),'utf8').replaceAll('\r\n','\n'))])),metadata_sha256:hash(raw),ids:buildings.map(b=>b.id),stats,body_vertices:body.count,body_triangles:body.count/3,roof_detail_triangles:nDetails,flat_surfaces:flatSurfaces,body_bounds_relative_ground:box,walk_edges:t.walk.length,roof_rule:roofRule,bridge_join:bridgeJoin},null,2));
