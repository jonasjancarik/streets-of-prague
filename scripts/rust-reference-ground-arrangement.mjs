// Execute the original private split function, retaining every ordered part.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/terrain-cut.ts',root),'utf8');
const ast=ts.createSourceFile('terrain-cut.ts',source,ts.ScriptTarget.Latest,true);
function statement(name){const n=ast.statements.find(n=>ts.isFunctionDeclaration(n)?n.name?.text===name:ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)===name));if(!n)throw Error(name);return n.getText(ast);}
const js=ts.transpileModule(['EPS','distance','split'].map(statement).join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const split=new Function(js+';return split;')();
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const vertex=v=>({p:[scalar(v.x),scalar(v.y)],alpha:scalar(v.alpha),original:v.original??null});
const cases=[];
const variants=[[],[[0,0,1,0]],[[0,0,0,1]],[[0,0,1,0],[0,0,1,0]],[[0,0,1,0],[0,0,0,1]],[[0,0,1,1],[0,0,-1,1]],[[1e-7,0,1,0],[-1e-7,0,1,0]],Array.from({length:8},(_,i)=>[(i-4)*.7,0,1,0])];
for(const shift of [-34,0,100000])for(const reverse of [false,true])for(const mode of ['finite','nonfinite'])for(let vi=0;vi<variants.length;vi++){
 const tri=[{x:shift-4,y:shift-3,alpha:mode==='finite'?-0:NaN,original:0},{x:shift+4,y:shift-3,alpha:mode==='finite'?.3:Infinity,original:1},{x:shift,y:shift+5,alpha:mode==='finite'?1:-Infinity,original:2}];
 if(reverse)tri.reverse();
 const planes=variants[vi].map(([x,y,nx,ny])=>({a:[x+shift,y+shift],nx,ny}));
 let parts=[tri];const steps=[];
 for(const plane of planes){parts=parts.flatMap(p=>split(p,plane));steps.push(parts.map(p=>p.map(vertex)));}
 cases.push({name:`${shift}:${reverse}:${mode}:${vi}`,triangle:tri.map(vertex),planes,steps,parts:parts.map(p=>p.map(vertex))});
}
const bytes=Buffer.from(JSON.stringify({source:'Original private terrain-cut.ts split and distance via TypeScript AST, no replacement clipper',source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>4*1024*1024)throw Error('arrangement reference cap');
const dest=new URL('rust/tests/fixtures/ground-arrangement.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(dest))))throw Error('ground arrangement source changed');}else writeFileSync(dest,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,parts:cases.reduce((n,c)=>n+c.parts.length,0),vertices:cases.reduce((n,c)=>n+c.parts.reduce((m,p)=>m+p.length,0),0),decoded_bytes:bytes.length}));
