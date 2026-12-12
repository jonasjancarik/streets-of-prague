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
export function linkedNewStart(argv,index){
 const values=argv.filter(a=>a.startsWith('--new-at='));assert(values.length<=1,'one ordinary new-game link');if(!values.length)return null;
 assert(!argv.some(a=>/^--(?:seed-profile|seed-slot)=/.test(a)||a==='--resume-check'||a==='--product-start-check'),'new-game link cannot also restore/short-check a saved game');
 const raw=values[0].slice('--new-at='.length).split(',');assert(raw.length===2&&raw.every(v=>v.trim().length),'two finite east,north coordinates required');
 const point=raw.map(Number);assert(point.every(Number.isFinite),'two finite east,north coordinates required');
 const tile=point.map((v,k)=>Math.floor((v+index.origin[k])/index.tile));assert(index.tiles.some(t=>t[0]===tile[0]&&t[1]===tile[1]),'new-game link needs indexed Source ground');
 return{point,tile};
}
export function linkedStartArguments(slot,link,base=[]){
 if(slot)return ['--resume',slot];
 if(!link)return [];
 const at='--at='+link.point.join(','),provided=base.filter(a=>a.startsWith('--at='));
 if(!provided.length)return [at];
 assert.deepEqual(provided,[at],'full product coordinates must match the single requested new-game link');
 return [];
}
export function validateNewFoot(s,plan){
 const stock=validateStartupStock(s,plan,{freshFoot:true}),p=s.physics;
 assert(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.blocked&&!s.tile_errors?.length&&s.presentation_error===null,'new-game support/picture not ready');
 assert.equal(stock.context,'fresh_foot');assert(!s.restoring&&!s.game.driving&&!s.game.boarding.play&&s.game.walker.flight===null&&!s.player_vehicle.controlled&&s.player_vehicle.id===null,'ordinary new-game Foot owner required');
 assert(p.requested&&p.compiled&&p.r2_requested&&p.ready&&p.r2_ready&&!p.error&&!p.scene.fault&&p.epoch===s.pause_menu.scene_epoch&&s.streaming.required_missing===0,'new-game Scene/Source publication incomplete');
 assert.equal(p.scene.steps,0,'new-game constructor must precede the first ordinary step');assert.equal(s.game.elapsed,0,'new-game clock must not have advanced');
 assert(stock.foot?.length===2&&stock.foot.every(Number.isFinite)&&Math.hypot(s.game.walker.x-stock.foot[0],s.game.walker.y-stock.foot[1])<.003,'new-game Foot must be the genuine Source standAtStart result');
 assert.equal(s.progress.money,10000);assert.equal(s.progress.health,100);assert.equal(s.progress.ticket,null);assert(Number.isFinite(s.progress.clock)&&s.progress.clock>=0&&s.progress.clock<604800,'actual Prague civil clock required');
 return{link:plan.point,foot:stock.foot,epoch:p.epoch,clock:s.progress.clock,money:s.progress.money,stock_edge:stock.selected.edge};
}
export function validateStartupStock(s,plan,{freshFoot=false}={}){
 const stock=s.startup_stock;assert(stock?.profile==='source_stand_at_start'&&stock.committed&&stock.hold===null,'genuine geographic startup not committed');
 assert.equal(stock.epoch,s.pause_menu.scene_epoch);assert.equal(stock.omitted,null,'Source omitted stock; two-body R2 profile unavailable');
 assert.equal(stock.metadata_tiles,plan.tiles.length);assert.equal(stock.selected.edge,plan.edge);assert.equal(stock.selected.station,plan.station);assert.equal(stock.selected.samples,plan.samples);
 for(let k=0;k<2;k++)assert(Math.abs(stock.target[k]-plan.point[k])<.003,'startup selected another geographic site');
 for(let k=0;k<3;k++)assert(Math.abs(stock.selected.pose[k]-plan.pose[k])<1e-8,'native stock differs from actual Source placement');
 if(!freshFoot)assert(!plan.owned_overlap,'Source resume would remove this stock');
 const original=s.player_vehicle.id?s.player_vehicle.parked?.car:s.game.car;assert.equal(original?.class,'hatch');
 if(s.physics.scene.steps===0){assert(Math.hypot(original.x-plan.pose[0],original.y-plan.pose[1])<1e-8,'cold Original not at genuine Source stock');}
 return stock;
}
export async function selfTest(projectRoot=root){
 const data=join(projectRoot,'public/data/praha_now'),index=JSON.parse(read(join(data,'index.json'),4*1024*1024));
 const plan=await startupStockPlan(data,index,[-4191.7087,2248.0277]);assert.equal(plan.edge,'25674673>25674684>0');assert.equal(plan.station,30);assert.equal(plan.samples,5710);assert(!plan.owned_overlap);assert(plan.tiles.length===16);
 const s={startup_stock:{profile:'source_stand_at_start',committed:true,hold:null,omitted:null,epoch:2,target:plan.point,metadata_tiles:16,selected:{edge:plan.edge,station:30,samples:5710,pose:plan.pose}},pause_menu:{scene_epoch:2},physics:{scene:{steps:0}},player_vehicle:{id:{slot:0,generation:1},parked:{car:{class:'hatch',x:plan.pose[0],y:plan.pose[1]}}}};
 validateStartupStock(s,plan);for(const edit of[s=>s.startup_stock.omitted='source_owned_overlap',s=>s.startup_stock.selected.pose=[1,-179,0],s=>s.startup_stock.epoch++]){const bad=structuredClone(s);edit(bad);assert.throws(()=>validateStartupStock(bad,plan));}
 assert.equal(linkedNewStart([],index),null);
 const link=linkedNewStart(['--new-at='+plan.point.join(',')],index);assert.deepEqual(link.point,plan.point);
 assert.deepEqual(linkedStartArguments(null,link),['--at='+plan.point.join(',')]);assert.deepEqual(linkedStartArguments('hand:1',link),['--resume','hand:1']);assert.deepEqual(linkedStartArguments(null,null),[]);
 const base=['--stream','--at='+plan.point.join(',')];
 assert.deepEqual(linkedStartArguments(null,link,base),[]);
 assert.deepEqual(linkedStartArguments('hand:1',link,base),['--resume','hand:1']);
 assert.throws(()=>linkedStartArguments(null,link,[...base,base[1]]));
 assert.throws(()=>linkedStartArguments(null,link,['--at=1,2']));
 for(const argv of [['--new-at=NaN,2'],['--new-at=1,'],['--new-at=1,2,3'],['--new-at=1,2','--new-at=1,2'],['--new-at=1,2','--seed-slot=auto'],['--new-at=1,2','--seed-profile=somewhere'],['--new-at=1,2','--resume-check'],['--new-at=1,2','--product-start-check'],['--new-at=1000000000,1000000000']])assert.throws(()=>linkedNewStart(argv,index));
 const fresh=structuredClone(s);Object.assign(fresh,{ready:true,graphics:{ready:true,initializing:false},restoring:false,ground_ready:true,blocked:false,tile_errors:[],presentation_error:null,game:{elapsed:0,driving:false,boarding:{play:null},walker:{x:1,y:2,flight:null},car:fresh.player_vehicle.parked.car},progress:{money:10000,health:100,ticket:null,clock:43200},streaming:{required_missing:0}});
 Object.assign(fresh.startup_stock,{context:'fresh_foot',foot:[1,2]});fresh.player_vehicle={id:null,controlled:false};Object.assign(fresh.physics,{requested:true,compiled:true,r2_requested:true,ready:true,r2_ready:true,error:null,epoch:2});fresh.physics.scene.fault=null;
 validateNewFoot(fresh,plan);
 for(const edit of [s=>s.startup_stock.context='saved_foot',s=>s.game.walker.x++,s=>s.physics.scene.steps++,s=>s.game.elapsed++,s=>s.physics.scene.fault='fault',s=>s.physics.r2_ready=false,s=>s.streaming.required_missing++,s=>s.progress.money++,s=>s.progress.clock=NaN,s=>s.progress.ticket={},s=>s.player_vehicle.controlled=true,s=>s.ground_ready=false,s=>s.startup_stock.omitted='source_blocked']){const bad=structuredClone(fresh);edit(bad);assert.throws(()=>validateNewFoot(bad,plan));}
}
