// Execute the actual Source palettes/tables; no prepared geometry or reference corpus.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import * as THREE from 'three';
import proj4 from 'proj4';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/facades.ts',root),'utf8');
const code=ts.transpileModule(source.replace('const PLASTER =','export const PLASTER =').replace('const F_CORNICE =','export const F_CORNICE ='),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,esModuleInterop:true}}).outputText;
const module={exports:{}};new Function('require','module','exports',code)(p=>{if(p==='three')return THREE;if(p==='proj4')return proj4;throw Error('unexpected Source dependency '+p);},module,module.exports);
const f=module.exports,data={source_sha256:createHash('sha256').update(source).digest('hex'),bay:f.F_BAY,ground:f.F_GROUND,storey:f.F_STOREY,cornice:f.F_CORNICE,codes:f.WALL_CODES,palettes:f.PLASTER.map(row=>row.map(c=>[c.r,c.g,c.b]))};
const path=new URL('rust/assets/building-shell-style-v1.json',root),text=JSON.stringify(data)+'\n';
if(process.argv.includes('--check')){if(JSON.stringify(JSON.parse(readFileSync(path)))!==JSON.stringify(data))throw Error('Source facade styles changed');}else writeFileSync(path,text);
console.log(JSON.stringify({source_sha256:data.source_sha256,styles:data.bay.length,codes:data.codes.length,palette_colours:data.palettes.map(p=>p.length)}));
