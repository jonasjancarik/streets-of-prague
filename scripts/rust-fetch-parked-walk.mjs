// Normal slow walking around the SAME actual parked body, not a graph rewrite.
// Core start_access proves static World access; it does not remove a live car.
import assert from 'node:assert/strict';
import {usableWalk} from './rust-courier-walk.mjs';
import {originalHatch,routeSummary} from './rust-courier-route.mjs';
const finite=x=>typeof x==='number'&&Number.isFinite(x);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const apart=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
function local(c,p){const dx=p[0]-c.x,dy=p[1]-c.y;return[dx*Math.cos(c.h)+dy*Math.sin(c.h),-dx*Math.sin(c.h)+dy*Math.cos(c.h)];}
function world(c,p){return[c.x+Math.cos(c.h)*p[0]-Math.sin(c.h)*p[1],c.y+Math.sin(c.h)*p[0]+Math.cos(c.h)*p[1]];}
function pointSegment(p,a,b){const dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy,t=den?Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/den)):0;return Math.hypot(p[0]-a[0]-dx*t,p[1]-a[1]-dy*t);}
const cross=(a,b,c)=>(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
function segmentDistance(a,b,c,d){
  if(cross(a,b,c)*cross(a,b,d)<0&&cross(c,d,a)*cross(c,d,b)<0)return 0;
  return Math.min(pointSegment(a,c,d),pointSegment(b,c,d),pointSegment(c,a,b),pointSegment(d,a,b));
}
function shape(c){const g=c.interaction_geometry;assert(c.class==='hatch'&&[c.x,c.y,c.h,g?.length,g?.width].every(finite));assert(g.length>g.width&&g.length<=8&&g.width>0&&g.width<=3);
  // Exact shared Core body_contact::Car::collision_radius + Source player
  // radius in native_person_contacts. The extra .25 is external driver space,
  // never a relaxed/expanded runtime collision or task threshold.
  const bodyRadius=g.width/2+.02;return{end:g.length/2-bodyRadius,radius:bodyRadius+.35,front:g.length/2+.35+.25,side:bodyRadius+.35+.25};
}
export function clearance(c,a,b){const s=shape(c);return segmentDistance(local(c,a),local(c,b),[-s.end,0],[s.end,0])-s.radius;}
export function detours(c,from,to){
  assert([from,to].every(p=>p?.length===2&&p.every(finite)));assert(apart(from,to)<=30,'actual first connector exceeds Source search window');
  if(clearance(c,from,to)>=.1)return[];
  const s=shape(c),a=local(c,from),b=local(c,to),sideA=Math.sign(a[1])||Math.sign(b[1])||1,sideB=Math.sign(b[1])||sideA;
  return[-1,1].map(sign=>{
    const points=[[sign*s.front,sideA*s.side],[sign*s.front,sideB*s.side]].filter((p,i,all)=>!i||apart(p,all[i-1])>1e-8).map(p=>world(c,p));points.push(to);
    const joined=[from,...points],gaps=points.map((p,i)=>clearance(c,joined[i],p)),length=points.reduce((n,p,i)=>n+apart(joined[i],p),0);
    return{end:sign===-1?'rear':'front',points,clearances:gaps,length};
  }).filter(p=>p.length<=20&&p.clearances.every(d=>d>=.1)).sort((a,b)=>a.length-b.length);
}
export function qualifyMarkExcursion(s,way){
  const car=s.game.car;
  // The actual Source goal may lie inside25m. Visit the real graph excursion;
  // never replace it with a direct endpoint approach or a guessed away point.
  assert(way.points.some(p=>apart([car.x,car.y],p)-.2>25),
    'authenticated walking way has no>25m actual-car excursion after its existing.2m waypoint tolerance');
}
export async function leaveParkedConnector({call,step,mark,recordWalkRoute},{goal,guard}){
  await call({op:'view',view:'eye'});let s=await call({op:'status'});guard(s);
  const body=originalHatch(s,{occupied:false}),car=structuredClone(s.game.car),from=[s.game.walker.x,s.game.walker.y],clock=s.progress.clock;
  assert(!s.game.driving&&!s.game.boarding.play);s=await call({op:'walk_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);
  const stored=recordWalkRoute(s.walk_route),way=usableWalk(s,goal,4),first=way.points[0],gap=clearance(car,from,first);
  const summary={performed:false,body,car:{x:car.x,y:car.y,h:car.h,geometry:car.interaction_geometry},from,first,clearance:gap,
    static_way:{...routeSummary(way),...stored},candidates:[],selected:null,steps:0,surface_queries:0,rows:[],contact_records:[]};
  if(gap>=.1)return summary;
  const level=s.game.walker_support.level;assert(Number.isInteger(level),'actual parked foot level absent');
  let selected;const until=Date.now()+60000;
  try{
    // Both alternatives come only from the actual body geometry. Every short
    // segment gets bounded real World/footprint samples before any movement.
    for(const candidate of detours(car,from,first)){
      let a=from,refusal=null;
      for(const b of candidate.points){const n=Math.max(1,Math.ceil(apart(a,b)/.2));
        for(let i=0;i<=n&&!refusal;i++){
          const at=[a[0]+(b[0]-a[0])*i/n,a[1]+(b[1]-a[1])*i/n];
          for(const [dx,dy] of [[0,0],[.35,0],[-.35,0],[0,.35],[0,-.35]]){
            assert(Date.now()<until&&summary.surface_queries<2400,'bounded parked-detour surface preflight exhausted');summary.surface_queries++;
            const p=await call({op:'surface',x:at[0]+dx,y:at[1]+dy,level});
            if(!(p.ready&&p.level===level&&p.cell===0&&finite(p.height))){refusal={point:[at[0]+dx,at[1]+dy],surface:p};break;}
          }
        }
        if(refusal)break;a=b;
      }
      summary.candidates.push({...candidate,refusal});if(!refusal){selected=candidate;break;}
    }
    assert(selected,'no real supported ordinary perimeter around parked Hatch');summary.selected=selected;summary.performed=true;
    s=await call({op:'status'});
    const live=()=>{guard(s);assert.equal(originalHatch(s,{occupied:false}),body);
      assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused&&s.game.walker.down<=0&&s.game.walker.flight==null&&s.game.walker.perch<.05,'perimeter lost ordinary grounded walking');
      assert(apart([s.game.car.x,s.game.car.y],[car.x,car.y])<.2&&Math.abs(wrap(s.game.car.h-car.h))<.1&&Math.hypot(s.game.car.vx,s.game.car.vy)<.25,'real parked body moved; no stale detour');
      assert.equal(s.crowd?.person_contacts?.fault,null);
    };
    for(let index=0;index<selected.points.length;index++){
      const target=selected.points[index];let best=Infinity,stalled=0;
      while(apart([s.game.walker.x,s.game.walker.y],target)>.12){
        live();assert(Date.now()<until&&summary.steps<1200,'bounded ordinary parked detour exhausted');
        const w=s.game.walker,d=apart([w.x,w.y],target);await call({op:'orbit',yaw:wrap(Math.atan2(target[1]-w.y,target[0]-w.x)-w.h),pitch:0});
        const input={throttle:Math.min(.4,d*1.5/3.6)},before=[w.x,w.y];s=await step(input,1);summary.steps++;
        const mutations=s.crowd.person_contacts.mutation_records??[];
        if(summary.rows.length<96&&(summary.steps%15===0||mutations.length))summary.rows.push({step:summary.steps,index,input,before,after:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock,distance:d});
        for(const m of mutations)if(summary.contact_records.length<32)summary.contact_records.push(m);
        if(d<best-.02){best=d;stalled=0;}else stalled++;assert(stalled<180,'actual perimeter is obstructed; retain live contact witness');
      }
    }
    live();summary.finish=[s.game.walker.x,s.game.walker.y];summary.finish_clock=s.progress.clock;
    // Caller obtains a NEW Core route from this actual reached point to the
    // exact unchanged Source goal; the old static connector is not replayed.
    return summary;
  }finally{mark('fetch-real-parked-connector-detour',{...s,courier_walk:summary});}
}
export function selfTest(){
  // Actual failed1796155699740 connector, body and authenticated excursion.
  const c={class:'hatch',x:-3646.161570646439,y:2417.107074307958,h:.10159394388431973,interaction_geometry:{length:3.9,width:1.75}},
    from=[-3646.5821451110746,2418.4965845837514],first=[-3646.415078852249,2411.8852429997273];
  assert(clearance(c,from,first)<0,'failed connector must cross the actual Source capsule');
  const options=detours(c,from,first);assert.equal(options.length,2);assert(options.every(p=>p.clearances.every(g=>g>=.1)&&p.length<20));
  assert.deepEqual(options[0].points.at(-1),first,'ordinary detour must join real Core point, never replace Source goal');
  const corner=[-3620.9,2412.53],goal=[-3624.3496023556204,2423.148359469361];
  assert(apart([c.x,c.y],corner)-.2>25,'existing walking waypoint tolerance must retain genuine>25 excursion');
  assert(apart([c.x,c.y],goal)<25,'do not replace excursion with a direct endpoint approach');
  qualifyMarkExcursion({game:{car:c}},{points:[first,corner,goal]});
  assert.throws(()=>qualifyMarkExcursion({game:{car:c}},{points:[first,goal]}),'a direct endpoint-only route must still refuse');
  assert.equal(detours(c,world(c,[-3,3]),world(c,[3,3])).length,0,'clear actual connector needs no detour');
  assert.throws(()=>detours(c,from,[from[0]+31,from[1]]));
}
