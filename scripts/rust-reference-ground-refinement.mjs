import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url);
const extract=(file,names)=>{const source=readFileSync(new URL(file,root),'utf8'),ast=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true);return {source,code:names.map(name=>{const n=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name.text===name);if(!n)throw Error(name);return n.getText(ast).replace(/^export /,'');}).join('\n')};};
const ground=extract('src/ground.ts',['subdivide','bender','refineRoad','cutAtSteps']),rasterSource=extract('src/roadRaster.ts',['coverageBounds','refineRasterRoad']);
const js=ts.transpileModule(ground.code+'\n'+rasterSource.code,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const factory=new Function('groundHeight','sideOf','kerbDepth','roadBoxes','groundMax','flatMax','STREET','ON_STREET','FLAT_TOLERANCE','ROAD_FINE','STEP_FINE','RES','stepIndex','cutTerrainSteps',js+';return {subdivide,bender,refineRoad,cutAtSteps,refineRasterRoad};');
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const side=v=>v===undefined?null:v===false?{kind:'false'}:{kind:'label',value:v};
const cases=[];
for(const field of ['plane','wave','quarter','street','onstreet','threshold','below','above','nan','infinity'])for(const mode of ['absent','empty','covered','sparse','outside','boxed'])for(const [fine,flat,sides,afloat] of [[2,0,false,false],[4,0,true,false],[2,8,true,false],[4,8,true,false],[2,8,true,true],[2,0,true,true]]){
 const steps=sides&&!afloat;
 const pos=[[-4,3,4],[4,4,4],[4,5,-4],[-4,6,-4]],idx=[0,1,2,2,3,0,2,1,0],extra=mode==='empty'?null:[0,.2,.8,1];
 const calls=[];let pending;
 const label=(x,y)=>x<-.4?0:x<.4&&Math.abs(y)<3?255:2;
 const at=sides?(x,y)=>{const value=label(x,y);calls.push({kind:'side',x:scalar(x),y:scalar(y),value});return value;}:null;
 const H=(x,y,s)=>{
  const bump=field==='threshold'?.08:field==='below'?.07999999999999999:field==='above'?.08000000000000002:0;
  const value=field==='nan'?NaN:field==='infinity'?Infinity:x*.1+y*.02+(s===255?.5:0)+(field==='wave'?.2*Math.sin(x)*Math.cos(y):0)+(field==='quarter'&&x===2&&y===2?.2:0)+(bump&&x===0&&y===0?bump:0);
  pending={kind:'height',x:scalar(x),y:scalar(y),side:side(s),value:scalar(value)};calls.push(pending);return value;
 };
 const depth=(x,y,how)=>{const value=(field==='street'&&how===1||field==='onstreet'&&how===2)&&Math.abs(y)<1?.12:0;if(pending.kind==='height'){pending.kind='triplet';pending.values=[pending.value];delete pending.value;}pending.values.push(scalar(value));return value;};
 const boxes=mode==='boxed'?[[-.2,-4,.2,4]]:null;
 const raster=mode==='absent'?null:{box:mode==='outside'?[100,104,104,100]:[-4,4,4,-4],w:16,h:16,cells:Uint8Array.from({length:256},(_,i)=>mode==='empty'?0:mode==='sparse'?(i===136?1:0):255)};
 const f=factory(H,at,depth,boxes,fine,flat,1,2,.03,2,2,2,null,(p,i,e)=>({pos:p,idx:i,extra:e}));
 const p=pos.flat(),e=extra?.slice()??null,rr=raster?f.refineRasterRoad(p,raster,H,at):null;
 const road=!afloat&&(boxes||rr)?(a,b,d2)=>f.refineRoad(p,a,b,d2)||!!rr?.(a,b,d2):null;
 let refine=road,max=fine;
 if(flat>fine){const bends=f.bender(p);refine=(a,b,d2)=>(d2>fine*fine||!!road&&road(a,b,d2))&&bends(a,b);max=flat;}
 const out=steps&&!afloat?f.cutAtSteps(p,idx.slice(),e,at,refine,max).idx:f.subdivide(p,idx.slice(),e,max,refine);
 cases.push({name:`${field}:${mode}:${fine}:${flat}:${sides}:${steps}:${afloat}`,input:{pos,idx,extra,fine,flat,boxes,sides,steps,afloat,raster:raster?{box:raster.box,width:16,height:16,cells:[...raster.cells]}:null},pos:Array.from({length:p.length/3},(_,i)=>p.slice(i*3,i*3+3).map(scalar)),idx:out,extra:e?.map(scalar)??null,calls});
}
const bytes=Buffer.from(JSON.stringify({source:'Actual finish predicates, cutAtSteps subdivision (arrangement cut is observation boundary), bender/refineRoad/subdivide and refineRasterRoad/coverageBounds',sha256:[ground,rasterSource].map(s=>createHash('sha256').update(s.source).digest('hex')),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('refinement fixture cap');
const destination=new URL('rust/tests/fixtures/ground-refinement.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source refinement fixture changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.pos.length,0),indices:cases.reduce((n,c)=>n+c.idx.length,0),calls:cases.reduce((n,c)=>n+c.calls.length,0),decoded_bytes:bytes.length}));
