// Execute actual source table declarations; no browser/GPU or asset mutation.
import {readFileSync,writeFileSync} from 'node:fs';
import ts from 'typescript';
const root=new URL('../',import.meta.url),text=readFileSync(new URL('src/facades.ts',root),'utf8');
const ast=ts.createSourceFile('facades.ts',text,ts.ScriptTarget.Latest,true);
const names=['SHEETS','INTERWAR_BAY','F_UP','F_DOOR','F_WALL','F_MOD','F_PANEL','F_ELEVATION','SHOPFRONTS','GATES','F_STREET_WIDTH','F_BAY','F_GROUND','F_STOREY'];
const code=[];for(const s of ast.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(names.includes(d.name.getText(ast)))code.push('const '+d.getText(ast)+';');
if(code.length!==names.length)throw Error('source table declarations moved');
const order=names.filter(n=>n.startsWith('F_'));
const values=new Function(ts.transpileModule(code.join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText+';return {'+order.join(',')+'};')();
const flat=[],offsets={};for(const name of order){offsets[name]=flat.length;flat.push(...values[name]);}while(flat.length%4)flat.push(0);
const rows=Array.from({length:flat.length/4},(_,i)=>flat.slice(i*4,i*4+4));
const rust='// Generated from actual src/facades.ts by scripts/rust-generate-facade-tables.mjs.\n'+'pub const TABLE_BYTES:u64='+flat.length*4+';\npub const TABLES:[[f32;4];'+rows.length+']=[\n'+rows.map(r=>'['+r.map(x=>Number.isInteger(x)?x+'.':String(x)).join(',')+'],').join('\n')+'\n];\n';
const wgsl='// Same dense source uniform tables; never initialize local arrays per pixel.\nstruct FacadeTables {values:array<vec4<f32>,'+rows.length+'>};\n@group(1) @binding(10) var<uniform> tables:FacadeTables;\nfn table_at(i:u32)->f32{return tables.values[i/4u][i%4u];}\n'+order.map(n=>'fn '+n.toLowerCase()+'(i:u32)->f32{return table_at('+offsets[n]+'u+i);}\n').join('');
for(const [p,s]of [['rust/crates/sop-render/src/facade_tables.rs',rust],['rust/shaders/facade_tables.wgsl',wgsl]]){
 const path=new URL(p,root);if(process.argv.includes('--check')){const actual=readFileSync(path,'utf8');
 if(p.endsWith('.rs')){const values=actual.slice(actual.indexOf('pub const TABLES')).split('=')[1].match(/-?\d+(?:\.\d*)?(?:e[+-]?\d+)?/gi).map(Number);if(JSON.stringify(values.map(Math.fround))!==JSON.stringify(flat.map(Math.fround))||!actual.includes(String(flat.length*4)))throw Error('source Rust tables differ');}
 else if(actual.replaceAll(/\s/g,'')!==s.replaceAll(/\s/g,''))throw Error('generated source table differs:'+p);
 }else writeFileSync(path,s);
}
console.log(JSON.stringify({floats:flat.length,bytes:flat.length*4,offsets}));
