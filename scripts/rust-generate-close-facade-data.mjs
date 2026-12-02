// Static authored profiles/tables, not prepared wall geometry or a reference corpus.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,dirname,extname} from 'node:path';
import {createHash} from 'node:crypto';
import * as THREE from 'three';import proj4 from 'proj4';import ts from 'typescript';
const root=resolve(import.meta.dirname,'..'),modules=new Map(),hash=b=>createHash('sha256').update(b).digest('hex'),sources={};
function load(path){path=resolve(root,path);if(modules.has(path))return modules.get(path).exports;const bytes=readFileSync(path);sources[path.slice(root.length+1).replaceAll('\\','/')]=hash(bytes);if(extname(path)==='.json')return JSON.parse(bytes);const module={exports:{}};modules.set(path,module);let s=bytes.toString().replaceAll('import.meta.env.BASE_URL',"''").replace('const GATES =','export const GATES =').replace('const TRADES:','export const TRADES:');const code=ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,esModuleInterop:true}}).outputText;new Function('require','module','exports',code)(p=>p==='three'?THREE:p==='proj4'?proj4:load(resolve(dirname(path),p)),module,module.exports);return module.exports;}
const f=load('src/facades.ts'),words=load('src/facadeFinishes.ts').SIGN_WORDS,trades=load('src/mappedFrontages.ts').TRADES;
const tables={};for(const name of ['F_GROUND','F_STOREY','F_BAY','F_UP','F_DOOR','F_WALL','F_MOD','F_ELEVATION','F_PANEL','F_STREET_WIDTH','DOOR_PLATES','PLAQUE','FLOWERS'])tables[name.toLowerCase()]=f[name];
tables.shopfronts=[...f.SHOPFRONTS];tables.gates=[...f.GATES];tables.openings=load('src/map/facadeOpenings.json');tables.caps=load('src/map/facadeCaps.json');tables.words=words;tables.trades=Object.fromEntries(Object.entries(trades).map(([k,v])=>[k,[v.stock??-1,v.word?words.indexOf(v.word):-1]]));tables.sources=sources;
const path=resolve(root,'rust/assets/close-facade-data-v1.json'),output=JSON.stringify(tables)+'\n';if(process.argv.includes('--check')){if(JSON.stringify(JSON.parse(readFileSync(path)))!==JSON.stringify(tables))throw Error('Source facade profile tables changed');}else writeFileSync(path,output);
console.log(JSON.stringify({bytes:Buffer.byteLength(output),layers:tables.openings.length,trades:Object.keys(tables.trades).length,sources}));
