// Focused mapped signal-head scene. Root runs the real child under GameLock.
// CPU --self-test never reads an executable, takes a device lease or spawns.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import ts from 'typescript';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {seedNoonSave,assertNoonResume} from './rust-smoke-noon.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
const root=resolve(import.meta.dirname,'..');
const START=[-185,-45],CAR=[-185.4,-42.2],PED=[-187,-18.5];
const CAR_VIEW=[-185.7,-37.2],PED_VIEW=[-184.4,-18.35];
const CAR_ID='1235949541>2100509959>0',PED_ID='2100509959>1235949541>0';
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex');
const wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
const file=(dir,slot)=>join(dir,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
export function launchArguments({resume=false,profile,port,facade=null}){
  return ['--stream','--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','1_2',
    ...(resume?['--resume','hand:1']:[`--at=${START.join(',')}`]),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),
    '--save-dir',profile,'--test-port',String(port),'--width','960','--height','640',...(facade?['--facade-cache',facade]:[])];
}
function read(path,max=16*1024*1024){const s=statSync(path);assert(s.isFile()&&s.size<=max,`bounded file: ${path}`);return readFileSync(path);}
function json(path,data){const text=JSON.stringify(data,null,2);assert(Buffer.byteLength(text)<16*1024*1024,'evidence bound');writeFileSync(path,text);}
function ring(p,points){let inside=false;for(let i=0,j=points.length-1;i<points.length;j=i++){const a=points[i],b=points[j];if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])inside=!inside;}return inside;}
const polygon=(p,rings)=>rings.reduce((inside,r)=>inside!==ring(p,r),false);
export function frontDot(point,head,normal){const dx=point[0]-head[0],dy=point[1]-head[1];return(dx*normal[0]+dy*normal[1])/Math.hypot(dx,dy);}

