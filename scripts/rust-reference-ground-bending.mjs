import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/ground.ts',root),'utf8');
const ast=ts.createSourceFile('ground.ts',source,ts.ScriptTarget.Latest,true);
const functions=['subdivide','bender','refineRoad'].map(name=>ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name.text===name).getText(ast)).join('\n');
const js=ts.transpileModule(functions,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const factory=new Function('groundHeight','sideOf','kerbDepth','roadBoxes','STREET','ON_STREET','FLAT_TOLERANCE','ROAD_FINE',js+';return {subdivide,bender,refineRoad};');
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const cases=[];
for(const field of ['plane','terrain','street','onstreet','threshold','below','above','quarter','threequarter','nan','inf'])for(const sideMode of [null,1,2,255])for(const [fine,flat] of [[2,0],[2,4],[2,8],[2,16],[4,8]]){
 const sides=sideMode!==null;
 const pos=[[-8,3,8],[8,4,8],[8,5,-8],[-8,6,-8]],idx=[0,1,2,2,3,0,2,1,0],extra=[0,.2,.8,1];
 const calls=[];let pending=null;
 const at=sides?(x,y)=>{const value=x>=0?sideMode:0;calls.push({kind:'side',x:scalar(x),y:scalar(y),value});return value;}:null;
 const H=(x,y,side)=>{
  const threshold={threshold:.03,below:.029999999999999995,above:.030000000000000006}[field];
  const value=field==='nan'?NaN:field==='inf'?Infinity:threshold!==undefined?(x===0&&y===0?threshold:0):field==='quarter'?(x===4&&y===4?.04:0):field==='threequarter'?(x===-4&&y===-4?.04:0):x*.1+y*.02+(field==='terrain'?(Math.abs(x)<2?.15:0):0)+(side===2?.4:0);
  pending={kind:'heights',x:scalar(x),y:scalar(y),side:side===false?{kind:'false'}:{kind:'label',value:side},values:[scalar(value)]};calls.push(pending);return value;
 };
 const depth=(x,y,how)=>{const value=(field==='street'&&how===1||field==='onstreet'&&how===2)&&Math.abs(y)<2?.12:0;pending.values.push(scalar(value));return value;};
 const boxes=field==='street'||field==='onstreet'?[[-1,-8,1,8]]:null;
 const f=factory(H,at,depth,boxes,1,2,.03,2),p=pos.flat();
 const road=boxes?(i,j,d2)=>f.refineRoad(p,i,j,d2):null;
 let refine=road,max=fine;
 if(flat>fine){const bends=f.bender(p);refine=(i,j,d2)=>(d2>fine*fine||!!road&&road(i,j,d2))&&bends(i,j);max=flat;}
 const out=f.subdivide(p,[...idx],extra,max,refine);
 cases.push({name:`${field}:${sides}:${flat}${sideMode===null||sideMode===2?'':`:label${sideMode}`}${fine===2?'':`:fine${fine}`}`,input:{pos,idx,extra:[0,.2,.8,1],fine,flat,boxes,sides},pos:Array.from({length:p.length/3},(_,i)=>p.slice(i*3,i*3+3).map(scalar)),idx:out,extra:extra.map(scalar),calls});
}
const bytes=Buffer.from(JSON.stringify({source:'Actual ground.ts bender/refineRoad composed with actual subdivide; isolated components before step/conform integration',sha256:createHash('sha256').update(source).digest('hex'),quality_sha256:createHash('sha256').update(readFileSync(new URL('src/streetQuality.ts',root))).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('bend fixture cap');
const destination=new URL('rust/tests/fixtures/ground-bending.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source bend fixture changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.pos.length,0),indices:cases.reduce((n,c)=>n+c.idx.length,0),calls:cases.reduce((n,c)=>n+c.calls.length,0),decoded_bytes:bytes.length}));
