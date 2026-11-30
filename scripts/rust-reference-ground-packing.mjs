import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/ground.ts',root),'utf8'),ast=ts.createSourceFile('ground.ts',source,ts.ScriptTarget.Latest,true);
const body=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name.text==='finish').getText(ast),js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const factory=new Function('groundHeight','sideOf','afloat','kerbDepth','groundBox','roadBoxes','flatMax','groundMax','WATER','STEP_FINE','subdivide','cutAtSteps','conformTerrainEdges',js+';return finish;');
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const vector=p=>p.map(scalar),cases=[];
for(const field of ['plane','fraction','minuszero','nan','inf','minusinf','overflow','cancellation'])for(const labels of [null,[0,1,2,255]])for(const afloat of [false,true])for(const extras of [false,true]){
 const pos=[[-4,3,4],[4.00000023,4,4],[4,5,-4],[-4,6,-4]],idx=[0,1,2,2,3,0,2,1,0],extra=extras?[-0,NaN,Infinity,-Infinity]:null,calls=[];
 let input;
 const H=(x,y,side)=>{const value=field==='minuszero'?-0:field==='nan'?NaN:field==='inf'?Infinity:field==='minusinf'?-Infinity:field==='overflow'?1e50:field==='cancellation'?1e16:x*.1+y*.3+(side===false?0:side*.03)+(field==='fraction'?.00000000001001:0);calls.push({kind:'height',x:scalar(x),y:scalar(y),side:side===false?{kind:'false'}:{kind:'label',value:side},value:scalar(value)});return value;};
 const depth=(x,y)=>{const value=field==='cancellation'?1e16-2:field==='minuszero'?0:field==='nan'?NaN:field==='inf'?Infinity:.12;calls.push({kind:'depth',x:scalar(x),y:scalar(y),value:scalar(value)});return value;};
 const finish=factory(H,labels?()=>0:null,afloat,depth,[0,0,1,1],null,0,8,1,2,(p,i)=>i,(p,i,e)=>({pos:p,idx:i,extra:e,side:labels}),(p,i,e,side)=>{input={pos:Array.from({length:p.length/3},(_,j)=>p.slice(j*3,j*3+3)),idx:[...i],extra:e?.map(scalar)??null,side};return{pos:p,idx:i,extra:e,side};});
 const out=finish(pos.flat(),idx.slice(),extra?.slice()??null);
 cases.push({name:`${field}:${!!labels}:${afloat}:${extras}`,input,afloat,position:[...out.position].map(scalar),normal:[...out.normal].map(scalar),index:[...out.index],alpha:out.alpha?[...out.alpha].map(scalar):null,calls});
}
const bytes=Buffer.from(JSON.stringify({source:'Actual ground.ts::finish; boundary immediately after exact source conformity, preceding refinement/cuts replaced only by explicit observation stubs',sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
const destination=new URL('rust/tests/fixtures/ground-packing.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source packing fixture changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.position.length/3,0),indices:cases.reduce((n,c)=>n+c.index.length,0),calls:cases.reduce((n,c)=>n+c.calls.length,0),decoded_bytes:bytes.length}));