export function auditSource(){
  const paths=['public/data/ujezd_now/index.json','public/data/ujezd_now/signals.json','public/data/ujezd_now/tiles/1_2.json','src/signals.ts','src/car.ts','src/people.ts','src/network.ts','rust/assets/signal-heads-v1.json'];
  const bytes=paths.map(p=>read(join(root,p))),[index,data,tile]=bytes.slice(0,3).map(b=>JSON.parse(b));
  assert.equal(index.area,'ujezd');assert.equal(index.tile,250);assert.deepEqual(tile.box,[-358.45,-56.12,-108.45,193.88]);
  assert.deepEqual(data.edges[CAR_ID].slice(3),CAR);assert.deepEqual(data.walk[PED_ID].slice(2,4),PED);
  assert.equal(data.walk[PED_ID].length,5);assert(!Object.hasOwn(tile,'solid'),'explicit solid field changed; re-audit instead of assuming clear');
  const pavement=p=>(tile.roads.pavement??[]).some(poly=>polygon(p,poly));
  const setts=p=>(tile.roads.sett??[]).some(poly=>polygon(p,poly));
  const building=p=>tile.buildings.some(b=>(b.minh??0)<=.9&&polygon(p,b.rings));
  const hatch=[START[0]-2,START[1]+5],hatchCorners=[[-.875,-1.95],[.875,-1.95],[-.875,1.95],[.875,1.95]].map(p=>[hatch[0]+p[0],hatch[1]+p[1]]);
  assert(bytes[4].toString().includes('hatch: { L: 3.9, W: 1.75'),'actual starter Hatch dimensions changed');
  assert(bytes[4].toString().includes('this.r = W / 2 + 0.02;'),'source collision-circle contract changed');
  assert(bytes[5].toString().includes('const g = this.ground, r = 0.3;'),'source Walker radius changed');
  // Outline proof only. Native World ready/finite/solid/camera remains mandatory.
  for(const p of [START,hatch,...hatchCorners])assert(!building(p),'cold walker/Hatch footprint enters actual building outline');
  assert(pavement(START)&&pavement(hatch),'actual starter centres left source pavement');
  const path=[START,[-185,-40],CAR_VIEW,[-185.5,-35],[-187,-34],[-186.3,-21],PED_VIEW],samples=[];
  for(let i=1;i<path.length;i++)for(let j=0;j<=24;j++){const t=j/24,p=path[i].map((n,k)=>path[i-1][k]+(n-path[i-1][k])*t);assert((pavement(p)||setts(p))&&!building(p),'ordinary approach left actual pavement/setts or enters building');samples.push({point:p,surface:pavement(p)?'pavement':'sett'});}
  // Both ordinary north-facing and south-facing TPV retract rays, not a camera
  // pose override. Actual camera collision/readiness is checked on the child.
  for(const p of path)for(const d of [-1,1])for(let n=0;n<=10;n++)assert(!building([p[0],p[1]+d*n*.5]),'TPV look ray enters a source building outline');
  const ast=ts.createSourceFile('signals.ts',bytes[3].toString(),ts.ScriptTarget.Latest,true);
  const names=['GREEN','AMBER','RED','READY','AMBER_T','CLEAR','READY_T'];
  const declarations=ast.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):ts.isFunctionDeclaration(s)&&s.name?.text==='light'?[s.getText(ast).replace(/^export /,'')]:[]).join('\n');
  const code=ts.transpileModule(declarations+'\nreturn {light,GREEN,AMBER,RED,READY};',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
  const oracle=new Function(code)();assert.equal(typeof oracle.light,'function');
  const labels=new Map(['GREEN','AMBER','RED','READY'].map(n=>[oracle[n],n.toLowerCase()]));
  const phase=(junction,phase,time)=>{const [g0,g1,offset]=data.junctions[junction];return labels.get(oracle.light({j:{g0,g1,offset},phase},time));};
  const heads=[];
  for(const [id,[stop,junction,p,...xy]]of Object.entries(data.edges)){assert(xy.length>0&&xy.length%2===0,'observer requires actual surveyed car poles');for(let i=0;i<xy.length;i+=2)heads.push({id,walk:false,point:xy.slice(i,i+2),junction,phase:p,ordinal:i/2,stop});}
  for(const [id,row]of Object.entries(data.walk))for(let i=0;i<row.length;i+=5){const [junction,p,x,y]=row.slice(i,i+5);heads.push({id,walk:true,point:[x,y],junction,phase:p,ordinal:i/5});}
  const net=ts.createSourceFile('network.ts',bytes[6].toString(),ts.ScriptTarget.Latest,true);
  const pieces=net.statements.flatMap(n=>ts.isClassDeclaration(n)&&n.name?.text==='Polyline'?[n.getText(net).replace(/^export /,'')]:ts.isFunctionDeclaration(n)&&n.name?.text==='offsetLine'?[n.getText(net).replace(/^export /,'')]:ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>d.name.getText(net)==='clamp').map(d=>'const '+d.getText(net)+';'):[]).join('\n');
  const network=new Function(ts.transpileModule(pieces+'\nreturn {Polyline,offsetLine};',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
  const edge=tile.drive.find(e=>e.id===CAR_ID);assert(edge,'actual car head street absent');const line=new network.Polyline(network.offsetLine(edge.pts,edge.width/2+.6)),carAngle=line.at(line.length-data.edges[CAR_ID][0]).ang;
  const normal=angle=>[-Math.cos(angle),-Math.sin(angle)],pedAngle=data.walk[PED_ID][4]*Math.PI/180+Math.PI;
  const model=JSON.parse(bytes[7]);const readability={car:{point:CAR,normal:normal(carAngle),view:CAR_VIEW,bounds:model.parts.find(p=>p.name==='StreetCarHead').bounds,lens_y:2.55,lens_z:.26},pedestrian:{point:PED,normal:normal(pedAngle),view:PED_VIEW,bounds:model.parts.find(p=>p.name==='StreetPedHead').bounds,lens_y:2.3,lens_z:.219}};
  for(const r of Object.values(readability)){r.front_dot=frontDot(r.view,r.point,r.normal);assert(r.front_dot>=.92,'planned lens inspection is side-on');}
  return{index,data,heads,phase,readability,clear:p=>p.every(Number.isFinite)&&p[0]>=tile.box[0]&&p[0]<tile.box[2]&&p[1]>=tile.box[1]&&p[1]<tile.box[3]&&!building(p),proof:{scope:'actual source outlines only; live Native World/support/camera qualification still required',files:Object.fromEntries(paths.map((p,i)=>[p,hash(bytes[i])])),tile:[1,2],walker:START,hatch,hatch_corners:hatchCorners,hatch_corners_scope:'constructor-coordinate footprint only; live actual body/circles separately audited after first source tick',ordinary_path:path,sample_count:samples.length,targets:{car:{id:CAR_ID,point:CAR},pedestrian:{id:PED_ID,point:PED}},source_light_extraction_sha256:hash(code),readability,surfaces:{pavement:samples.filter(p=>p.surface==='pavement').length,sett:samples.filter(p=>p.surface==='sett').length}}};
}
function headFor(s,kind){const walk=kind==='pedestrian',point=walk?PED:CAR;const head=s.signal_heads.instances.find(p=>p.walk===walk&&Math.hypot(p.root[3][0]-point[0],p.root[3][2]+point[1])<1e-5);assert(head,'authored readable head absent');return head;}
function worldPoint(root,p){return p.map((_,i)=>root[3][i]+p.reduce((n,v,k)=>n+root[k][i]*v,0));}
export function checkReadable(s,source,kind){
  const head=headFor(s,kind),r=source.readability[kind],camera=s.camera,[width,height]=s.size??[960,640],eye=[camera.eye[0],-camera.eye[2]];
  assert(head.root[2][0]*r.normal[0]-head.root[2][2]*r.normal[1]>1-1e-10,'actual head front differs from Source authoring');
  const dot=frontDot(eye,r.point,r.normal);assert(dot>=.92,`actual ${kind} eye is side-on (${dot})`);
  const sub=(a,b)=>a.map((v,i)=>v-b[i]),dot3=(a,b)=>a.reduce((n,v,i)=>n+v*b[i],0),unit=v=>v.map(n=>n/Math.hypot(...v)),cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
  const forward=unit(sub(camera.target,camera.eye)),right=unit(cross(forward,camera.up??[0,1,0])),up=cross(right,forward),tangent=Math.tan(camera.fov*Math.PI/360);
  const pixels=[];for(const x of [r.bounds[0][0],r.bounds[1][0]])for(const y of [r.bounds[0][1],r.bounds[1][1]])for(const z of [r.bounds[0][2],r.bounds[1][2]]){const d=sub(worldPoint(head.root,[x,y,z]),camera.eye),depth=dot3(d,forward);assert(depth>camera.near,'head crosses actual near plane');pixels.push([(1+dot3(d,right)/(depth*tangent*width/height))*width/2,(1-dot3(d,up)/(depth*tangent))*height/2]);}
  const rectangle=[Math.min(...pixels.map(p=>p[0])),Math.min(...pixels.map(p=>p[1])),Math.max(...pixels.map(p=>p[0])),Math.max(...pixels.map(p=>p[1]))];
  assert(rectangle[0]>32&&rectangle[2]<width-32&&rectangle[1]>190&&rectangle[3]<height-32,`actual ${kind} head is clipped or under ordinary HUD: ${rectangle}`);
  return{front_dot:dot,head_rectangle_pixels:rectangle,source_bounds:r.bounds,phase:head.phase,mode:head.walk?(head.phase==='green'?'go':'stop'):head.phase};
}
export function checkColdHatch(s,source){
  const c=s.game.car,shape=c.interaction_geometry;assert.equal(c.class,'hatch');
  assert(c.origin?.length===3&&c.origin.every(Number.isFinite),'cached constructor origin absent');
  assert(Math.hypot(c.origin[0]-(START[0]-2),c.origin[1]-(START[1]+5))<.001,'cold constructor origin changed');
  assert([c.x,c.y,c.h,c.vx,c.vy].every(Number.isFinite)&&Math.hypot(c.vx,c.vy)<.1,'cold Hatch is not an ordinary near-stationary body');
  assert.equal(shape.length,3.9);assert.equal(shape.width,1.75);assert(Number.isFinite(s.game.car_support.gz),'actual Hatch support unavailable');
  const local=(along,left)=>[c.x+Math.cos(c.h)*along-Math.sin(c.h)*left,c.y+Math.sin(c.h)*along+Math.cos(c.h)*left];
  const corners=[[-1,-1],[-1,1],[1,-1],[1,1]].map(([along,left])=>local(along*shape.length/2,left*shape.width/2));
  const radius=shape.width/2+.02,n=Math.max(3,Math.ceil((shape.length-2*radius)/(2*radius))+1),end=shape.length/2-radius;
  const circles=Array.from({length:n},(_,i)=>({centre:local(-end+2*end*i/(n-1),0),radius}));
  const points=[[c.x,c.y],...corners,...circles.flatMap(q=>[q.centre,...Array.from({length:8},(_,i)=>[q.centre[0]+radius*Math.cos(i*Math.PI/4),q.centre[1]+radius*Math.sin(i*Math.PI/4)])])];
  assert(points.every(source.clear),'actual body/collision footprint left known tile or enters a source building outline');
  let clearance=Infinity;const path=source.proof.ordinary_path;
  for(let i=1;i<path.length;i++)for(let j=0;j<=48;j++){const p=path[i].map((n,k)=>path[i-1][k]+(n-path[i-1][k])*j/48);for(const q of circles)clearance=Math.min(clearance,Math.hypot(p[0]-q.centre[0],p[1]-q.centre[1])-q.radius-.3);}
  assert(clearance>.05,'ordinary walking path brushes the actual parked Hatch collision circles');
  return{scope:'cached constructor origin separately from current live plan-body centre; source outline/circle audit, actual native support required',constructor_origin:c.origin,centre:[c.x,c.y],heading:c.h,dimensions:shape,corners,circles,walker_radius:.3,path_clearance:clearance,support:s.game.car_support};
}
export function checkPacket(s,source,{capture=false,view}={}){
  const h=s.signal_heads;assert(h?.source_ready&&h.gpu_ready,'authentic signal head model/GPU bank unavailable');
  for(const k of ['source_error','gpu_error','view_error'])assert.equal(h[k],null,`${k}: ${h[k]}`);
  assert(h.source_cpu_bytes>0&&h.gpu_bytes>0);assert(h.placement?.heads>0&&h.placement.drawn>0);
  assert.equal(h.placement.pending_road,0);assert.equal(h.placement.pending_height,0,'mapped head height unready');
  assert(Array.isArray(h.instances)&&h.instances.length>0&&h.instances.length<=800);
  assert.equal(new Set(h.instances.map(p=>p.key)).size,h.instances.length,'duplicate live head key');
  assert(s.traffic_signals?.ready&&!s.traffic_signals.pending&&s.traffic_signals.error===null);
  assert.deepEqual(s.traffic_signals.source_hash,[...Buffer.from(source.proof.files['public/data/ujezd_now/signals.json'],'hex')]);
  const clock=capture?s.progress.clock:h.render.time;assert(Number.isFinite(clock),'actual packet clock absent');
  for(const p of h.instances){assert(Number.isSafeInteger(p.key)&&p.key>0,'unrepresentable render lifetime key');assert(p.root.length===4&&p.root.every(r=>r.length===4&&r.every(Number.isFinite)));
    const matches=source.heads.filter(q=>q.walk===p.walk&&Math.hypot(q.point[0]-p.root[3][0],q.point[1]+p.root[3][2])<1e-5);
    assert(matches.length>0,'packet contains an unauthored head position');assert(matches.some(q=>source.phase(q.junction,q.phase,clock)===p.phase),'packet differs from actual source light at its clock');}
  for(const [walk,point]of [[false,CAR],[true,PED]])assert(h.instances.some(p=>p.walk===walk&&Math.hypot(p.root[3][0]-point[0],p.root[3][2]+point[1])<1e-5),'audited car/ped head missing from gathered source picture');
  if(capture){const r=h.render,d=s.capture_draw;assert.equal(r.heads,h.instances.length);assert.equal(r.cars+r.walks,r.heads);assert.equal(r.walks,h.instances.filter(p=>p.walk).length);assert(r.cars>0&&r.walks>0);assert.equal(r.street,view!=='overhead');assert(Math.abs(r.time-s.progress.clock)<1e-8,'capture packet used another clock');
    assert(d.signal_head_draws>0&&d.signal_head_instances>0&&d.signal_lamp_instances>0,'prepared mapped heads produced no actual draw');assert.equal(d.signal_head_instances,r.heads);assert.equal(d.signal_lamp_instances,3*r.cars+2*r.walks);assert.equal(d.signal_head_draws,1+(r.street?2:3)*Number(r.cars>0)+(r.street?2:3)*Number(r.walks>0),'Source overhead glows/flares missing, or street lenses received overview cues');}
  return h;
}
export function selfTest(){const source=auditSource();const clock=43200;const instances=source.heads.filter(q=>[CAR_ID,PED_ID].includes(q.id)).map((q,i)=>({key:(i+1)*131072,walk:q.walk,phase:source.phase(q.junction,q.phase,clock),root:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[q.point[0],7,-q.point[1],1]]}));
  for(const resume of [false,true]){const args=launchArguments({resume,profile:'owned-profile',port:12345});assert.equal(args.some(a=>a.startsWith('--at=')),!resume);assert.equal(args.includes('--resume'),resume);assert(!args.includes('--foundation')&&!args.includes('--benchmark'));assert(args.includes('--scripted')&&args.includes('--mute'));assert.equal(args[args.indexOf('--test-render-hz')+1],'5');assert.equal(args[args.indexOf('--tile')+1],'1_2');if(resume)assert.equal(args[args.indexOf('--resume')+1],'hand:1');}
  const s={progress:{clock},traffic_signals:{ready:true,pending:false,error:null,source_hash:[...Buffer.from(source.proof.files['public/data/ujezd_now/signals.json'],'hex')]},signal_heads:{source_ready:true,gpu_ready:true,source_error:null,gpu_error:null,view_error:null,source_cpu_bytes:1,gpu_bytes:1,placement:{heads:instances.length,drawn:instances.length,pending_road:0,pending_height:0},render:{heads:instances.length,cars:instances.filter(p=>!p.walk).length,walks:instances.filter(p=>p.walk).length,street:true,time:clock},instances},capture_draw:{signal_head_draws:5,signal_head_instances:instances.length,signal_lamp_instances:5}};
  checkPacket(s,source,{capture:true,view:'eye'});assert.throws(()=>checkPacket({...s,capture_draw:{...s.capture_draw,signal_head_draws:0}},source,{capture:true,view:'eye'}));
  const overhead=structuredClone(s);overhead.signal_heads.render.street=false;overhead.capture_draw.signal_head_draws=7;
  checkPacket(overhead,source,{capture:true,view:'overhead'});
  assert.throws(()=>checkPacket({...overhead,capture_draw:{...overhead.capture_draw,signal_head_draws:5}},source,{capture:true,view:'overhead'}),'overview must include both real cue draws');
  assert.throws(()=>checkPacket({...s,capture_draw:{...s.capture_draw,signal_head_draws:7}},source,{capture:true,view:'eye'}),'street must not draw overview cues');
  const wrong=structuredClone(s);wrong.signal_heads.instances[0].phase='invented';assert.throws(()=>checkPacket(wrong,source));
  for(const [kind,r]of Object.entries(source.readability)){
    const [nx,ny]=r.normal,root=[[-ny,0,-nx,0],[0,1,0,0],[nx,0,-ny,0],[r.point[0],0,-r.point[1],1]],eye=[r.view[0]-.3*nx,1.6,-r.view[1]+.3*ny],target=worldPoint(root,[0,r.lens_y,r.lens_z]);
    const frame={size:[960,640],camera:{eye,target,up:[0,1,0],fov:55,near:.2},signal_heads:{instances:[{walk:kind==='pedestrian',root,phase:'red'}]}};
    checkReadable(frame,source,kind);
    if(kind==='pedestrian'){const side=structuredClone(frame);side.camera.eye=[-186.38,1.6,20.54];assert.throws(()=>checkReadable(side,source,kind),'old side view must refuse glyph acceptance');}
  }
  // Regression from the preserved first GPU receipt: current plan-body centre
  // differs from cached constructor origin after the genuine initial tick.
  const cold={game:{car:{class:'hatch',origin:[-187,-40,0],x:-187,y:-38.61995122663266,h:Math.PI/2,vx:0,vy:.002926402037411429,interaction_geometry:{length:3.9,width:1.75}},car_support:{gz:12.671905558396379}}};
  const proof=checkColdHatch(cold,source);assert.equal(proof.centre[1],cold.game.car.y);assert.notEqual(proof.corners[0][1],source.proof.hatch_corners[0][1]);
  const foreign=structuredClone(cold);foreign.game.car.origin[0]+=1;assert.throws(()=>checkColdHatch(foreign,source));return source.proof;
}

