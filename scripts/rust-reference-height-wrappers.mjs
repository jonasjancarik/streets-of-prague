import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources=Object.fromEntries(['terrain.ts','magistrala.ts'].map(p=>[p,readFileSync(new URL(`src/${p}`,root),'utf8')]));
const ast=ts.createSourceFile('terrain.ts',sources['terrain.ts'],ts.ScriptTarget.Latest,true);
const ramp=ast.statements.find(n=>n.name?.text==='withRamps').getText(ast).replaceAll('export ','');
const js=ts.transpileModule(ramp+'\n'+sources['magistrala.ts'].replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {withRamps,withMagistrala}=new Function('exports',js+';return {withRamps,withMagistrala};')({});
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sideRecord=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}],cases=[];
function add(name,ramps,parts,level=0,reference=180) {
 const positions=[[0,0],[1.5,1.5],[-1,-1],[24,24]];
 for(const r of ramps.slice(0,4))for(const [x,y] of r.pts.slice(0,4))for(const d of [-r.w/2-.05,-r.w/2,0,r.w/2,r.w/2+.05])positions.push([x+d,y]);
 for(const [,half,ax,ay,, ,bx,by] of parts.slice(0,4)){
  const dx=bx-ax,dy=by-ay,len=Math.hypot(dx,dy)||1;
  for(const u of [-.05,0,.5,1,1.05])for(const d of [0,half,half+1.5,half+3])positions.push([ax+dx*u-d*dy/len,ay+dy*u+d*dx/len]);
 }
 const queries=[];
 for(const [x,y] of positions.filter(p=>p.every(v=>Math.abs(v)<=1e6)).slice(0,96))for(const kind of ['ramp','grade','composed'])for(const side of sides)for(const mode of ['finite','missing','nan','inf','negative_inf','negative_zero']) {
  const calls=[],base=(x,y,s)=>{calls.push({x,y,side:sideRecord(s)});if(mode==='missing')throw Error('base');if(mode==='nan')return NaN;if(mode==='inf')return Infinity;if(mode==='negative_inf')return -Infinity;if(mode==='negative_zero')return -0;return 2.5+x*.003-y*.007+(s===undefined?.75:typeof s==='number'?s*.125:s?.5:0);};
  const sample=kind==='ramp'?withRamps(base,ramps,reference):withMagistrala(kind==='composed'?withRamps(base,ramps,reference):base,parts,level,reference);
  let value=null,error=false;try{value=scalar(sample(x,y,sideValue(side)));}catch{error=true;}
  queries.push({x,y,kind,side,mode,calls,value,error});
 }
 cases.push({name,ramps,parts,level,reference,queries});
}
add('empty',[],[]);
const ramps=[{w:1,pts:[[-3,-3,181],[0,0,184],[3,3,187]]}],parts=[[0,2,-8,0,18400,20,8,0,18800,-10],[0,4,0,-8,19000,0,0,0,19200,0],[1,4,-8,-8,18500,0,8,8,18600,0]];
add('mixed',ramps,parts);add('fallback',[...ramps,{w:1,fallback:true,pts:[[-10,0,183],[10,0,189]]}],parts);
add('empty-ramp-points-and-degenerate-segment',[{w:1,pts:[]},{w:1,pts:[[0,0,180],[0,0,181]]}],[[0,2,0,0,18000,0,0,0,18000,0],...parts]);
add('degenerate-last',ramps,[...parts,[0,2,0,0,18000,0,0,0,18000,0]]);
// Distinct source cells alias under i*65536+j. Both must retain input ordering.
add('numeric-cell-key-alias',[],[[0,2,24,0,18100,0,25,0,18100,0],[0,2,0,1572864,18500,0,0,1572864,18500,0]]);
const old=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/levels.json.gz',root))));
for(const c of old.cases)for(const [i,s] of c.structures.entries())add(`recorded:${c.name}:${i}`,s.ramps??[],c.grades,s.level,c.ref);
const bytes=Buffer.from(JSON.stringify({hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,createHash('sha256').update(s).digest('hex')])),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('height wrappers fixture cap');writeFileSync(new URL('rust/tests/fixtures/height-wrappers.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));
