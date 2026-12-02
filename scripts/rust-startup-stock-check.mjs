// CPU Source execution and read-only startup provenance; no controls or actor writes.
import assert from'node:assert/strict';
import {readFileSync,statSync} from'node:fs';
import {resolve,join} from'node:path';
import {createHash} from'node:crypto';
import ts from'typescript';
const root=resolve(import.meta.dirname,'..');
const hash=b=>createHash('sha256').update(b).digest('hex');
function read(file,max){assert(statSync(file).size<=max,'startup bounded input');return readFileSync(file);}
const transpile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const moduleUrl=s=>'data:text/javascript;base64,'+Buffer.from(s).toString('base64');
let source;
async function actualSource(){
 if(source)return source;
 const files=Object.fromEntries(['src/network.ts','src/roadLevels.ts','src/main.ts','src/tiles.ts'].map(p=>[p,read(join(root,p),1024*1024)]));
 const levels=moduleUrl(transpile(files['src/roadLevels.ts'].toString()));
 const network=transpile(files['src/network.ts'].toString()).replace("'./roadLevels.ts'",JSON.stringify(levels));
 const {DriveGraph}=await import(moduleUrl(network));
 const text=files['src/main.ts'].toString().replace(/\r\n/g,'\n');
 const start=text.indexOf('  const streetNear = (sx: number, sy: number) => {'),end=text.indexOf('\n  };',start)+5;
 assert(start>=0&&end>start,'actual Source streetNear changed');
 const select=Function('drive',transpile(text.slice(start,end))+'\nreturn streetNear;');
 const tiles=files['src/tiles.ts'].toString().replace(/\r\n/g,'\n'),a=tiles.indexOf('  around(x: number, y: number, r: number, sorted = true): string[] {'),b=tiles.indexOf('\n  }',a)+4;
 assert(a>=0&&b>a,'actual Source tile cohort changed');
 const around=Function(transpile(tiles.slice(a,b).replace('  around(','function around('))+'\nreturn around;')();
 source={DriveGraph,select,around,inputs:Object.fromEntries(Object.entries(files).map(([p,b])=>[p,{bytes:b.length,sha256:hash(b)}]))};return source;
}
export async function startupStockPlan(data,index,point){
 assert(point.length===2&&point.every(Number.isFinite));const src=await actualSource();
 const have=new Set(index.tiles.map(t=>t[0]+'_'+t[1]));
 const keys=src.around.call({T:index.tile,ox:index.origin[0],oy:index.origin[1],has:(i,j)=>have.has(i+'_'+j)},...point,380);
 assert(keys.length>0&&keys.length<=128,'actual Source startup cohort bound');
 const indexRaw=read(join(data,'index.json'),4*1024*1024);assert.deepEqual(JSON.parse(indexRaw),index);
 const graph=new src.DriveGraph(),inputs={...src.inputs,'index.json':{bytes:indexRaw.length,sha256:hash(indexRaw)}};let bytes=0;
 for(const key of keys){const raw=read(join(data,'tiles',key+'.json'),512*1024);bytes+=raw.length;assert(bytes<=16*1024*1024);inputs['tiles/'+key+'.json']={bytes:raw.length,sha256:hash(raw)};const t=JSON.parse(raw);graph.add(t.drive);assert(graph.edges.length<=65536);}
 let samples=0;for(const e of graph.edges){samples+=Math.floor(e.path.length/3)+1;assert(samples<=1000000);}
 const {edge,q}=src.select(graph)(...point),side=(edge.kerb?.[0]??edge.width/2)+1.2;
 const pose=[q.x+Math.sin(q.ang)*(side-2.3),q.y-Math.cos(q.ang)*(side-2.3),q.ang];
 let station;for(let d=0;d<=edge.path.length;d+=3){const p=edge.path.at(d);if(p.x===q.x&&p.y===q.y&&p.ang===q.ang){station=d;break;}}
 assert(Number.isFinite(station));
 return{profile:'actual Source streetNear/around',point,pose,edge:edge.id,station,samples,tiles:keys,inputs,owned_overlap:Math.hypot(pose[0]-point[0],pose[1]-point[1])<5};
}
export function checkStartupInputs(plan,data){
 for(const[path,proof]of Object.entries(plan.inputs)){const raw=read(join(path.startsWith('src/')?root:data,path),path==='index.json'?4*1024*1024:1024*1024);assert.equal(raw.length,proof.bytes);assert.equal(hash(raw),proof.sha256,'startup input changed before launch: '+path);}
}
export function validateStartupStock(s,plan){
 const stock=s.startup_stock;assert(stock?.profile==='source_stand_at_start'&&stock.committed&&stock.hold===null,'genuine geographic startup not committed');
 assert.equal(stock.epoch,s.pause_menu.scene_epoch);assert.equal(stock.omitted,null,'Source omitted stock; two-body R2 profile unavailable');
 assert.equal(stock.metadata_tiles,plan.tiles.length);assert.equal(stock.selected.edge,plan.edge);assert.equal(stock.selected.station,plan.station);assert.equal(stock.selected.samples,plan.samples);
 for(let k=0;k<2;k++)assert(Math.abs(stock.target[k]-plan.point[k])<.003,'startup selected another geographic site');
 for(let k=0;k<3;k++)assert(Math.abs(stock.selected.pose[k]-plan.pose[k])<1e-8,'native stock differs from actual Source placement');
 assert(!plan.owned_overlap,'Source resume would remove this stock');
 const original=s.player_vehicle.id?s.player_vehicle.parked?.car:s.game.car;assert.equal(original?.class,'hatch');
 if(s.physics.scene.steps===0){assert(Math.hypot(original.x-plan.pose[0],original.y-plan.pose[1])<1e-8,'cold Original not at genuine Source stock');}
 return stock;
}
export async function selfTest(){
 const data=join(root,'public/data/praha_now'),index=JSON.parse(read(join(data,'index.json'),4*1024*1024));
 const plan=await startupStockPlan(data,index,[-4191.7087,2248.0277]);assert.equal(plan.edge,'25674673>25674684>0');assert.equal(plan.station,30);assert.equal(plan.samples,5710);assert(!plan.owned_overlap);assert(plan.tiles.length===16);
 const s={startup_stock:{profile:'source_stand_at_start',committed:true,hold:null,omitted:null,epoch:2,target:plan.point,metadata_tiles:16,selected:{edge:plan.edge,station:30,samples:5710,pose:plan.pose}},pause_menu:{scene_epoch:2},physics:{scene:{steps:0}},player_vehicle:{id:{slot:0,generation:1},parked:{car:{class:'hatch',x:plan.pose[0],y:plan.pose[1]}}}};
 validateStartupStock(s,plan);for(const edit of[s=>s.startup_stock.omitted='source_owned_overlap',s=>s.startup_stock.selected.pose=[1,-179,0],s=>s.startup_stock.epoch++]){const bad=structuredClone(s);edit(bad);assert.throws(()=>validateStartupStock(bad,plan));}
}