async function main(){
  const option=n=>process.argv.slice(2).find(a=>a.startsWith(`--${n}=`))?.slice(n.length+3);
  assert(process.argv.slice(2).every(a=>/^--(?:binary|facade-cache)=/.test(a)),'only --binary/--facade-cache paths accepted');
  const source=auditSource(),validator=await sourceValidator();
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024));
  const facade=option('facade-cache')?resolve(root,option('facade-cache')):null;if(facade)assert(statSync(facade).isDirectory());
  const out=join(root,'docs/evidence/rust-signal-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});
  const profile=join(out,'profile'),trace=[],captures=[],phases=[],glyphWait=[],runs=[];let active,last,noonSeed,coldHatch,error,passed=false,deadline,hardTimer,aborted=false;
  const signals=['SIGINT','SIGTERM','SIGHUP'],before=new Map(signals.map(k=>[k,process.listeners(k)]));
  const lease=await checkIn('bench','Exclusive mapped native signal-head walking/phase/GPU correctness (no timing)');
  for(const sig of signals)for(const listener of process.listeners(sig))if(!before.get(sig).includes(listener))process.removeListener(sig,listener);
  const interrupt=()=>{aborted=true;if(active&&!active.exited)active.child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,interrupted:true,error:'Interrupted while waiting for exclusive device ownership; no child launched'});lease.out();process.exit(130);}};for(const sig of signals)process.on(sig,interrupt);
  function bounded(){assert(!aborted,'observer interrupted');assert(Date.now()<deadline,'whole signal observer deadline');assert(!active?.overflow,'native log exceeded4MiB');}
  async function within(p,ms,label){let t;try{return await Promise.race([p,new Promise((_,j)=>{t=setTimeout(()=>j(Error(label)),ms);})]);}finally{clearTimeout(t);}}
  async function call(command){bounded();assert(active?.confirmed&&!active.exited,'only confirmed owned child may receive commands');const s=await send(command,active.port);if(s.game)last=s;return s;}
  function valid(s){bounded();assert.equal(s.handling,'physical');assert(!s.game.driving&&!s.game.boarding.play);assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground));assert(Number.isFinite(s.game.walker_support.gz));assert(!s.camera_blocked&&s.follow_camera.error===null&&s.eye_camera.error===null);assert.equal(s.presentation_error,null);assert.equal(s.game.collisions,0);assert(!s.tile_errors?.length);return s;}
  function mark(label,s=last){assert(trace.length<32);trace.push({label,run:active.number,frames:s.frames,game:s.game,clock:s.progress.clock,signal_heads:s.signal_heads,graphics:s.graphics});}
  async function ready(label,generation=-1){const until=Date.now()+90000;while(Date.now()<until){assert(!active.exited,active.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));for(const k of ['source_error','gpu_error','view_error'])assert(!s.signal_heads?.[k],JSON.stringify(s.signal_heads));if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy&&s.signal_heads?.gpu_ready&&s.signal_heads.placement?.drawn>0){valid(s);mark(label,s);return s;}await sleep(30);}throw Error(`native readiness timeout: ${label}`);}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function launch(resume){bounded();assert(!active);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=launchArguments({resume,profile,port,facade});
    const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=active={child,args,port,number:runs.length,confirmed:false,exited:false,log:''};runs.push(a);
    a.done=new Promise(r=>{let failure;child.on('error',e=>{failure=String(e);a.exited=true;});child.on('exit',()=>a.exited=true);child.on('close',(code,signal)=>{a.exit_result=failure?{error:failure}:{code,signal};r(a.exit_result);});});const append=b=>{if(a.log.length+b.length>4*1024*1024){a.overflow=true;child.kill();}else a.log+=b;};child.stdout.on('data',append);child.stderr.on('data',append);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(a.log.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned child did not confirm dynamic API port');return ready(resume?'noon-resumed':'cold-source-start');}
  async function stop(){const a=active;await call({op:'shutdown'});const result=await within(a.done,20000,'normal source final-save shutdown timed out');assert.equal(result.code,0,a.log);assert(!/panicked|uncaptured GPU error/i.test(a.log));writeFileSync(join(out,`native-${a.number}.log`),a.log);active=null;}
  async function face(point,pitch=0){await call({op:'view',view:'third'});const s=valid(await call({op:'status'})),w=s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(point[1]-w.y,point[0]-w.x)-w.h),pitch});await step({},30);}
  async function aimLens(kind){await call({op:'view',view:'eye'});await step({},24);for(let n=0;n<3;n++){const s=valid(await call({op:'status'})),h=headFor(s,kind),r=source.readability[kind],p=worldPoint(h.root,[0,r.lens_y,r.lens_z]),eye=s.camera.eye,w=s.game.walker;
    await call({op:'orbit',yaw:wrap(Math.atan2(-p[2]-w.y,p[0]-w.x)-w.h),pitch:Math.atan2(p[1]-eye[1],Math.hypot(p[0]-eye[0],p[2]-eye[2]))});await step({},12);}}
  async function walk(point,label){await face(point);let s=valid(await call({op:'status'}));const before=s.game.distance_walked;for(let n=0;n<600&&Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])>.13;n+=3)s=await step({throttle:.65},3);assert(Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<.2,`ordinary walk missed ${label}`);assert(s.game.distance_walked>before);await step({},12);mark(label);}
  async function shot(label,view,settle=24,readable=null){assert(captures.length<14);await call({op:'view',view});if(settle)await step({},settle);if(readable)checkReadable(valid(await call({op:'status'})),source,readable);const status=valid(await call({op:'capture',path:join(out,`${label}.png`)})),record=JSON.parse(read(join(out,`${label}.json`),4*1024*1024)),s={...status,...record};assert.deepEqual(record.game,status.game);valid(s);checkPacket(s,source,{capture:true,view});assert.equal(s.capture_samples,acceptedRenderSamples(s));assert(s.capture_draw.world_draws>0);const height=s.camera.eye[1]-s.ground;if(view==='eye')assert(height>.8&&height<2.4,'capture is not pedestrian eye height');if(view==='overhead')assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4,'overhead is not the ordinary100m view');assert(read(join(out,`${label}.png`),8*1024*1024).length>1000);const readability=readable?checkReadable(s,source,readable):null;captures.push({label,view,clock:s.progress.clock,camera:s.camera,signal_heads:s.signal_heads,draw:s.capture_draw,readability});mark(label,s);return s;}
  try{await lease.take();deadline=Date.now()+300000;hardTimer=setTimeout(()=>{if(active&&!active.exited)active.child.kill();},300000);
    let s=await launch(false);assert(Math.hypot(s.game.walker.x-START[0],s.game.walker.y-START[1])<.001);coldHatch=checkColdHatch(s,source);
    noonSeed=await seedNoonSave({out,profile,call,stop});const seedRaw=read(file(profile,'hand:1'));assert(validator.upgrade(JSON.parse(seedRaw)),'actual source rejects noon manual save');
    s=await launch(true);assertNoonResume(s,noonSeed);mark('source-noon-qualified',s);
    await walk([-185,-40],'ordinary-car-head-approach');await face(CAR,.12);await shot('car-third','third');
    await walk(CAR_VIEW,'ordinary-car-eye-retreat');await aimLens('car');await shot('car-eye','eye',0,'car');await shot('junction-overhead','overhead');
    await walk([-185.5,-35],'ordinary-pavement-north');await walk([-187,-34],'pavement-corner');await walk([-186.3,-21],'ordinary-pedestrian-head-approach');await walk(PED_VIEW,'ordinary-pedestrian-front');await aimLens('pedestrian');
    const glyphs=new Set();for(let i=0;i<112&&glyphs.size<2;i++){s=await step({},30);const mode=source.phase(0,1,s.progress.clock)==='green'?'go':'stop';glyphWait.push({clock:s.progress.clock,mode});if(!glyphs.has(mode)){await shot(`pedestrian-eye-${mode}`,'eye',0,'pedestrian');assert.equal(captures.at(-1).readability.mode,mode);glyphs.add(mode);}}
    assert.equal(glyphs.size,2,'ordinary Source clock did not expose both pedestrian glyphs');await shot('pedestrian-third','third');await aimLens('car');
    const seen=new Set(),pedSeen=new Set();for(let i=0;i<112;i++){s=await step({},30);const phase=source.phase(0,0,s.progress.clock),pedestrian=source.phase(0,1,s.progress.clock)==='green'?'go':'stop';assert(phases.length<128);phases.push({clock:s.progress.clock,car:phase,pedestrian});pedSeen.add(pedestrian);if(!seen.has(phase)){seen.add(phase);await shot(`phase-${phase}`,'eye',0);}if(seen.size===4&&pedSeen.size===2&&i>=100)break;}
    assert.deepEqual([...seen].sort(),['amber','green','ready','red']);assert.deepEqual([...pedSeen].sort(),['go','stop']);
    s=await call({op:'pause',value:true});const frozen={game:s.game,progress:s.progress};s=await step({},120);assert.deepEqual({game:s.game,progress:s.progress},frozen,'pause advanced actual player/Clock');
    s=await shot('paused-eye','eye');const retained={game:s.game,progress:s.progress,keys:s.signal_heads.instances.map(p=>p.key),source:s.traffic_signals.source_hash,cpu:s.signal_heads.source_cpu_bytes,gpu:s.signal_heads.gpu_bytes},generation=s.graphics.generation;
    const destroy=await call({op:'gpu_destroy'});assert(destroy.destroy_requested);await ready('recreated-source-heads',generation);s=await shot('recreated-eye','eye');assert.equal(s.graphics.generation,generation+1);assert.deepEqual({game:s.game,progress:s.progress,keys:s.signal_heads.instances.map(p=>p.key),source:s.traffic_signals.source_hash,cpu:s.signal_heads.source_cpu_bytes,gpu:s.signal_heads.gpu_bytes},retained,'GPU recreation changed retained source head/player ownership');
    await call({op:'pause',value:false});await step({},30);await shot('recreated-overhead','overhead');await stop();passed=true;
  }catch(e){error=e;}finally{try{if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}try{await within(active.done,3000,'cleanup');}catch{}if(!active.exited){active.child.kill();try{await within(active.done,3000,'cleanup-kill');}catch{}}}clearTimeout(hardTimer);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace,phases,glyph_wait:glyphWait});json(join(out,'result.json'),{passed:passed&&!error,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,scope:'mapped source head geometry/phases, real short walking/eye/TPV/100m overview, pause and retained GPU recovery; aggregate draw, no per-ID raster proof or full traffic/post/shadow parity',binary,binary_sha256:binaryHash,facade_cache:facade,source:source.proof,source_save_validator_sha256:validator.sha256,noon_source_save_seed:noonSeed,cold_hatch:coldHatch,fixed_steps:fixed.stats,trace,phases,glyph_wait:glyphWait,captures,runs:runs.map(a=>({pid:a.child.pid,args:a.args,cleanup_observed:a.exited,exit:a.exit_result})),error:error?.stack??null});}finally{for(const sig of signals)process.removeListener(sig,interrupt);lease.out();}}
  if(error)throw error;assert(passed);console.log(`Passed mapped source signal observer; inspect captures: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){console.log(JSON.stringify(selfTest(),null,2));console.log('Signal source/observer CPU checks passed; no executable/device accessed.');}else await main();}
