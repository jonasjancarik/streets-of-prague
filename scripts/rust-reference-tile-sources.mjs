// Actual source landmark selection/memorialLawn identity, CPU-only.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {difference} from 'polyclip-ts';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/tiles.ts',root),'utf8'),geo=readFileSync(new URL('src/map/geo.ts',root),'utf8'),parking=readFileSync(new URL('src/parking.ts',root),'utf8');
function declaration(text,name){const ast=ts.createSourceFile('source.ts',text,ts.ScriptTarget.Latest,true);return ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text===name)?.getText(ast)??(()=>{throw Error('source function moved '+name)})();}
const js=ts.transpileModule(`${declaration(geo,'centroid')}${declaration(parking,'inRing')}${declaration(source,'memorialLawn')}return memorialLawn;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText.replace(/^export\s+/gm,'');
const memorial=new Function('difference',js)(difference),landmarks=JSON.parse(readFileSync(new URL('public/data/centrum_now/landmarks.json',root))),cases=[];
const captures=JSON.parse(readFileSync(new URL('rust/tests/fixtures/sound-surface.json',root))).captures;
for(const capture of captures){const match=/^(centrum|ujezd)_now\/(\d+_\d+)$/.exec(capture.name);if(!match)continue;add(capture.name,match[2],capture.tile,match[1]==='centrum'?landmarks:null);}
for(const hus of landmarks.filter(l=>l.name==='hus'))for(const key of hus.tiles){const tile=JSON.parse(readFileSync(new URL(`public/data/centrum_now/tiles/${key}.json`,root)));add(`actual-hus-${key}`,key,tile,landmarks);}
function add(name,key,tile,marks){const hus=marks?.filter(l=>l.tiles.includes(key)).find(l=>l.name==='hus');const effective=hus?memorial(tile,hus):tile;cases.push({name,key,tile,landmarks:marks,affected:effective!==tile});}
const square=(a,b)=>[[a,a],[b,a],[b,b],[a,b]],hus={name:'hus',tiles:['0_0'],polygons:[[square(-1,1)]]};
for(const hole of [square(-1,1),square(4,6)])add('synthetic-hole-'+hole[0][0],'0_0',{box:[-10,-10,10,10],areas:{park:[[square(-9,9),hole]]},roads:{},buildings:[]},[hus]);
writeFileSync(new URL('rust/tests/fixtures/tile-sources.json',root),JSON.stringify({hashes:{tiles:createHash('sha256').update(source).digest('hex'),geo:createHash('sha256').update(geo).digest('hex'),parking:createHash('sha256').update(parking).digest('hex')},cases})+'\n');
console.log(`Source effective inputs: ${cases.length} cases, ${cases.filter(c=>c.affected).length} affected Hus gates`);
