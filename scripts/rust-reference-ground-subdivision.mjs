import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/ground.ts',root),'utf8');
const ast=ts.createSourceFile('ground.ts',source,ts.ScriptTarget.Latest,true);
const fn=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name.text==='subdivide').getText(ast);
const js=ts.transpileModule(fn,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const subdivide=new Function(js+';return subdivide;')();
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const cases=[];
function add(name,pos,idx,extra,max,rule){
 const input={pos:pos.map(p=>p.map(scalar)),idx:[...idx],extra:extra?.map(scalar)??null,max,rule};
 const xyz=pos.flat(),alpha=extra?[...extra]:null,calls=[];
 const also=rule===0?null:(i,j,d2)=>{calls.push([i,j,d2]);return rule===1?((i+j)%3===0&&d2>.49):rule===2?(d2>4&&Math.min(xyz[i*3],xyz[j*3])<=2&&Math.max(xyz[i*3],xyz[j*3])>=-1):false;};
 const out=subdivide(xyz,[...idx],alpha,max,also);
 cases.push({name,input,pos:Array.from({length:xyz.length/3},(_,i)=>xyz.slice(i*3,i*3+3).map(scalar)),idx:out,extra:alpha?.map(scalar)??null,calls});
}
for(let mask=0;mask<8;mask++){
 const p=[[0,5,-0],[3,8,0],[1,2,2]];
 // An exact per-edge first-pass split mask, then the source's later passes.
 // Rule 3 logs but never refines, leaving length to exercise all branch shapes.
 add(`shape:${mask}`,p.map(([x,y,z],i)=>[x*(mask+1)/3,y,z*(i===2?mask+1:1)/3]),[0,1,2],[-0,.5,1],1,3);
}
add('empty',[],[],[],8,1);
add('shared-reversed',[[0,2,-0],[10,3,0],[10,4,-10],[0,5,-10]],[0,1,2,2,3,0,2,1,0],null,2,0);
add('signed-zero-extra',[[0,-0,-0],[-0,1,0],[4,2,-0]],[0,1,2],[0,-0,NaN],.5,1);
add('nonfinite-extra',[[0,0,0],[4,0,0],[0,0,4]],[0,1,2],[Infinity,-Infinity,NaN],1,0);
add('twelve-pass-source-return',[[0,4,0],[1,3,0]],[0,1,0],null,1e-12,0);
let seed=0x13fcad;
const random=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;};
for(let n=0;n<100;n++){
 const p=Array.from({length:4},()=>[(random()-.5)*12,random()*3,(random()-.5)*12]);
 add(`seeded:${n}`,p,[0,1,2,2,3,0],n%2?[0,.2,.8,1]:null,[1,2,4,8][n%4],n%4);
}
const bytes=Buffer.from(JSON.stringify({source:'Actual ground.ts subdivide; no rewritten algorithm',sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('subdivision fixture cap');
const destination=new URL('rust/tests/fixtures/ground-subdivision.json.gz',root);
if(process.argv.includes('--check')) {
 if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source subdivision fixture changed; review before regeneration');
} else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.pos.length,0),indices:cases.reduce((n,c)=>n+c.idx.length,0),calls:cases.reduce((n,c)=>n+c.calls.length,0),decoded_bytes:bytes.length}));
