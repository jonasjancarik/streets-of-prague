// CPU only. Execute the actual source light/ahead methods and real lane geometry.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {registerHooks} from 'node:module';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root));
const hash=b=>createHash('sha256').update(b).digest('hex');
registerHooks({load(url,ctx,next){if(!url.endsWith('.ts'))return next(url,ctx);return{format:'module',shortCircuit:true,source:ts.transpileModule(readFileSync(new URL(url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
const source=read('src/signals.ts').toString(),ast=ts.createSourceFile('signals.ts',source,ts.ScriptTarget.Latest,true);
const cls=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Signals');
const ahead=cls?.members.find(n=>n.name?.getText(ast)==='ahead');
const light=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='light');
const constants=ast.statements.filter(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['GREEN','AMBER_T','LOOK'].includes(d.name.getText(ast))));
assert(ahead&&light&&constants.length===3,'actual source signal declarations moved');
const code=constants.map(n=>n.getText(ast).replace(/^export /,'')).join('\n')+'\n'+light.getText(ast).replace(/^export /,'')+`\nclass Oracle { ${ahead.getText(ast)} }; return {light,Oracle};`;
const reference=new Function(ts.transpileModule(code,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)();
const raw=read('public/data/ujezd_now/signals.json'),data=JSON.parse(raw),indexRaw=read('public/data/ujezd_now/index.json'),index=JSON.parse(indexRaw);
const phases=[];
for(let junction=0;junction<data.junctions.length;junction++)for(const phase of [0,1]){
  const [g0,g1,offset]=data.junctions[junction],cycle=g0+g1+10,start=phase?g0+5:0,green=phase?g1:g0;
  for(const k of [-cycle-.01,0,green-1e-8,green,green+3-1e-8,green+3,cycle-1.5,cycle-1.5+1e-8,cycle,43200+offset-start,604799+offset-start]){
    const time=k-offset+start,sig={j:{g0,g1,offset},phase};phases.push({junction,phase,time,light:reference.light(sig,time)});
  }
}
const byId=new Map(Object.entries(data.edges).map(([id,[stop,j,phase,...xy]])=>[id,{stop,j:{g0:data.junctions[j][0],g1:data.junctions[j][1],offset:data.junctions[j][2]},phase,poles:Array.from({length:xy.length/2},(_,i)=>xy.slice(i*2,i*2+2))}]));
// First real junction only; no manufactured stop lines or toy lane geometry.
const ids=Object.keys(data.edges).filter(id=>data.edges[id][1]===0),roads=[],seen=new Set();
const tileHashes={};
for(const [i,j] of index.tiles){const file=`public/data/ujezd_now/tiles/${i}_${j}.json`,bytes=read(file),tile=JSON.parse(bytes);let used=false;
  for(const edge of tile.drive??[])if(ids.includes(edge.id)&&!seen.has(edge.id)){roads.push(edge);seen.add(edge.id);used=true;}
  if(used)tileHashes[file]=hash(bytes);
}
assert.equal(roads.length,ids.length,'actual first-junction road data missing');
const {DriveGraph,Route}=await import('../src/network.ts'),graph=new DriveGraph();graph.add(roads);
const edge=graph.byId.get(ids[0]);assert(edge);
const at=edge.path.length-data.edges[ids[0]][0],queries=[];
for(const station of [0,Math.max(0,at-17),at-1.95-.49,at+1])for(const speed of [0,5,20])for(const time of [43200,43206,43226,43205])for(const reckless of [false,true]){
  let draws=0;const route=new Route(graph,edge,station,()=>{draws++;return .5;});
  const preparedDraws=draws;
  const o=new reference.Oracle();o.byId=byId;o.time=()=>time;
  const distance=o.ahead(route,1.95,speed,reckless);
  assert.equal(draws,preparedDraws,'a signal query must not consume route RNG');
  queries.push({station,front:1.95,speed,time,reckless,route_draws:preparedDraws,distance:Number.isFinite(distance)?distance:null,held:o.held});
}
const fixture={format:1,source_sha256:hash(read('src/signals.ts')),network_sha256:hash(read('src/network.ts')),extract_sha256:hash(code),generator_sha256:hash(read('scripts/rust-reference-signals.mjs')),node:process.version,typescript:ts.version,
  data_sha256:hash(raw),index_sha256:hash(indexRaw),tile_sha256:tileHashes,raw_json:raw.toString(),index,roads,first_edge:ids[0],phases,queries};
const decoded=Buffer.from(JSON.stringify(fixture));assert(decoded.length<128*1024);
const encoded=gzipSync(decoded,{level:9});writeFileSync(new URL('rust/tests/fixtures/signals.json.gz',root),encoded);
console.log(JSON.stringify({phases:phases.length,queries:queries.length,bytes:decoded.length,gzip_bytes:encoded.length,data_sha256:fixture.data_sha256}));
