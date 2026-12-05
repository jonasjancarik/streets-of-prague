// Bounded scalar check over the existing authenticated 13+negative outputs.
// This executes Source Footfall; it does not generate another reference corpus.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import vm from 'node:vm';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2),opt=(k,d)=>args.find(a=>a.startsWith(k+'='))?.slice(k.length+1)??d;
const cache=resolve(opt('--cache',join(root,'.codex-attachments/cache/countryside'))),sha=b=>createHash('sha256').update(b).digest('hex');
const manifestRaw=readFileSync(join(cache,'manifest.json')),manifest=JSON.parse(manifestRaw),indexRaw=readFileSync(resolve(opt('--data',join(root,'public/data/ujezd_now')),'index.json')),index=JSON.parse(indexRaw);
assert.equal(sha(indexRaw),manifest.base.index_sha256);
const source=readFileSync(join(root,'src/tiles.ts'),'utf8').replaceAll('\r\n','\n');assert.equal(sha(source),manifest.sources['src/tiles.ts']);
assert(source.includes('b.own ? ring(b.rings[0]) : 0')||source.includes('b.own?ring(b.rings[0]):0'));
const ring=r=>Math.abs(r.reduce((sum,p,n)=>sum+p[0]*r[(n+1)%r.length][1]-r[(n+1)%r.length][0]*p[1],0))/2;
const records=manifest.records.filter(r=>r.tile[0]>=0||(r.tile[0]===-1&&r.tile[1]===2));assert.equal(records.length,14);
const rows=records.map(record=>{const bytes=readFileSync(join(cache,record.json.path));assert(bytes.length<=512*1024);assert.equal(bytes.length,record.json.bytes);assert.equal(sha(bytes),record.json.sha256);const tile=JSON.parse(bytes);assert.deepEqual([tile.i,tile.j],record.tile);const fraction=tile.buildings.reduce((sum,b)=>sum+(b.own?ring(b.rings[0]):0),0)/(index.tile*index.tile);assert(Number.isFinite(fraction)&&fraction>=0);return {tile:record.tile,owned:tile.buildings.filter(b=>b.own).length,fraction,beyond:fraction*.01};});
const require=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json')),ts=require('typescript'),exports={};
const footfall=readFileSync(join(root,'src/footfall.ts'),'utf8');vm.runInNewContext(ts.transpileModule(footfall,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,{exports,require:name=>{assert.equal(name,'./data.ts');return {};}});
const f=new exports.Footfall(new Float32Array([0,1,1,0]),2,2,[0,0,2,2],1);let calls=0;f.beyond=()=>{calls++;return .02;};assert.equal(f.at(2,0),0);assert.equal(calls,0);assert.equal(f.at(2.001,0),.02);assert.equal(calls,1);
const quiet=new exports.Footfall(null);quiet.beyond=()=>{throw Error('Source null must not sample beyond');};assert.equal(quiet.at(-100,100),.036);
const sample=rows.find(r=>r.tile[0]===-1&&r.tile[1]===2);f.beyond=()=>sample.beyond;assert.equal(f.at(3,3),sample.beyond);const edge={path:{length:10,at:()=>({x:3,y:3})}};assert.equal(f.pull(edge),(.02+sample.beyond)**1.5);
console.log(JSON.stringify({profile:'actual_source_country_owned_area',manifest_sha256:sha(manifestRaw),tiles_source_sha256:sha(source),footfall_source_sha256:sha(footfall.replaceAll('\r\n','\n')),rows,source_border_and_null:true,source_pull:true},null,2));
