// Optional actual-Praha journey in the existing owned-car carrier. Inputs only.
import assert from 'node:assert/strict';
import {sourceGpuProfile} from './rust-first-person-check.mjs';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {pursuit} from './rust-driving-controls.mjs';
import {usableWay,routeReadiness} from './rust-taxi-route-check.mjs';
import {parkedCruiseSteps,parkedEgress,parkedStreet,parkedReverseClearance,parkedManeuverClearance} from './rust-traffic-theft-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const point=s=>[s.game.car.x,s.game.car.y],speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const tunnel='31792935>31792934>0',backTunnel='31792934>31792935>0';
const palacky='4696829350>4696829349>0',jirasek='1826645321>1434602894>0';
export function districtPlan(data,index){
 assert.equal(index.area,'praha');assert.equal(index.tile,250);
 const goal=[-3382.15,210.66],inputs=[],edges=new Map();
 // The authenticated Source preflight bounds both directed ways and their
 // possible same-graph endpoint approaches; this is metadata, not loaded World.
 const box=[-4948.7808,-609.8306,-2730.0100,2998.0278];
 for(let i=Math.floor((box[0]+index.origin[0])/250);i<=Math.floor((box[2]+index.origin[0])/250);i++)for(let j=Math.floor((box[1]+index.origin[1])/250);j<=Math.floor((box[3]+index.origin[1])/250);j++){
  const key=i+'_'+j,path=join(data,'tiles',key+'.json');assert(statSync(path).size<=512*1024);const raw=readFileSync(path),tile=JSON.parse(raw);
  inputs.push({key,bytes:raw.length,sha256:createHash('sha256').update(raw).digest('hex')});
  for(const edge of tile.drive){const known=edges.get(edge.id);if(known){assert.deepEqual(known.pts,edge.pts,'same Source edge changed its geometry');for(const field of['u','v','bridge','tunnel','level'])assert.equal(known[field],edge[field],'same Source edge changed its topology/layer');}else edges.set(edge.id,edge);}
 }
 assert(inputs.length<=192&&edges.size<=4096,'bounded genuine district metadata');
 for(const [id,kind,level]of[[palacky,'bridge',1],[jirasek,'bridge',1],[tunnel,'tunnel',-1],[backTunnel,'tunnel',-1]]){const e=edges.get(id);assert(e?.[kind]&&e.level===level,'actual district bridge/tunnel source changed');}
 const portal=JSON.parse(readFileSync(join(data,'tiles/55_54.json'))),wall=portal.stepLines.find(line=>line.pts.some(p=>Math.hypot(p[0]+3558,p[1]-440)<15)&&line.pts.some(p=>Math.abs(p[2]-p[3])>1));
 assert(wall&&portal.structures.some(s=>s.kind==='tunnel'&&s.level===-1),'genuine surveyed portal retaining wall absent');
 for(const key of ['53_58','54_58','55_53','55_54'])for(const suffix of ['height.bin.gz','tin.bin.gz','levels.bin.gz','ipr.bin.gz'])assert(statSync(join(data,'tiles',key+'.'+suffix)).size>0,'actual bridge/tunnel payload missing');
 return{data,goal,edges,index,inputs,wall:{tile:[55,54],line:wall},reference_metres:5512.075861523652,additional_trace_marks:18,
  max_steps:Math.ceil(5512.075861523652/2*60)+3600,wall_allowance_ms:Math.ceil((5512.075861523652/2+180)*1000)};
}
export function mapPixel(frame,goal){
 assert(frame&&[...frame.centre,frame.half_height,frame.width,frame.height,frame.dpr,...goal].every(Number.isFinite));
 assert(frame.width>=320&&frame.height>=240&&frame.dpr>=.5&&frame.dpr<=2&&frame.half_height>=80&&frame.half_height<=3000,'actual map frame bounds');
 const dpr=Math.min(frame.dpr,Math.max(.5,frame.height/320)),rect={x:20*dpr,y:150*dpr,width:frame.width-40*dpr,height:frame.height-170*dpr},scale=rect.height/(2*frame.half_height);
 const pixel=[rect.x+rect.width/2+(goal[0]-frame.centre[0])*scale,rect.y+rect.height/2-(goal[1]-frame.centre[1])*scale];
 return{pixel,inside:pixel[0]>rect.x+4&&pixel[0]<rect.x+rect.width-4&&pixel[1]>rect.y+4&&pixel[1]<rect.y+rect.height-4};
}
export function admittedWay(s,goal,plan,leg){
 const way=usableWay(s,goal,25);assert(way.edges.length<=128&&way.length>1500&&way.length<4500,'actual directed district way outside preflight');
 for(let i=0;i<way.edges.length;i++){const edge=plan.edges.get(way.edges[i].id);assert(edge,'route left authenticated district metadata');if(i)assert.equal(plan.edges.get(way.edges[i-1].id).v,edge.u,'actual directed Source route is disconnected');}
 const must=leg==='out'?[palacky,tunnel]:[backTunnel,jirasek];for(const id of must)assert(way.edges.some(e=>e.id===id),'actual directed way omitted required bridge/tunnel: '+id);
 assert(way.levels.includes(1)&&way.levels.includes(-1),'actual directed route has no bridge/tunnel levels');return way;
}
function cacheBill(s){
 const c=s.streaming,a=s.physics?.io?.cpu_admission,p=s.physics?.scene;
 assert(c&&a&&p&&a.limit_bytes>0&&a.gpu_limit_bytes>0,'actual Cache/Scene capacity not reported');
 const profile=sourceGpuProfile(a);
 assert(c.cpu_bytes<=a.limit_bytes&&c.gpu_bytes<=a.gpu_limit_bytes&&c.gpu_bytes+c.external_gpu_bytes<=a.source_gpu_profile_bytes,'actual Cache invoice exceeded its capacity');
 assert(c.wanted<=49&&c.pending_jobs<=2&&p.chunks<=p.chunk_limit&&p.shape_reservation_bytes<=p.shape_limit_bytes&&!p.fault,'unbounded or faulted actual Scene');
 return{cpu:c.cpu_bytes,gpu:c.gpu_bytes,external_gpu:c.external_gpu_bytes,cpu_limit:a.limit_bytes,gpu_limit:a.gpu_limit_bytes,source_gpu_profile:profile.tag,source_gpu_limit:profile.bytes,wanted:c.wanted,pending_jobs:c.pending_jobs,required_missing:c.required_missing,chunks:p.chunks,shapes:p.shape_reservation_bytes,shape_limit:p.shape_limit_bytes};
}
export function converged(s){const r=s.physics.io.cpu_admission.required_render_gpu;return s.streaming.required_missing===0&&s.physics.ready&&s.physics.r2_ready&&!s.physics.held_source_prefix&&r?.ready===true&&r.current_packets_ready===true&&!r.scene_cpu_pending&&!r.unknown_packets;}
function nearestSegment(s,way,segment){
 const p=point(s);let best={segment,d:Infinity};
 for(let i=segment;i<Math.min(way.points.length,segment+32);i++){if(way.levels[i-1]!==s.game.car_support.level)continue;const a=way.points[i-1],b=way.points[i],dx=b[0]-a[0],dy=b[1]-a[1],t=Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/(dx*dx+dy*dy)));const d=Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy);if(d<best.d)best={segment:i,d};}
 return best.d<5?best.segment:segment;
}
// Longer batches require a CURRENT real Source preference and a conservative
// empty swept neighbourhood. Unknown ownership/support always uses short input.
export function assistedBatch(s,way,segment,plan,goal,input){
 const normal=()=>parkedCruiseSteps(s,s.player_vehicle.id,way.points[segment],{throttle:input.throttle,steer:input.steer??s.lane_assist?.output?.steer??0},6);
 const assist=s.lane_assist,edge=plan.edges.get(assist?.edge?.id),c=s.game.car;
 if(s.physics.r2.local_envelope?.global_city_union!=='required_open'||s.physics.r2.local_envelope?.road_peers!==1024)return normal();
 if(!converged(s)||!assist?.active||!assist.satnav_preference||assist.hold!==null||assist.body!==s.player_vehicle.key||assist.controls?.filtered?.run!==true
  ||s.satnav?.revision!==s.navigation.revision||s.satnav.hold!==null||s.satnav.reached!==true||distance(s.satnav.target?.point??[Infinity,Infinity],goal)>1e-6
  ||!way.edges.some(e=>e.id===assist.edge.id)||!edge||edge.bridge||edge.tunnel||s.game.car_support.level!==0
  ||Math.abs(assist.output?.steer??1)>.08||distance(point(s),goal)<70)return normal();
 const m=s.physics.r2.owned_four_wheel?.readback?.motion;if(!m||m.owner!==s.physics.epoch||m.sequence!==s.physics.scene.steps||!m.wheel_contact.every(Boolean))return normal();
 const v=speed(s),reach=Math.max(22,v*2+10),co=Math.cos(c.h),si=Math.sin(c.h);
 // No long hold across a junction/curve even when the next Source action agrees.
 let ahead=0;for(let i=segment;i<way.points.length&&ahead<reach;i++){const a=i===segment?point(s):way.points[i-1],b=way.points[i],h=Math.atan2(b[1]-a[1],b[0]-a[0]);if(Math.abs(Math.atan2(Math.sin(h-c.h),Math.cos(h-c.h)))>.12)return normal();ahead+=distance(a,b);}if(ahead<reach)return normal();
 const peers=[...(s.physics.r2.nearby_four_wheel??[]),...(s.physics.r2.ridden_bikes??[])];
 for(const row of peers){if(same(row.id,s.player_vehicle.id))continue;const r=row.readback,p=r?.model?.[3];if(!p||r.owner!==s.physics.epoch||r.sequence!==s.physics.scene.steps)return normal();const x=p[0]-c.x,y=-p[2]-c.y;if(Math.hypot(x,y)<reach+8)return normal();}
 for(const row of [...(s.traffic?.poses??[]),...(s.motion?.poses??[]),...(s.crowd?.state?.poses??[]),...(s.traffic?.cycle_poses??[]),...(s.motion?.cycle_poses??[])]){if(same(row.id,s.player_vehicle.id))continue;if(![row.x,row.y].every(Number.isFinite))return normal();const x=row.x-c.x,y=row.y-c.y,forward=x*co+y*si,lateral=-x*si+y*co;if(forward>-8&&forward<reach+8&&Math.abs(lateral)<8)return normal();}
 // Bodies without located presentation, or a full nearest16 logical sample,
 // cannot certify that this long corridor is empty. Do not truncate actors.
 if(Object.values(s.physics.r2_external_people??{}).some(r=>r?.ids?.some(id=>id!==null)))return normal();
 const near=s.parking?.live?.nearby;if(!near||near.length>=16)return normal();
 for(const row of near)if(!same(row.id,s.player_vehicle.id)&&distance([row.x,row.y],point(s))<reach+8)return normal();
 return 120;
}
function edgePosition(p,edge){let station=0,best={distance:Infinity};for(let i=1;i<edge.pts.length;i++){const a=edge.pts[i-1],b=edge.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],length=Math.hypot(dx,dy);if(!length)continue;const t=Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/(length*length))),d=Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy);if(d<best.distance)best={distance:d,station:station+t*length,local:t*length,segment_length:length,heading:Math.atan2(dy,dx)};station+=length;}return{...best,length:station};}
export function routeRole(s,way,segment,plan){
 const level=way.levels[segment-1];
 for(const row of way.edges){const edge=plan.edges.get(row.id);if(!(edge.bridge||edge.tunnel)||edge.level!==level)continue;const p=edgePosition(point(s),edge);if(p.station>Math.min(5,p.length*.2)&&p.station<p.length-Math.min(5,p.length*.2)&&p.distance<Math.min(8,edge.width/2+1)){
  assert.equal(s.game.car_support.level,edge.level,'actual physical bridge/tunnel support layer differs from Source');const r=s.physics.r2.owned_four_wheel.readback;assert(r.motion.owner===s.physics.epoch&&r.motion.sequence===s.physics.scene.steps&&distance([r.model[3][0],-r.model[3][2]],point(s))<1e-7,'bridge/tunnel visit lacks the actual current finite-body readback');return edge;
 }}return null;
}
export function districtEgress(s,plan){
 const target={...s.game.car,id:s.player_vehicle.id},street=parkedStreet(plan.data,plan.index,target),proof=parkedEgress(s,target,street);
 if(!proof.logical_complete||proof.unknown.length||proof.people.length)throw obstructed(s,null,null,{phase:'initial-egress',clearance:proof});
 // Preview the maneuver we will ACTUALLY drive. A distant straight road goal
 // produces a shallower pursuit curve than a minimum-radius parking preview.
 const c=s.game.car,g=c.interaction_geometry,radius=c.physical_spec.radius;
 assert(g&&[g.length,g.width,radius].every(v=>Number.isFinite(v)&&v>0),'actual district turn geometry absent');
 const dx=street.point[0]-c.x,dy=street.point[1]-c.y,lateral=Math.abs(-dx*Math.sin(c.h)+dy*Math.cos(c.h));
 if(lateral>g.width/2&&street.forward>=-.2){
  const budget=Math.min(4,proof.rear===null?4:proof.rear-.5);
  for(const reverse of [0,...Array.from({length:14},(_,n)=>.75+n*.25)].filter(v=>v<=budget)){
   const maneuver=districtMergePlan(c,street,proof,reverse),poses=reverse?[...maneuver.poses,...districtMergePlan(c,street,proof,Math.max(0,reverse-.2)).poses]:maneuver.poses,
    clear=parkedManeuverClearance(s,target,poses);
   if(clear.ready)return{direction:reverse?'reverse':'forward',street,proof,merge:maneuver,reverse,preview:clear};
  }
  throw obstructed(s,null,null,{phase:'initial-egress',clearance:proof,reason:'no current swept body corridor for the Source-width parking maneuver'});
 }
 const offset=Math.min(radius,lateral),merge={lateral,radius,forward:Math.sqrt(Math.max(0,2*radius*offset-offset*offset))+Math.hypot(g.length,g.width)/2-g.length/2};
 const turnBlocked=proof.front!==null&&lateral>g.width/2&&proof.front<merge.forward;
 if(street.forward>=-.2&&!turnBlocked&&(proof.front===null||proof.front>.75))return{direction:'forward',street,proof,merge,reverse:0};
 const budget=Math.min(4,proof.rear===null?4:proof.rear-.5);
 const reverse=turnBlocked?Math.min(budget,Math.max(.75,merge.forward-proof.front+.5)):budget;
 if(reverse<.75)throw obstructed(s,null,null,{phase:'initial-egress',clearance:proof,merge});
 return{direction:'reverse',street,proof,merge,reverse};
}
export function districtMergePlan(c,street,proof,reverse){
 const g=c.interaction_geometry,radius=c.physical_spec.radius,rear=c.axles.rear,co=Math.cos(c.h),si=Math.sin(c.h),dx=street.point[0]-c.x,dy=street.point[1]-c.y;
 assert(Number.isFinite(rear)&&rear<0&&Number.isFinite(c.axles.front)&&c.axles.front>0,'actual rolling wheel stations required');
 assert(Number.isFinite(street.width)&&street.width>g.width+.5&&reverse>=0&&reverse<=4,'actual Source-width departure corridor');
 // Join the authenticated street point. Driving another half usable lane
 // across it adds an unnecessary excursion between the real parked owners.
 const side=Math.sign(-dx*si+dy*co),lateral=Math.abs(-dx*si+dy*co);
 assert(side&&lateral>0&&lateral<2*radius,'bounded Source turning-radius departure');
 const angle=Math.acos(1-lateral/(2*radius)),forward=2*radius*Math.sin(angle),pass=(proof.front??0)+g.length+Math.hypot(g.length,g.width)/2+.5;
 const pose=(f,l,h)=>({x:c.x+co*f-si*l,y:c.y+si*f+co*l,h});
 const poses=[];for(let n=0;n<=Math.ceil(reverse/.25);n++)poses.push(pose(-Math.min(reverse,n*.25),0,c.h));
 const count=Math.ceil(2*Math.hypot(radius,rear)*angle/.25);
 for(let n=1;n<=count;n++){const a=2*angle*n/count,t=a<=angle?a:2*angle-a,
  f=a<=angle?radius*Math.sin(t):forward-radius*Math.sin(t),
  l=a<=angle?radius*(1-Math.cos(t)):radius*(1+Math.cos(t)-2*Math.cos(angle));
  // The turning radius belongs to the rolling rear axle. Convert its arc
  // back to the same body origin used by the actual finite-body readback.
  // Omitting this offset misses the centre's intermediate lateral excursion.
  poses.push(pose(f-reverse-rear*(Math.cos(t)-1),side*(l-rear*Math.sin(t)),c.h+side*t));
 }
 const curveEnd=poses.at(-1),extra=Math.max(0,pass-(forward-reverse));
 for(let n=1;n<=Math.ceil(extra/.25);n++)poses.push(pose(forward-reverse+Math.min(extra,n*.25),side*lateral,c.h));
 return{profile:'ordinary_source_width_two_arc_departure',radius,rear,lateral,side,angle,heading:c.h,reverse,curveEnd,end:poses.at(-1),poses,metres:reverse+2*radius*angle+extra};
}
// Road entry is a crossed setup boundary, not a destination to circle back to.
// The complete current body must fit the SAME finite Source street segment.
export function districtMergeJoined(s,merge,road){
 const c=s.game.car,o=merge.owner,p=s.physics,r=p?.r2?.owned_four_wheel,m=r?.readback?.motion,origin=r?.readback?.model?.[3],g=c.interaction_geometry;
 if(!o||!road||road.id!==o.road||road.width!==o.width||road.bridge||road.tunnel||s.game.car_support.level!==(road.level??0)
   ||!s.game.driving||s.game.boarding.play||!p.ready||!p.r2_ready||p.scene?.fault||p.held_source_prefix||p.epoch!==o.epoch||!same(s.player_vehicle.id,o.id)||!same(r?.id,o.id)
   ||JSON.stringify(r.body_handle)!==JSON.stringify(o.body)||m?.owner!==o.epoch||m.sequence!==p.scene?.steps||m.wheel_count!==4||m.wheel_contact?.length!==4||!m.wheel_contact.every(Boolean)
   ||!origin||distance([origin[0],-origin[2]],point(s))>1e-7||c.damage!==o.damage||s.game.collisions!==o.collisions
   ||p.r2.contacts?.some(v=>same(v.source,o.id)||same(v.key?.Car,o.id)))return null;
 const past=(c.x-merge.end.x)*Math.cos(merge.heading)+(c.y-merge.end.y)*Math.sin(merge.heading),at=edgePosition(point(s),road),axes=c.axes,height=c.physical_spec.height;
 if(past<0||!g||![g.length,g.width,height].every(v=>Number.isFinite(v)&&v>0)||axes?.length!==3||!axes.every(v=>v.length===3&&v.every(Number.isFinite)))return null;
 const forward=[Math.cos(at.heading),Math.sin(at.heading)],normal=[-forward[1],forward[0]],extent=v=>g.length/2*Math.abs(axes[0][0]*v[0]+axes[0][1]*v[1])+g.width/2*Math.abs(axes[1][0]*v[0]+axes[1][1]*v[1])+height*Math.abs(axes[2][0]*v[0]+axes[2][1]*v[1]),across=extent(normal),along=extent(forward);
 if(axes[0][0]*forward[0]+axes[0][1]*forward[1]<=0)return null;
 if(![at.distance,across,along,at.local,at.segment_length].every(Number.isFinite)||at.distance+across+.25>road.width/2||at.local<along||at.local+along>at.segment_length)return null;
 return{profile:'actual_complete_body_on_source_street',edge:road.id,sequence:p.scene.steps,past_terminal:past,centre_gap:at.distance,body_across:across,body_along:along,width:road.width};
}
export function districtMergeInput(s,merge,phase,road=null){
 assert(Number.isInteger(phase)&&phase>=0&&phase<=2,'current ordinary parking maneuver phase');
 const c=s.game.car,angle=merge.side*Math.atan2(Math.sin(c.h-merge.heading),Math.cos(c.h-merge.heading));
 if(phase===0&&angle>=merge.angle)phase=1;
 if(phase===1&&angle<=.015)phase=2;
 // Keep aiming one existing lookahead ahead until actual lane entry is proven;
 // the short setup endpoint can already be behind the real finite body.
 if(phase===2){const joined=road&&districtMergeJoined(s,merge,road);if(joined)return{phase,reached:true,joined};const a=[merge.curveEnd.x,merge.curveEnd.y],b=road?[merge.end.x+Math.cos(merge.heading)*3,merge.end.y+Math.sin(merge.heading)*3]:[merge.end.x,merge.end.y];if(distance(a,b)<1e-8)return{phase,reached:!road,input:{handbrake:true}};const control=pursuit(s,1,a,[a,b],{wheelbase:c.axles.front-c.axles.rear,radius:merge.radius,cruise:.8,turnSpeed:.8,arrival:.2,lookahead:3});return road&&control.reached?{phase,input:{handbrake:true}}:{phase,...control};}
 return{phase,input:{throttle:Math.max(-1,Math.min(1,(.8-speed(s))*.8)),steer:phase===0?merge.side:-merge.side}};
}
export function districtProgress(window,s,station,count,input,clearance=0){
 window.steps+=count;window.best=Math.max(window.best,station);window.clearance=Math.max(window.clearance??0,clearance);
 const contacts=(s.physics.r2.contacts??[]).filter(c=>same(c.source,s.player_vehicle.id)||same(c.key?.Car,s.player_vehicle.id));
 if(contacts.length&&input.throttle>.2&&!input.handbrake)window.contacts++;
 if(window.steps>=300){
  const gained=window.best-window.station,lateral=window.clearance-(window.clearance_at??0),useful=Math.max(gained,lateral);
  if(useful<2&&(window.contacts>=60||useful<1))return{steps:window.steps,progress:gained,lateral_clearance:lateral,contact_samples:window.contacts,contacts:contacts.slice(0,4),input};
  window.steps=0;window.station=window.best;window.contacts=0;window.clearance_at=window.clearance;
 }
 return null;
}
function obstructed(s,way,segment,extra={}){
 const nearby=[...(s.physics.r2.nearby_four_wheel??[]),...(s.physics.r2.ridden_bikes??[])].filter(b=>!same(b.id,s.player_vehicle.id)).map(b=>({id:b.id,kind:b.readback?.kind,point:b.readback?.model?.[3]?.filter((_,i)=>i===0||i===2),sequence:b.readback?.sequence}));
 nearby.sort((a,b)=>Math.hypot(a.point?.[0]-s.game.car.x,-a.point?.[1]-s.game.car.y)-Math.hypot(b.point?.[0]-s.game.car.x,-b.point?.[1]-s.game.car.y));
 const detail={point:point(s),speed:speed(s),segment,target:way?.points?.[segment],...extra,contacts:s.physics.r2.contacts?.length,nearby:nearby.slice(0,8),assist:s.lane_assist};
 const error=new Error('ordinary district traffic/control obstruction: '+JSON.stringify(detail));error.classification='observer-traffic-or-control';error.obstruction=detail;return error;
}
// The existing parked observer may already have completed its real local road
// Way. Authenticate that actual boundary instead of running parking a second time.
export function admittedDeparture(s,p,plan){
 const c=s.game.car,r=s.physics.r2.owned_four_wheel,m=r?.readback?.motion;
 assert(p&&same(p.id,s.player_vehicle.id)&&same(r?.id,p.id)&&p.epoch===s.physics.epoch&&p.sequence===s.physics.scene.steps&&JSON.stringify(p.body)===JSON.stringify(r.body_handle),'district departed fullID/body/Scene frame differs');
 assert(p.route?.state==='ready'&&p.route.length>=20&&p.route.length<=180&&p.route.gap<=3&&/^[a-f0-9]{64}$/.test(p.route.sha256)&&Number.isInteger(p.steps)&&p.steps>0&&p.steps<=3600,'district actual completed departure route absent');
 assert(p.point?.length===2&&p.anchor?.length===2&&[...p.point,...p.anchor].every(Number.isFinite)&&distance(p.point,point(s))<1e-7&&distance(p.point,p.anchor)>10,'district real departure displacement absent');
 assert(r?.readback?.model?.[3]&&distance([r.readback.model[3][0],-r.readback.model[3][2]],point(s))<1e-7&&m?.owner===s.physics.epoch&&m.sequence===s.physics.scene.steps&&m.wheel_count===4&&m.wheel_contact.length===4&&m.wheel_contact.every(Boolean)&&s.physics.ready&&s.physics.r2_ready&&!s.physics.held_source_prefix&&s.streaming.required_missing===0&&s.physics.io.cpu_admission.required_render_gpu?.current_packets_ready===true,'district departed current wheel/support owner absent');
 const street=parkedStreet(plan.data,plan.index,{...c,id:p.id}),edge=plan.edges.get(street.edge);
 assert(edge&&s.game.car_support.level===(edge.level??0)&&street.distance<c.interaction_geometry.width/2,'district departure is not on its actual supported Source lane');
 return{direction:'already_departed',...structuredClone(p),street};
}
export function takenMergeSteps(s,id,waypoint,input,departed){
 // Only admittedDeparture's Taken proof enables the existing short feedback
 // policy. guard() still authenticates the current body/Scene after each call.
 return id&&departed?.direction==='already_departed'&&same(id,departed.id)
  &&same(id,s.player_vehicle.id)&&departed.epoch===s.physics.epoch
  ?parkedCruiseSteps(s,id,waypoint,input,6):1;
}
// Input admission uses the actual native WindowEvent state. The owned runner
// emits a bounded focus request for Main; Status must prove admission before Map/Open.
export async function districtMapAdmission(s,{call,guard,focusWindow,sleep=ms=>new Promise(r=>setTimeout(r,ms))}){
 guard(s);if(s.navigation_map?.available===true){assert(s.photo?.window_input?.focused===true,'available map lacks actual input focus');return{state:s,focus:null};}
 const input=s.photo?.window_input;
 const refused=reason=>{const error=new Error('ordinary district map setup unavailable: '+reason);error.classification='observer-window-input';error.obstruction={window:s.photo?.window_input,map:s.navigation_map?.available};return error;};
 if(!input||input.focused!==false||input.occluded||input.suspended||input.exit_requested||typeof focusWindow!=='function')throw refused('not an unfocused live owned window');
 let focus;try{focus=await focusWindow();}catch(error){throw refused(error.message);}
 const until=Date.now()+45000;while(Date.now()<until){
  await sleep(1000);s=await call({op:'status'});guard(s);
  if(s.navigation_map?.available===true){assert(s.photo?.window_input?.focused===true,'map admission did not observe actual window focus');return{state:s,focus};}
  if(s.photo?.window_input?.occluded||s.photo?.window_input?.suspended||s.photo?.window_input?.exit_requested)throw refused('owned window became unavailable');
 }
 throw refused('real OS focus/map admission did not arrive within bounded setup');
}
export async function prepareDepartureBody({call,step,valid,readySource},initial=null){
 let s=initial??await call({op:'status'});
 const id=structuredClone(s.player_vehicle.id),epoch=s.physics.epoch,money=s.progress.money;
 assert(s.physics.r2_requested,'original departure requires actual requested R2');
 // A fresh footprint can still be publishing after the original cold ready
 // reply. Reuse the carrier's Source/GPU wait before full movement validation.
 if(readySource)s=await readySource();
 for(let steps=0;;steps++){
  valid(s);assert(s.game.driving&&!s.game.paused&&!s.game.boarding.play&&same(s.player_vehicle.id,id)&&s.physics.epoch===epoch,'cold departure lost its actual seated Source owner');
  assert.equal(s.progress.money,money,'unrequested cold departure money mutation');
  const b=s.physics.r2?.owned_four_wheel,m=b?.readback?.motion;
  if(b){assert(same(b.id,id),'cold departure acquired a foreign body');
   if(s.physics.ready&&s.physics.r2_ready&&s.physics.r2.active&&!s.physics.held_source_prefix&&m?.owner===epoch&&m.sequence===s.physics.scene.steps&&m.wheel_count===4&&m.wheel_contact?.length===4&&m.wheel_contact.every(Boolean))return{state:s,steps};
  }
  assert(steps<120,'cold departure body/wheel support did not finish ordinary preparation');
  // The normal cold captures already supply these ordinary steps. The focused
  // branch must do so explicitly before reading the not-yet-created R2 body.
  s=await step({handbrake:true},1);
 }
}
export async function observeDistrict({call,step,shot,mark,valid,recordRoute,plan,departure,focusWindow,departureOnly=false,readySource}){
 let s=await call({op:'status'});const preparation=departureOnly?await prepareDepartureBody({call,step,valid,readySource},s):null;
 if(preparation)s=preparation.state;else valid(s);
 const id=structuredClone(s.player_vehicle.id),epoch=s.physics.epoch,body=structuredClone(s.physics.r2.owned_four_wheel.body_handle),home=point(s),money=s.progress.money;
 const receipt={profile:'native_actual_praha_district_out_and_back',complete:false,reference_metres:plan.reference_metres,input_tiles:plan.inputs,wall:plan.wall,home,goal:plan.goal,epoch,id,body,legs:[],egress:null,checkpoints:[],steps:0,batches_120:0,manual_batches:0,max_cpu:0,max_gpu:0,max_shapes:0,views:[],map_admissions:[],correctness_only:true,performance_qualified:false};
 if(preparation)receipt.cold_preparation_steps=preparation.steps;
 const began=Date.now(),visited=new Set(),departed=departure?admittedDeparture(s,departure,plan):null;
 function guard(v){valid(v);assert(v.game.driving&&!v.game.paused&&!v.game.boarding.play&&same(v.player_vehicle.id,id)&&v.physics.epoch===epoch,'district journey lost actual seated Source owner');assert.deepEqual(v.physics.r2.owned_four_wheel.body_handle,body,'controlled same-lease body changed');assert.equal(v.progress.money,money,'unrequested district journey money mutation');const bill=cacheBill(v);receipt.max_cpu=Math.max(receipt.max_cpu,bill.cpu);receipt.max_gpu=Math.max(receipt.max_gpu,bill.gpu+bill.external_gpu);receipt.max_shapes=Math.max(receipt.max_shapes,bill.shapes);assert(Date.now()-began<plan.wall_allowance_ms&&receipt.steps<=plan.max_steps,'finite actual-length district allowance exhausted');return bill;}
 async function advance(input={},count=1){s=await step(input,count);receipt.steps+=count;guard(s);return s;}
 async function brake(){for(let n=0;speed(s)>.1&&n<600;n++)await advance({handbrake:true});assert(speed(s)<.1,'ordinary district brake did not stop');}
 async function settle(label){await brake();let stable=0;for(let n=0;n<7200&&stable<3;n+=6){await advance({handbrake:true},6);stable=converged(s)?stable+1:0;}assert(stable===3,'required district packets did not converge while stopped');const bill=guard(s);receipt.checkpoints.push({label,point:point(s),sequence:s.physics.scene.steps,...bill});mark('district-'+label,s);}
 async function egress(){
  receipt.phase='initial-egress';const choice=districtEgress(s,plan),start=point(s);receipt.egress={...choice,start,steps:0};
  if(!choice.reverse&&!choice.merge?.poses)return;
  const h=s.game.car.h,goal=[start[0]-Math.cos(h)*choice.reverse,start[1]-Math.sin(h)*choice.reverse];let best=0,lastProgress=0;
  while(choice.reverse&&distance(point(s),goal)>.2){
   const clear=parkedEgress(s,{...s.game.car,id}),left=distance(point(s),goal);parkedReverseClearance(s,{...s.game.car,id},choice.proof,clear,left);
   if(receipt.egress.steps>=360||receipt.egress.steps-lastProgress>=120)throw obstructed(s,null,null,{phase:'initial-reverse',clearance:clear});
   const control=pursuit(s,1,start,[start,goal],{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:.8,turnSpeed:.8,arrival:.2,lookahead:3,reverse:true});
   assert(!control.reached);await advance(control.input,1);receipt.egress.steps++;
   const moved=distance(point(s),start);assert(moved<=choice.reverse+.5,'reverse left its actual bounded corridor');if(moved>best+.1){best=moved;lastProgress=receipt.egress.steps;}
  }
  await brake();receipt.egress.point=point(s);
  if(choice.merge?.poses){
   let phase=0,steps=0,best=Infinity,lastProgress=0;
   // The existing reverse stops within .2m and braking is real physics. Renew
   // the exact preview from that reached body instead of installing its ideal pose.
   const street=parkedStreet(plan.data,plan.index,{...s.game.car,id});assert.equal(street.edge,choice.street.edge,'parking maneuver left its authenticated Source street');
   const merge=districtMergePlan(s.game.car,street,parkedEgress(s,{...s.game.car,id}),0),preview=parkedManeuverClearance(s,{...s.game.car,id},merge.poses);
   if(!preview.ready)throw obstructed(s,null,null,{phase:'initial-merge-renewal',clearance:preview});
   const road=plan.edges.get(street.edge);assert(road&&road.width===street.width,'parking completion requires its authenticated same Source street');
   merge.owner={id,epoch,body,damage:s.game.car.damage,collisions:s.game.collisions,road:road.id,width:road.width};receipt.egress.executed_merge=merge;
   const allowance=Math.ceil(merge.metres/.8*60*2)+120;
   while(true){
    const control=districtMergeInput(s,merge,phase,road);phase=control.phase;if(control.reached){receipt.egress.source_lane=control.joined;break;}
    const c=s.game.car,near={x:c.x+Math.cos(c.h)*.25,y:c.y+Math.sin(c.h)*.25,h:c.h};
    const clear=parkedManeuverClearance(s,{...c,id},[{x:c.x,y:c.y,h:c.h},near]);
    if(!clear.ready)throw obstructed(s,null,null,{phase:'initial-merge',clearance:clear});
    assert(steps<allowance&&steps-lastProgress<180,'bounded ordinary previewed parking maneuver obstructed');
    await advance(control.input,1);steps++;
    const remaining=distance(point(s),[merge.end.x,merge.end.y]);if(remaining<best-.05){best=remaining;lastProgress=steps;}
   }
   await brake();assert(districtMergeJoined(s,merge,road),'ordinary brake left the complete current body outside its Source street');receipt.egress.merge_steps=steps;receipt.egress.merge_point=point(s);
   mark('district-original-previewed-departure',s);
  }
 }
 async function select(goal){const admission=await districtMapAdmission(s,{call,guard,focusWindow});s=admission.state;receipt.map_admissions.push({sequence:s.physics.scene.steps,focus:admission.focus});s=await call({op:'map',action:'open'});for(let n=0;n<12;n++){assert(!s.error,'ordinary district map unavailable');if(!s.navigation_map?.frame){await new Promise(r=>setTimeout(r,10));s=await call({op:'status'});continue;}const q=mapPixel(s.navigation_map.frame,goal);if(q.inside){s=await call({op:'map_pointer',x:q.pixel[0],y:q.pixel[1]});break;}s=await call({op:'map',action:'zoom_out'});}
  assert(s.navigation_map.active,'ordinary map selection unexpectedly closed');let ready=false;for(let n=0;n<400;n++){assert(!s.error,'map refused actual district selection');if(s.navigation_map.selected&&distance(s.navigation_map.selected.point,goal)<.01){ready=true;break;}await new Promise(r=>setTimeout(r,10));s=await call({op:'status'});}assert(ready,'actual map target metadata unavailable');const picked=structuredClone(s.navigation_map.selected.point);s=await call({op:'map',action:'confirm'});assert(!s.navigation_map.active&&distance(s.satnav.target.point,picked)<1e-9&&!s.satnav.target.job,'ordinary map did not commit the actual destination');guard(s);return picked;
 }
 async function leg(goal,label){receipt.phase=label+'-map';const requested=goal;goal=await select(goal);receipt.phase=label+'-route';for(let n=0;n<1200&&routeReadiness(s,goal)==='pending';n++){await advance({handbrake:true},6);s=await call({op:'status'});}assert.notEqual(routeReadiness(s,goal),'pending','actual route metadata did not converge');s=await call({op:'drive_route',x:goal[0],y:goal[1]});guard(s);const way=admittedWay(s,goal,plan,label),record=recordRoute(way),start=point(s),run={label,requested,goal,metres:way.length,edges:way.edges.map(e=>e.id),...record,steps:0,visited:[]};receipt.legs.push(run);let segment=1,best=-Infinity,stalled=0;const progressWindow={steps:0,station:0,best:0,contacts:0},laneStart=edgePosition(start,plan.edges.get(way.edges[0].id)).distance;receipt.phase=label+'-drive';
  while(distance(point(s),goal)>30){segment=nearestSegment(s,way,segment);const control=pursuit(s,segment,start,way.points,{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:label==='out'&&distance(point(s),start)<8?1.2:8,turnSpeed:label==='out'&&distance(point(s),start)<8?.8:2,arrival:3,earlyCornerBrake:true});if(control.reached&&segment<way.points.length-1){segment++;best=-Infinity;stalled=0;continue;}
   const aid=s.lane_assist,routeMatch=aid?.active&&aid.satnav_preference&&!aid.hold&&way.edges.some(e=>e.id===aid.edge?.id)&&s.satnav.revision===s.navigation.revision&&distance(s.satnav.target?.point??[Infinity,Infinity],goal)<1e-6;
   const merging=label==='out'&&distance(point(s),start)<8,useAssist=!merging&&routeMatch&&Math.abs(control.input?.steer??0)<.3,nearGoal=distance(point(s),goal)<70;
   const input=useAssist?{throttle:Math.max(-1,Math.min(1,((nearGoal?3:8)-speed(s))*.8)),run:true}:control.input??{handbrake:true};
   // A one-step ordinary Shift request acquires preference; it never becomes a
   // long batch until the reply authenticates the actual lane/body/support.
   if(!merging&&!routeMatch&&Math.abs(control.input?.steer??1)<.25&&!nearGoal){input.run=true;}
   const count=merging?takenMergeSteps(s,id,way.points[segment],input,departed):useAssist&&!nearGoal?assistedBatch(s,way,segment,plan,goal,input):parkedCruiseSteps(s,id,way.points[segment],{throttle:input.throttle,steer:input.steer??s.lane_assist?.output?.steer??0},6);
   const before=point(s);await advance(input,count);run.steps+=count;if(count===120)receipt.batches_120++;else receipt.manual_batches++;
   // The genuine surveyed wall is beside the north portal. Review it before
   // entering the vault, without leaving or moving the actual controlled car.
   const wallPoint=plan.wall.line.pts[0].slice(0,2);if(label==='out'&&!visited.has('retaining-wall')&&distance(point(s),wallPoint)<45&&s.game.car_support.level===0){visited.add('retaining-wall');await settle('portal-retaining-wall');const yaw=Math.atan2(wallPoint[1]-s.game.car.y,wallPoint[0]-s.game.car.x)-s.game.car.h;for(const view of['eye','overhead']){s=await shot('district-retaining-wall-'+view,view,view==='eye'?{aim:{yaw:Math.atan2(Math.sin(yaw),Math.cos(yaw)),pitch:0}}:{});guard(s);receipt.views.push({label,role:'retaining-wall',view,point:point(s),source:plan.wall});}s=await call({op:'view',view:'third'});guard(s);}
   const e=routeRole(s,way,segment,plan),role=e?.bridge?'bridge':e?.tunnel?'tunnel':null;
   if(role&&distance(point(s),before)<30){assert.equal(s.game.car_support.level,e.level,'actual physical bridge/tunnel support layer differs from Source');const stamp={edge:e.id,level:e.level,point:point(s),sequence:s.physics.scene.steps};if(!run.visited.some(v=>v.edge===e.id))run.visited.push(stamp);const viewKey=label+':'+role;if(!visited.has(viewKey)){visited.add(viewKey);await settle(label+'-'+role);for(const view of['eye','overhead']){s=await shot('district-'+label+'-'+role+'-'+view,view);guard(s);assert.equal(s.game.car_support.level,e.level);receipt.views.push({label,role,view,edge:e.id,point:point(s),level:e.level});}s=await call({op:'view',view:'third'});guard(s);}}
   const a=way.points[segment-1],b=way.points[segment],dx=b[0]-a[0],dy=b[1]-a[1],t=Math.max(0,Math.min(1,((s.game.car.x-a[0])*dx+(s.game.car.y-a[1])*dy)/(dx*dx+dy*dy))),progress=way.stations[segment-1]+t*(way.stations[segment]-way.stations[segment-1]);const blocked=districtProgress(progressWindow,s,progress,count,input,merging?Math.max(0,laneStart-edgePosition(point(s),plan.edges.get(way.edges[0].id)).distance):0);if(blocked)throw obstructed(s,way,segment,{phase:'drive-progress',window:blocked});if(progress>best+.25){best=progress;stalled=0;}else stalled+=count;if(stalled>=600)throw obstructed(s,way,segment);
  }
  assert(run.visited.some(v=>plan.edges.get(v.edge).bridge)&&run.visited.some(v=>plan.edges.get(v.edge).tunnel),'no actual physical bridge/tunnel traversal witness');await settle(label+'-arrival');
 }
 try{guard(s);await settle('start');if(departed)receipt.egress=departed;else await egress();
  if(departureOnly){await settle('original-departure');receipt.profile='native_actual_original_departure';receipt.departure_only=true;receipt.complete=true;receipt.phase='departure-complete';receipt.final_bill=cacheBill(s);return receipt;}
  await leg(plan.goal,'out');await leg(home,'back');assert(visited.has('retaining-wall'),'actual portal retaining-wall review was not reached');assert(distance(point(s),home)<=30,'district car did not return to its actual start');{const admission=await districtMapAdmission(s,{call,guard,focusWindow});s=admission.state;receipt.map_admissions.push({sequence:s.physics.scene.steps,focus:admission.focus});}await call({op:'map',action:'open'});s=await call({op:'map',action:'stop'});guard(s);receipt.complete=true;receipt.phase='complete';receipt.final_bill=cacheBill(s);return receipt;}catch(error){receipt.failure={phase:receipt.phase,point:point(s),sequence:s.physics?.scene?.steps,classification:error.classification??'scenario-or-game-assertion',obstruction:error.obstruction,error:error.message};error.district=receipt;throw error;}
}
export function selfTest(){
 const hatch={x:0,y:0,h:0,interaction_geometry:{length:3.9,width:1.75},physical_spec:{radius:5.28},axles:{front:1.15,rear:-1.27}},street={point:[0,3.563],width:3.75},merge=districtMergePlan(hatch,street,{front:null},0);
 assert.equal(merge.lateral,street.point[1],'departure must join the actual mapped street, not its far side');
 let heading=0,arcPoses=0;for(const p of merge.poses){if(arcPoses&&p.h<=heading+1e-10)break;heading=p.h;if(p.h===0)continue;arcPoses++;
  const rear=[p.x+merge.rear*Math.cos(p.h),p.y+merge.rear*Math.sin(p.h)];
  assert(Math.abs(Math.hypot(rear[0]-merge.rear,rear[1]-merge.radius)-merge.radius)<1e-8,'preview must rotate the actual body origin around its rolling rear axle');
 }
 assert(arcPoses>8,'actual first rolling arc was checked');
 for(let n=1;n<merge.poses.length;n++)assert(distance([merge.poses[n-1].x,merge.poses[n-1].y],[merge.poses[n].x,merge.poses[n].y])<=.25+1e-8,'body-origin sweep must retain quarter-metre samples');
 assert.equal(merge.end.y,street.point[1]);assert.throws(()=>districtMergePlan({...hatch,axles:{front:1.15,rear:0}},street,{front:null},0),/wheel stations/);
 assert.equal(districtMergeInput({game:{car:{...hatch,vx:0,vy:0}}},merge,0).input.steer,1);
 assert.equal(sourceGpuProfile({source_gpu_profile_bytes:1073741824}).bytes,1073741824);
 assert.equal(sourceGpuProfile({source_gpu_profile:'native_1024mib',source_gpu_profile_bytes:1073741824}).bytes,1073741824);
 assert.equal(sourceGpuProfile({source_gpu_profile:'native_full_city_1280mib',source_gpu_profile_bytes:1342177280}).bytes,1342177280);
 for(const a of[{source_gpu_profile_bytes:1342177280},{source_gpu_profile:'native_full_city_1280mib',source_gpu_profile_bytes:1073741824},{source_gpu_profile:'native_1024mib',source_gpu_profile_bytes:1342177280},{source_gpu_profile_bytes:1342177281}])assert.throws(()=>sourceGpuProfile(a),/unknown actual Native GPU/);

 const frame={centre:[10,20],half_height:300,width:960,height:640,dpr:1},goal=[60,80],q=mapPixel(frame,goal);assert(q.inside);const metres=600/470;assert(Math.abs(10+(q.pixel[0]-480)*metres-goal[0])<1e-9);assert(Math.abs(20-(q.pixel[1]-385)*metres-goal[1])<1e-9);assert(!mapPixel(frame,[5000,5000]).inside);assert.throws(()=>mapPixel({...frame,half_height:0},goal));
 const id={slot:4,generation:1},readback={owner:7,sequence:9,wheel_contact:[true,true,true,true],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,2,0,1]]};
 const s={game:{driving:true,paused:false,boarding:{play:null},car:{x:0,y:0,h:0,vx:4,vy:0},car_support:{level:0}},player_vehicle:{id,key:11},navigation:{revision:3},satnav:{revision:3,hold:null,reached:true,target:{point:[200,0]}},lane_assist:{active:true,satnav_preference:true,hold:null,body:11,edge:{id:'ordinary'},output:{steer:0},controls:{filtered:{run:true}}},physics:{epoch:7,scene:{steps:9},ready:true,r2_ready:true,held_source_prefix:false,io:{cpu_admission:{required_render_gpu:{ready:true,current_packets_ready:true,scene_cpu_pending:false,unknown_packets:0}}},r2:{local_envelope:{road_peers:1024,global_city_union:'required_open'},owned_four_wheel:{id,readback:{model:readback.model,motion:readback}},nearby_four_wheel:[],ridden_bikes:[],contacts:[]}},parking:{live:{nearby:[]}},streaming:{required_missing:0}};
 const way={points:[[0,0],[200,0]],levels:[0,0],edges:[{id:'ordinary'}]},plan={edges:new Map([['ordinary',{pts:[[0,0],[200,0]],width:6}]])},input={throttle:.4,run:true};
 assert.equal(assistedBatch(s,way,1,plan,[200,0],input),120);
 for(const change of[s=>s.parking.live.nearby=Array(16).fill({x:1000,y:1000}),s=>s.lane_assist.satnav_preference=false,s=>s.navigation.revision++,s=>s.physics.r2.owned_four_wheel.readback.motion.sequence--,s=>s.physics.ready=false,s=>s.physics.r2.nearby_four_wheel.push({id:{slot:5,generation:1},readback:{...readback,model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[12,2,0,1]]}}),s=>s.crowd={state:{poses:[{x:12,y:0}]}},s=>s.physics.r2_external_people={officers:{ids:[{slot:8,generation:1}]}}]){const bad=structuredClone(s);change(bad);assert.equal(assistedBatch(bad,way,1,plan,[200,0],input),6,'uncertified long hold must reuse ordinary short feedback');}
 const turn=structuredClone(s);turn.lane_assist.output.steer=.7;assert.equal(assistedBatch(turn,way,1,plan,[200,0],input),1);
 const departed={direction:'already_departed',id,epoch:7},mergeInput={throttle:.4,steer:0};
 assert.equal(takenMergeSteps(s,id,[20,0],mergeInput,departed),6);
 assert.equal(takenMergeSteps(s,id,[20,0],mergeInput,null),1,'Original/unproven merge retains per-tick control');
 for(const change of [p=>p.epoch++,p=>p.id={slot:4,generation:2}]){const bad=structuredClone(departed);change(bad);assert.equal(takenMergeSteps(s,id,[20,0],mergeInput,bad),1);}
 const touching=structuredClone(s);touching.physics.r2.contacts=[{source:id}];assert.equal(takenMergeSteps(touching,id,[20,0],mergeInput,departed),1);
 assert.equal(takenMergeSteps(s,id,[20,0],{...mergeInput,steer:.3},departed),1);
 assert.equal(takenMergeSteps(s,id,[3,0],mergeInput,departed),1);
 for(const steer of [-1,-.3,0,.3,1])for(const point of [[1,0],[4,0],[20,0]]){const n=takenMergeSteps(s,id,point,{...mergeInput,steer},departed);assert(Number.isInteger(n)&&n>=1&&n<=6);}
 const bore={id:'bore',tunnel:true,level:-1,width:6,pts:[[-20,0],[20,0]]},tunnelWay={...way,levels:[-1,-1],edges:[{id:'bore'}]},borePlan={edges:new Map([['bore',bore]])},inside=structuredClone(s);inside.game.car_support.level=-1;inside.lane_assist.active=false;assert.equal(routeRole(inside,tunnelWay,1,borePlan),bore,'manual control must retain actual physical tunnel witness');assert.throws(()=>routeRole(s,tunnelWay,1,borePlan),/support layer/);inside.physics.r2.owned_four_wheel.readback.motion.sequence--;assert.throws(()=>routeRole(inside,tunnelWay,1,borePlan),/readback/);
}
