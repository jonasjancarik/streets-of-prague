// Actual source Map/turn/simplification algorithm. CPU only.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/terrain-cut.ts',root),'utf8');
const ast=ts.createSourceFile('terrain-cut.ts',source,ts.ScriptTarget.Latest,true);
function statement(name){const n=ast.statements.find(n=>ts.isFunctionDeclaration(n)?n.name?.text===name:ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)===name));if(!n)throw Error(name);return n.getText(ast);}
const js=ts.transpileModule(['EPS','simplify','outline'].map(statement).join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const outline=new Function(js+';return outline;')();
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const encode=v=>({p:[scalar(v.x),scalar(v.y)],alpha:scalar(v.alpha),original:v.original??null});
const shapes=[],square=(x,y)=>[[x,y],[x+1,y],[x+1,y+1],[x,y+1]];
shapes.push(['none',[]],['square',[square(0,0)]],['touch',[square(0,0),square(1,1)]],['shared',[square(0,0),square(1,0)]],['duplicate',[square(0,0),square(0,0)]],['erase-reinsert',[square(0,0),square(0,0).reverse(),square(0,0)]],['rounded',[[[-.00000005,0],[.00000004999999999999999,0],[1,1],[0,1]]]]);
shapes.push(['open-directed',[[[0,0],[1,0],[0,1]],[[0,0],[1,0],[1,-1]]]]);
for(const size of [2,3,5])for(const hole of [false,true]){
 const cells=[];for(let x=0;x<size;x++)for(let y=0;y<size;y++)if(!hole || x!==Math.floor(size/2)||y!==Math.floor(size/2))cells.push(square(x,y));
 shapes.push([`grid:${size}:${hole}`,cells]);
}
const cases=[];
for(const [name,raw]of shapes)for(const shift of [-34,0,100000])for(const reverse of [false,true])for(const nonfinite of [false,true]){
 const parts=raw.map((p,pi)=>p.map(([x,y],i)=>({x:x+shift,y:y+shift,alpha:nonfinite?[NaN,Infinity,-Infinity,-0][i%4]:i===0?-0:(pi+i)/10,original:pi*10+i})));
 if(reverse)for(const p of parts)p.reverse();const sign=reverse?-1:1;let rings,error=false;
 try{rings=outline(parts,sign);}catch(e){if(e.message!=='Open terrain step outline')throw e;error=true;}
 cases.push({name:`${name}:${shift}:${reverse}:${nonfinite}`,parts:parts.map(p=>p.map(encode)),sign,error,rings:rings?.map(p=>p.map(encode))??null});
}
const bytes=Buffer.from(JSON.stringify({source:'Original terrain-cut.ts outline and simplify; actual Map insertion/deletion/turn order',source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>4*1024*1024)throw Error('outline reference cap');
const dest=new URL('rust/tests/fixtures/ground-outline.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(dest))))throw Error('ground outline source changed');}else writeFileSync(dest,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,rings:cases.reduce((n,c)=>n+(c.rings?.length??0),0),vertices:cases.reduce((n,c)=>n+(c.rings?.reduce((m,r)=>m+r.length,0)??0),0),errors:cases.filter(c=>c.error).length,decoded_bytes:bytes.length}));
