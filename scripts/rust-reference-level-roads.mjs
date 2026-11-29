import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {byLevel} from '../src/roadLevels.ts';
import {clipLine} from '../src/map/geo.ts';
registerHooks({load(url,context,next){
 if(!url.endsWith('/src/ground.ts?rust-reference-level-roads'))return next(url,context);
 let source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');
 const begin=source.indexOf('  const indexOf = new Map(levels.map'),end=source.indexOf('  const trams =',begin),onDeck=source.match(/const onDeck = .*;/)?.[0];
 if(begin<0||end<begin||!onDeck)throw Error('source paintOn block moved');
 source+=`\nexport function rustLevelRoads(tile,masks,edges){const levels=tile.structures;const on=(k,x,y)=>onMask(masks[k],x,y);${onDeck}\n${source.slice(begin,end)}\nreturn [...paintOn].flatMap(([level,edges])=>edges.map(e=>({source:e.source,level,pts:e.pts})));}`;
 return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {rustLevelRoads}=await import('../src/ground.ts?rust-reference-level-roads'),root=new URL('../',import.meta.url),cases=[];
const recorded=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/levels.json.gz',root))));
function add(name,tile,cells){
 const masks=cells.map(cells=>({cells,box:tile.box,w:Math.ceil((tile.box[2]-tile.box[0])*2),h:Math.ceil((tile.box[3]-tile.box[1])*2)}));
 const edges=tile.drive.flatMap((e,source)=>byLevel(e).flatMap(span=>clipLine(span.pts,tile.box).map(pts=>({...e,level:span.level,pts,source}))));
 cases.push({name,tile,cells,expected:rustLevelRoads(tile,masks,edges)});
}
for(const c of recorded.cases.filter(c=>c.name.startsWith('ujezd-'))){
 const key=c.name.slice('ujezd-'.length),tile=JSON.parse(readFileSync(new URL(`public/data/ujezd_now/tiles/${key}.json`,root)));add(c.name,tile,c.masks);
}
const c=recorded.cases[0],tile={i:0,j:0,box:c.box,structures:c.structures,drive:[
 {pts:[[-8,0],[8,0]],bridge:true},
 {pts:[[-8,1],[8,1]],tunnel:true},
 {pts:[[-8,2],[8,2]],bridge:true,level:99},
 {pts:[[-8,3],[8,3]],bridge:true,levels:[[0,0],[5,1],[11,0]]},
 {pts:[[-8,-2],[8,-2]],bridge:true,level:-1},
]};add('named-fallback-clipped-and-multilevel',tile,c.masks);
const hash=createHash('sha256').update(readFileSync(new URL('src/ground.ts',root))).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/level-roads.json.gz',root),gzipSync(JSON.stringify({source:'actual ground.ts paintOn block/mostlyOn; byLevel and clipLine; recorded Chrome masks',hash,cases})));
console.log(`Exported ${cases.length} level-road selections and ${cases.reduce((n,c)=>n+c.expected.length,0)} spans`);
