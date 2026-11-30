// Execute the actual source wrappers; recorded providers expose call order.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/roadSurfaces.ts',root),'utf8');
const js=ts.transpileModule(source.replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {readRoadSurfaces,withRoadSurfaces}=new Function('exports',js+';return {readRoadSurfaces,withRoadSurfaces};')({});
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}];
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const sideRecord=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
function synthetic(id,{grid=false,lower=false,weight=255,offset=0}={}) {
 const n=5,weights=Array.from({length:n*n},(_,i)=>i<n||i>=n*(n-1)||i%n===0||i%n===n-1?0:weight);
 return {id,box:[0,0,4,4],n:[n,n],weights,...grid?{heights:weights.map((_,i)=>180+offset+(i%n)*.3-Math.floor(i/n)*.2),...lower?{lowerOnly:true}:{}}:{z:[181+offset,.7,-.6,.2,.1,-.3]}};
}
const cases=[];
function add(name,patches) {
 const positions=[];
 for(const p of patches.slice(0,8)) {
  const [x0,y0,x1,y1]=p.box;
  for(const u of [0,1e-12,.3,1,1.5,(x1-x0)/2,x1-x0-1e-12,x1-x0])
   for(const v of [0,.7,1,1.5,(y1-y0)/2,y1-y0])positions.push([x0+u,y0+v]);
 }
 if(!positions.length)positions.push([0,0],[1.5,1.5]);
 const queries=[];
 for(const [x,y] of positions)for(const side of sides)for(const mode of ['finite','missing','nan','inf','negative_inf','negative_zero'])for(const labelMode of ['none','zero','one','nan','missing']) {
  const calls=[];
  const base=(x,y,s)=>{calls.push({kind:'base',x,y,side:sideRecord(s)});if(mode==='missing')throw Error('base');if(mode==='nan')return NaN;if(mode==='inf')return Infinity;if(mode==='negative_inf')return -Infinity;if(mode==='negative_zero')return -0;return 2.5+x*.003-y*.007+(s===undefined?.75:typeof s==='number'?s*.125:s?.5:0);};
  const label=labelMode==='none'?null:(x,y)=>{calls.push({kind:'label',x,y});if(labelMode==='missing')throw Error('label');return labelMode==='one'?1:labelMode==='nan'?NaN:0;};
  let value=null,error=null;try{value=scalar(withRoadSurfaces(base,patches,180,label)(x,y,sideValue(side)));}catch(e){error=e.message;}
  queries.push({x,y,side,mode,labelMode,calls,value,error});
 }
 cases.push({name,patches,queries});
}
add('identity-empty',[]);
add('polynomial',[synthetic('poly')]);
add('polynomial-feather-over-grid',[synthetic('poly',{weight:128}),synthetic('grid',{grid:true})]);
add('grid-full',[synthetic('grid',{grid:true})]);
add('grid-feather-over-grid',[synthetic('top',{grid:true,weight:128}),synthetic('bottom',{grid:true,offset:5})]);
add('lower-full-over-polynomial',[synthetic('lower',{grid:true,lower:true}),synthetic('bottom',{offset:-5})]);
add('lower-feather-recursive',[synthetic('lower',{grid:true,lower:true,weight:192}),synthetic('second',{grid:true,weight:128,offset:-2}),synthetic('third',{offset:5})]);
add('zero-skips-label',[synthetic('zero',{grid:true,weight:0}),synthetic('bottom')]);
const zero=synthetic('zero-lower',{grid:true,lower:true});zero.heights.fill(180);add('lower-negative-zero',[zero]);
for(const area of ['centrum','praha_now']) {
 let bytes;try{bytes=readFileSync(new URL(`public/data/${area}/road-surfaces.json`,root));}catch{continue;}
 const f=JSON.parse(bytes),tiles=readRoadSurfaces(f,f.area,f.built);
 if(!tiles)throw Error('installed matching file rejected');
 for(const [key,patches] of [...tiles].slice(0,3))add(`actual:${area}:${key}`,patches);
}
const bytes=Buffer.from(JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('fixture cap');
writeFileSync(new URL('rust/tests/fixtures/road-surfaces.json.gz',root),gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));
