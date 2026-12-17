// Production preparation of the actual Source memorialLawn polygon result.
// Original map files remain untouched. No renderer, game, or alternate clipper.
import {readFileSync,writeFileSync,readdirSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const args=process.argv.slice(2),option=(key,fallback)=>args.find(s=>s.startsWith(key+'='))?.slice(key.length+1)??fallback;
const require=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json'));
const ts=require('typescript'),{difference}=require('polyclip-ts');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const sources={};
function declaration(path,name){
  const text=readFileSync(resolve(root,path),'utf8').replaceAll('\r\n','\n');
  const ast=ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);
  const found=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text===name);
  if(!found)throw Error('Actual Source declaration moved: '+name);
  const code=found.getText(ast);sources[path+'#'+name]=sha(code);return code;
}
const code=[declaration('src/map/geo.ts','centroid'),declaration('src/parking.ts','inRing'),declaration('src/tiles.ts','memorialLawn')].join('\n');
const js=ts.transpileModule(code.replace(/^export\s+/gm,''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText.replace(/^export\s+/gm,'');
const memorial=new Function('difference',js+'\nreturn memorialLawn;')(difference);
const data=resolve(option('--data-root',resolve(root,'public/data'))),records=[];
for(const name of readdirSync(data).filter(n=>n.endsWith('_now')).sort()){
  const map=resolve(data,name);let bytes;
  try{bytes=readFileSync(resolve(map,'landmarks.json'));}catch(e){if(e.code==='ENOENT')continue;throw e;}
  const marks=JSON.parse(bytes),index=JSON.parse(readFileSync(resolve(map,'index.json'))),seen=new Set();
  for(const hus of marks.filter(m=>m.name==='hus'))for(const tile of hus.tiles){
    if(seen.has(tile))throw Error('Ambiguous Source Hus selection '+name+'/'+tile);seen.add(tile);
    if(!/^\d+_\d+$/.test(tile))throw Error('Noncanonical actual tile');
    const raw=readFileSync(resolve(map,'tiles',tile+'.json')),original=JSON.parse(raw),effective=memorial(original,hus);
    if(effective===original)continue;
    // Store only Source-modified groups, preserving absent optional groups.
    const areas=Object.fromEntries(['park','no_trees','ipr_lawn','ipr_bed'].filter(k=>effective.areas[k]!==undefined).map(k=>[k,effective.areas[k]]));
    const roads=Object.fromEntries(['pavement'].filter(k=>effective.roads[k]!==undefined).map(k=>[k,effective.roads[k]]));
    records.push({map:name,index:{area:index.area,built:index.built,size:index.size,origin:index.origin,tile:index.tile,cols:index.cols,rows:index.rows},tile,raw_sha256:sha(raw),landmarks_sha256:sha(bytes),box:original.box,areas,roads});
  }
}
const unique=[];
for(const record of records){
  const prior=unique.find(r=>r.tile===record.tile&&r.raw_sha256===record.raw_sha256&&r.landmarks_sha256===record.landmarks_sha256&&JSON.stringify(r.index)===JSON.stringify(record.index));
  if(prior){
    if(JSON.stringify(prior.areas)!==JSON.stringify(record.areas)||JSON.stringify(prior.roads)!==JSON.stringify(record.roads))throw Error('Equivalent authenticated Source inputs disagree');
    prior.map+='|'+record.map;
  }else unique.push(record);
}
const output=Buffer.from(JSON.stringify({version:1,sources,records:unique})+'\n');
const staged=option('--staged');
if(staged){
  assert(args.includes('--check'),'use --staged only with --check');
  const map=resolve(staged),key='56_64';
  const pins=readFileSync(resolve(root,'rust/crates/sop-world/src/tile_sources/memorial.rs'),'utf8');
  const raw=readFileSync(resolve(map,'tiles',key+'.json'));
  assert(pins.includes('const PRAHA_STAGED: &str = "'+sha(raw)+'";'));
  const r=unique.find(r=>r.map.split('|').includes('praha_now')&&r.tile===key);
  assert(pins.includes('const PRAHA_ORIGINAL: &str = "'+r.raw_sha256+'";'));
  const marks=readFileSync(resolve(map,'landmarks.json'));
  assert.equal(sha(marks),r.landmarks_sha256);
  const index=JSON.parse(readFileSync(resolve(map,'index.json')));
  for(const [k,v] of Object.entries(r.index))assert.deepEqual(index[k],v);
  const tile=JSON.parse(raw);
  assert(tile.utility.length>0);
  assert.deepEqual(tile.box,r.box);
  const hus=JSON.parse(marks).filter(m=>m.name==='hus'&&m.tiles.includes(key));
  assert.equal(hus.length,1);
  const actual=memorial(tile,hus[0]);
  assert.notEqual(actual,tile);
  for(const [group,keys] of [['areas',['park','no_trees','ipr_lawn','ipr_bed']],['roads',['pavement']]]){
    for(const k of keys)assert.deepEqual(actual[group][k],r[group][k]);
  }
}
const survey=option('--survey');
if(survey){
  assert(args.includes('--check'),'use --survey only with --check');
  const map=resolve(survey),base=resolve(data,'praha_now'),tile='tiles/56_64.json';
  const pins=readFileSync(resolve(root,'rust/crates/sop-world/src/tile_sources/memorial.rs'),'utf8');
  for(const name of ['index.json','landmarks.json']){
    assert(readFileSync(resolve(map,name)).equals(readFileSync(resolve(base,name))),name);
  }
  const before=readFileSync(resolve(base,tile)),after=readFileSync(resolve(map,tile));
  assert(pins.includes('const PRAHA_ORIGINAL: &str = "'+sha(before)+'";'));
  assert(pins.includes('const PRAHA_SURVEY: &str = "'+sha(after)+'";'));
  const original=JSON.parse(before),current=JSON.parse(after);
  assert(current.utility.length>0 && !Object.hasOwn(original,'utility'));
  assert.deepEqual(current,{...original,utility:current.utility});
  const hus=JSON.parse(readFileSync(resolve(map,'landmarks.json'))).filter(m=>m.name==='hus'&&m.tiles.includes('56_64'));
  assert.equal(hus.length,1);
  const effective=memorial(current,hus[0]);
  assert.notEqual(effective,current);
  assert.deepEqual(effective,{...memorial(original,hus[0]),utility:current.utility});
}
if(output.length>2*1024*1024)throw Error('Memorial production bank exceeds bounded input');
const target=resolve(option('--out',resolve(root,'rust/assets/memorial-lawn-v1.json')));
if(args.includes('--check')){if(!readFileSync(target).equals(output))throw Error('Source/input memorial bank is stale');}
else writeFileSync(target,output);
console.log(JSON.stringify({bytes:output.length,sha256:sha(output),records:unique.map(r=>({map:r.map,tile:r.tile,areas:Object.fromEntries(Object.entries(r.areas).map(([k,p])=>[k,p.length])),pavement:r.roads.pavement?.length??null}))}));
