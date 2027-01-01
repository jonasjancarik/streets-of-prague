// Read-only driver aid for the scripted road test. Project nearby traffic
// onto the actual centreline, including curves. Uses the same W/S and
// space-bar brake inputs as a driver. It cannot change a traffic pose.
// Cycles and motorcycles have their own presentation array. Include
// moving and stopped riders. Parked racks are not part of this stream.
export function liveDrivers(traffic,motion){
  const road=[...traffic.poses,...(traffic.cycle_poses??[])];
  // A city car in contact with an AI tram can leave the traffic list
  // while the loose body and its driver are still on the tracks.
  for(const car of motion?.poses??[]){
    if(!car.loose||!car.id)continue;
    const at=road.findIndex(p=>p.id.slot===car.id.slot&&p.id.generation===car.id.generation);
    if(at<0)road.push(car);
    else road[at]=car;
  }
  return road;
}

// Follow the same vehicle through a long queue, even after it has left
// the swept path or moved from controlled traffic to the loose roster.
// A reused slot is a different vehicle. Missing data cannot prove a tow.
export function queueDrivers(r,drivers,observed,people=[]){
  return observed.map(({id,gen})=>{
    const car=drivers.find(c=>c.id?.slot===id && c.id.generation===gen);
    if(!car)return {id,gen,missing:true};
    const {x,y,h,vx,vy,braking,broken,loose,seated_after_crash,transform}=car;
    const key=gen*2**32+id+3;
    const shoving=Number.isSafeInteger(key)?r.actors.filter(a=>
      a.shove?.slice(0,a.shove_count).includes(key)).map(a=>a.id):undefined;
    // A bus can be waiting for a walker outside the tram's own
    // corridor. Keep the nearby observations separate from the
    // decision about whether the tram may proceed.
    const walkers=[];
    if(Number.isFinite(h)){
      const c=Math.cos(h),s=Math.sin(h);
      for(const p of people){
        const dx=p.x-x,dy=p.y-y,along=c*dx+s*dy;
        if(along>=0 && along<=15 && Math.abs(c*dy-s*dx)<=3){
          const {id,x,y,height,level,state,held}=p;
          walkers.push({id,x,y,height,level,state,held});
        }
      }
    }
    return {id,gen,kind:car.class??car.kind,x,y,h,vx,vy,braking,broken,loose,
      height:car.height,level:car.level,body_z:transform?.origin?.[2],
      seated_after_crash,up:transform?.axes?.[2],shoving,...(walkers.length?{walkers}:{})};
  });
}

// The full physics reply is periodic. Keep its roadside objects only
// when a vehicle is in the way, without requesting extra game steps.
// Engine centres use [east, up, -north]. Tree roots use positive north.
export function queueObjects(physics,drivers,seen){
  if(!physics?.traffic_sign_posts || !seen.length)return;
  const near=drivers.filter(c=>seen.some(s=>s.id===c.id?.slot && s.gen===c.id.generation));
  if(!near.length)return;
  const objects=[];
  for(const kind of ['benches','boards','lamp_posts','traffic_sign_posts','wire_poles','trunks']){
    for(const item of physics[kind]?.active??[]){
      const pt=kind==='trunks'?item.root:item.centre;
      if(!pt?.every(Number.isFinite) || pt.length!==3)continue;
      const [x,z,n]=pt,y=kind==='trunks'?n:-n;
      if(!near.some(c=>(x-c.x)**2+(y-c.y)**2<=10**2))continue;
      objects.push({kind,x,y,z,detached:item.detached,part:item.source?.part??item.ordinal});
    }
  }
  return objects;
}

function centreline(pts){
  let length=0;
  const segments=[];
  for(let i=1;i<pts.length;i++){
    const [x,y]=pts[i-1],[u,v]=pts[i];
    const d=Math.hypot(u-x,v-y);
    if(!d)continue;
    segments.push({start:length,x,y,fx:(u-x)/d,fy:(v-y)/d,d});
    length+=d;
  }
  return segments;
}

// Reconstruct the stopped AI car's first clearance probe on its own
// route (also on curves and across chainage zero). Candidates are a
// diagnostic sample, never a signal or a brake input. A red light,
// a berth or a crossing reservation can also hold the tram.
export function stationaryProbes(s,network,origin,driver=null){
  const r=s.trams.runtime;
  const rows=[];
  for(const a of r.actors){
    const {x,y}=a.parts[1];
    if(a.id===driver||a.speed!==0||a.dwell>0||(x-origin.x)**2+(y-origin.y)**2>110**2)continue;
    const line=network[a.line];
    if(!line||line.ref!==r.lines[a.line]?.ref)continue;
    const segments=centreline(line.pts);
    const end=segments.at(-1);
    if(!end)continue;
    const at=(a.station+15.55+1)%(end.start+end.d);
    const l=segments.find(p=>p.start+p.d>=at);
    const u=l.x+(at-l.start)*l.fx,v=l.y+(at-l.start)*l.fy;
    const people=[];
    for(const p of s.crowd?.state?.poses??[]){
      const d=Math.hypot(p.x-u,p.y-v);
      if(d<1.70)people.push({id:p.id,state:p.state,held:p.held,level:p.level,x:p.x,y:p.y,d});
    }
    const {id,station,wait_for,blocker,for_player,hold}=a;
    const detached=[];
    for(const car of s.motion?.poses??[]){
      if(!car.loose||!car.id||Math.hypot(car.x-u,car.y-v)>5)continue;
      const {id,x,y,h,vx,vy,height}=car;
      const key=id.generation*2**32+id.slot+3;
      const pushed=Number.isSafeInteger(key)&&!!a.shove?.slice(0,a.shove_count).includes(key);
      detached.push({id,x,y,h,vx,vy,height,pushed});
    }
    rows.push({id,ref:line.ref,station,wait_for,blocker,for_player,hold,probe:[u,v],people,detached});
  }
  return rows;
}

// Walk the swept centreline and test the three articulated sections of
// each nearby tram. Use the same clearances as the actual rail controller.
// wait_for alone only changes after that controller has sampled a gap.
export function railLookout(pts){
  const sections=centreline(pts);
  return (front,car,fleet,grade=0,wet=0,mass=48000)=>{
    const centre=car.parts[1],bodies=[];
    for(const v of fleet){
      if(v.id===car.id || (v.parts[1].x-centre.x)**2+(v.parts[1].y-centre.y)**2>181**2)continue;
      for(const {x,y,angle} of v.parts)bodies.push({id:v.id,x,y,c:Math.cos(angle),s:Math.sin(angle)});
    }
    if(!bodies.length)return null;
    const service=Math.max(.48,Math.min(68000/mass,9.81*(.20-.10*wet))+9.81*grade-.12);
    const speed=car.speed;
    let i=0;
    for(let d=1;d<=142;d++){
      const at=front+d;
      while(i<sections.length && sections[i].start+sections[i].d<at)i++;
      if(i===sections.length)break;
      const p=sections[i];
      const x=p.x+(at-p.start)*p.fx,y=p.y+(at-p.start)*p.fy;
      for(const b of bodies){
        const dx=x-b.x,dy=y-b.y;
        const along=dx*b.c+dy*b.s;
        const width=Math.abs(p.fy*b.c-p.fx*b.s)>.27?2.62:1.5;
        if((dx*b.s-dy*b.c)**2+Math.max(0,Math.abs(along)-5.1)**2>width**2)continue;
        const room=Math.max(0,d-3.5-.72*speed);
        const limit=Math.sqrt(2*Math.min(1,service)*room);
        const emergency=speed>1.3 && d<2+.3*speed+speed*speed/(2*(service+.25));
        return {id:b.id,gap:d,limit,emergency};
      }
    }
    return null;
  };
}

// Classes from vehicle_profiles.rs with height at most 2.30 m and
// half-diagonal under 3.13 m. An upright car can gain another 10 cm
// from roll and pitch. Keep the 4.3 m bound for other road users.
const lightRoad=new Set(['hatch','sedan','suv','van','coupe','estate','mini',
  'mpv','smallvan','classic','taxi','pickup','police']);
function roadRoof(vehicle){
  if(!(vehicle.level<0 && vehicle.loose===false && lightRoad.has(vehicle.class)))return 4.3;
  const {axes,origin}=vehicle.transform??{};
  if(!(axes?.[2]?.[2]>.9995 && axes[2][2]<=1.00001 &&
    Math.hypot(origin?.[0]-vehicle.x,origin?.[1]-vehicle.y)<.02))return 4.3;
  return 2.45;
}

// The crossing at Slánská is under a road. Bound the height interval
// from the actual leading section, including the distance from its
// centre to the cab, one physics tick of lag, the 14% survey threshold
// and 45 cm of suspension and pitch margin. Keep the ordinary response
// for loose bodies, uncertain heights and distant approaches.
function clearDeck(vehicle,lead,ahead,speed){
  if(!lead || vehicle.loose || ahead>24)return false;
  const box=lead.primitive?.Box;
  const rail=lead.matrix?.[3]?.[1],road=vehicle.height,pose=vehicle.transform?.origin?.[2];
  if(!Number.isFinite(rail) || !Number.isFinite(road) || !Number.isFinite(pose) ||
     !Number.isFinite(box?.half?.[0]) || !Number.isFinite(box.half[1]) || !Number.isFinite(box.offset?.[1]))return false;
  const margin=.45+.14*(ahead+box.half[0]+Math.abs(speed)/60);
  const roof=box.offset[1]+box.half[1];
  return Math.min(road,pose)-rail>roof+margin || rail-Math.max(road,pose)>roadRoof(vehicle)+margin;
}

// Don't put the middle section across the entry when the exit of a
// two-way road crossing is queued. Use only visible poses on our deck.
// Remember both approaches while the first lane clears. Time is the
// game clock, independent of how fast the diagnostic client polls.
function keepClear(front,clock,crossing,last){
  let hold=last;
  if(hold && (front>hold.entry+2 || clock<hold.seen))hold=null;
  if(!hold){
    let best=Infinity;
    for(const a of crossing)for(const b of crossing){
      if(a.side===b.side || a.ahead<4 || a.ahead>=best ||
         b.ahead<a.ahead+3 || b.ahead>a.ahead+19)continue;
      best=a.ahead;
      hold={entry:front+best,exit:front+b.ahead,seen:clock};
    }
  }
  if(!hold)return null;
  if(crossing.some(c=>front+c.ahead>=hold.entry-6 && front+c.ahead<=hold.exit+6)){
    return {...hold,seen:clock};
  }
  return clock-hold.seen<1.6 ? hold : null;
}

// Maximum length and width over the compact bodies in vehicle_profiles.rs.
// Keep the usual estimate at speed. At a standstill the 4.7 m proxy can
// extend across the track even when the real car has stopped clear.
const compact=new Map([['hatch',[3.90,1.75]],['mini',[3.60,1.65]],['classic',[4.10,1.60]]]);
function roomBesideCar(c,lead,p,along,parallel,sin,nearest,previous){
  const body=compact.get(c.class),tram=lead?.primitive?.Box?.half;
  if(!body || !tram || !c.loose || !c.braking || !(c.transform?.axes?.[2]?.[2]>.9995) ||
    !(Math.hypot(c.vx,c.vy)<.01 && Math.abs(c.angular_velocity)<.002))return false;
  // Both bogies must stay on the same straight whenever the bodies
  // can overlap. Use the actual section and car diagonals, not the
  // distance to the cab. The section bogies are 1.6 m in from its ends.
  const span=Math.hypot(tram[0],tram[2])+tram[0]-1.6+Math.hypot(...body)/2+.2;
  if(!(Math.min(along,p.d-along)>span))return false;
  const edge=tram[2]+(body[1]*Math.abs(parallel)+body[0]*sin)/2;
  return nearest>=edge+.20 && previous.some(a=>a.id===c.id.slot && a.gen===c.id.generation &&
    a.braking && Math.hypot(a.forward,a.across)<.01 && Math.abs(a.yaw)<.002);
}

// Use the full box from tyre contact plane to roof for two rigid
// lorry profiles from vehicle_heavy_profiles.rs. A braked refuse
// vehicle is two metres shorter than the moving heavy proxy. A fallen
// lorry can also present less width if its roof faces away.
const rigidLorries=new Map([['truck',[8,2.5,3.6]],['garbage',[9.6,2.5,3.3]]]);
function restingLorry(c,junction,previous){
  const {origin,axes}=c.transform??{};
  const up=axes?.[2]?.[2];
  const waiting=c.loose===false && c.broken===0 && up>.9995;
  const tipped=c.loose===true && Math.abs(up)<.1;
  if(!Array.isArray(junction?.actors) || !Number.isFinite(junction.clock) || !rigidLorries.has(c.class) ||
    !(waiting || tipped) || !c.braking || !(Math.hypot(c.vx,c.vy)<.005 && Math.abs(c.angular_velocity)<.001) ||
    !(origin?.length===3 && axes?.length===3) ||
    !(Math.hypot(origin[0]-c.x,origin[1]-c.y)<.02))return;
  const key=c.id.generation*2**32+c.id.slot+3;
  if(!Number.isSafeInteger(key) ||
    junction.actors.some(a=>a.shove?.slice(0,a.shove_count).includes(key)))return;
  // A small yaw rate alone does not rule out a body which is still rolling.
  if(!axes.every((a,i)=>a?.length===3 && Math.abs(Math.hypot(...a)-1)<1e-4 &&
    axes.slice(0,i).every(b=>Math.abs(a[0]*b[0]+a[1]*b[1]+a[2]*b[2])<1e-4)))return;
  const pose=[...origin,...axes.flat()];
  if(!pose.every(Number.isFinite))return;
  const old=previous.find(a=>a.id===c.id.slot && a.gen===c.id.generation && a.kind===c.class)?.rest;
  const stable=old && pose.every((v,i)=>Math.abs(v-old.pose[i])<(i<3 ? .01 : .001));
  return stable ? old : {since:junction.clock,pose};
}

function roomByLorry(c,p,left,station,segments,lead){
  const box=lead?.primitive?.Box;
  if(!(box?.half?.[0]===5.1 && box.half[2]===1.25 && box.offset?.[0]===0 && box.offset[2]===0))return false;
  const [length,width,height]=rigidLorries.get(c.class);
  const [x,y,z]=c.transform.axes;
  const across=a=>Math.sign(left)*(p.fx*a[1]-p.fy*a[0]);
  const gap=Math.abs(left)-Math.abs(across(x))*length/2-Math.abs(across(y))*width/2+
    Math.min(0,across(z)*height)-box.half[2];
  // Bound pitch by the section diagonal. Its centre is the midpoint
  // of the two bogies. Both bogies and the chord heading stay inside
  // the lateral and angular bounds of the track segments they span.
  const extent=Math.hypot(box.half[0],box.half[1]+Math.abs(box.offset[1]));
  const span=(Math.hypot(length/2,width/2,height)+Math.hypot(extent,box.half[2])+.3)/.99+3.5;
  if(!(gap>.25 && station>span && segments.at(-1).start+segments.at(-1).d>station+span))return false;
  let toward=0,turn=0;
  for(const s of segments){
    if(s.start+s.d<station-span || s.start>station+span)continue;
    if(s.fx*p.fx+s.fy*p.fy<.99)return false;
    const change=across([s.fx,s.fy]);
    const lateral=across([s.x-p.x,s.y-p.y]);
    turn=Math.max(turn,Math.abs(change));
    toward=Math.max(toward,lateral+change*Math.max(0,station-span-s.start),
      lateral+change*Math.min(s.d,station+span-s.start));
  }
  return gap-toward-turn*extent>=.25;
}

// A bus making a tight U-turn can leave the track, face away and
// enter it a second time before our cab has passed. Integrate the
// measured centre velocity and yaw through at most half a turn.
// Only tighten the approach. Every observation starts a new forecast.
function turningGap(car,p,ahead,left,forward,across,parallel){
  const yaw=car.angular_velocity??0;
  if(Math.abs(yaw)<.24 || Math.hypot(forward,across)<1)return Infinity;
  const lateral=Math.sin(car.h)*p.fx-Math.cos(car.h)*p.fy;
  const end=Math.min(5.5,Math.PI/Math.abs(yaw));
  let nearest=Infinity;
  for(let i=1;i<=22;i++){
    const angle=yaw*end*i/22,cos=Math.cos(angle),sin=Math.sin(angle);
    const y=left+(forward*(1-cos)+across*sin)/yaw;
    const c=Math.abs(parallel*cos-lateral*sin),s=Math.abs(lateral*cos+parallel*sin);
    // Include the corner, lane width and travel between samples.
    if(Math.abs(y)>1.25+1.30*c+6*s+.7)continue;
    const x=ahead+(forward*sin+across*(cos-1))/yaw;
    nearest=Math.min(nearest,x-6*c-1.30*s);
  }
  return nearest;
}

// Preserve the driver's minimum estimates for small bodies. Include
// larger profiles from vehicle_profiles.rs and vehicle_heavy_profiles.rs.
const largeBodies=new Map([
  ['pickup',[2.95,1.015]],['van',[2.6,1]],['coupe',[2.24,.97]],
  ['bus',[6,1.275]],['artic',[8.25,1.275]],
]);

// On a curve even the correct projected width at the nearest rail
// segment can miss the overhang. Follow a 15T section as in place_on:
// centre and direction from its two bogies, 3.5 m either side. Each
// following section takes this same path. Test both pairs of axes
// against the stopped vehicle. This check can only add a restriction.
function onBend(c,nose,half,station,front,segments){
  const reach=7+Math.hypot(nose,half);
  const from=Math.max(3.5,front-5.1,station-reach);
  const to=Math.min(station+reach,segments.at(-1).start+segments.at(-1).d-3.5);
  if(from>to)return false;
  const i=segments.findIndex(p=>p.start+p.d>=from-3.5);
  if(i<0 || segments[i].start+segments[i].d>=to+3.5)return false;
  const x=Math.cos(c.h),y=Math.sin(c.h);
  let a=i,b=i;
  // At 10 cm intervals a bogie moves at most 5 cm to its nearest
  // sample. Include the change in angle and leave room for observation.
  const pad=.22;
  for(let s=from;s<to+.1;s+=.1){
    const l=Math.min(s,to)-3.5,r=l+7;
    while(a+1<segments.length && segments[a+1].start<l)a++;
    while(b+1<segments.length && segments[b+1].start<r)b++;
    const p=segments[a],q=segments[b];
    const ax=p.x+(l-p.start)*p.fx,ay=p.y+(l-p.start)*p.fy;
    const bx=q.x+(r-q.start)*q.fx,by=q.y+(r-q.start)*q.fy;
    const dx=c.x-(ax+bx)/2,dy=c.y-(ay+by)/2;
    const d=Math.hypot(bx-ax,by-ay);
    if(d<5)return true;
    const fx=(bx-ax)/d,fy=(by-ay)/d;
    const cos=Math.abs(x*fx+y*fy),sin=Math.abs(x*fy-y*fx);
    if(Math.abs(dx*fx+dy*fy)<5.1+nose*cos+half*sin+pad &&
      Math.abs(dx*fy-dy*fx)<1.25+nose*sin+half*cos+pad &&
      Math.abs(dx*x+dy*y)<nose+5.1*cos+1.25*sin+pad &&
      Math.abs(dx*y-dy*x)<half+5.1*sin+1.25*cos+pad)return true;
  }
  return false;
}

export function lookout(pts,clearance=null){
  const segments=centreline(pts);
  return (front,speed,traffic,grade=0,wet=0,mass=48000,previous=[],lineDuty=false,lead=null,junction=null)=>{
    const road=segments.filter(p=>p.start+p.d>=front-6 && p.start<=front+(lineDuty?185:60));
    // Leave half a second for the next observation and handle travel.
    // On a descent the train needs more room even at the same speed.
    const service=Math.min(68000/mass,9.81*(.20-.10*wet));
    const brake=Math.min(1,Math.max(.48,service-.1+9.81*grade));
    let emergency=false;
    const cars=[],otherDeck=[],crossing=[];
    let limit=Infinity;
    for(const c of traffic){
      let closest=Infinity,lane;
      for(const p of road){
        const dx=c.x-p.x,dy=c.y-p.y;
        const along=dx*p.fx+dy*p.fy,left=dy*p.fx-dx*p.fy;
        const d=Math.hypot(left,Math.max(0,-along,along-p.d));
        if(d<closest){
          closest=d;
          lane={p,left,ahead:p.start+along-front};
        }
      }
      if(closest>22)continue;
      const {p,left,ahead}=lane;
      if(ahead<0)continue;
      if(clearDeck(c,lead,ahead,speed)){
        otherDeck.push({id:c.id.slot,gen:c.id.generation,ahead,left,road:c.height,rail:lead.matrix[3][1]});
        continue;
      }
      const forward=p.fx*c.vx+p.fy*c.vy;
      const across=p.fx*c.vy-p.fy*c.vx;
      const parallel=Math.cos(c.h)*p.fx+Math.sin(c.h)*p.fy;
      // The street-speed precaution still applies to stopped traffic,
      // turns and junctions. Only discount a separate, straight parallel
      // lane over the car's next 2.5 seconds of travel. Every body still
      // enters the normal close-range collision and emergency tests below.
      const separate=lineDuty && clearance && Math.abs(left)>6 &&
        Math.abs(parallel)>.987 && !c.braking && Math.abs(forward)>2 &&
        Math.abs(across)<.42 && Math.abs(c.angular_velocity??0)<.04 &&
        clearance(front+ahead,forward*2.5);
      const kind=c.class??c.kind;
      const heavy=['bus','minibus','artic','truck','garbage'].includes(kind);
      if(lineDuty && heavy && ahead<80 && !separate){
        const room=turningGap(c,p,ahead,left,forward,across,parallel);
        if(Number.isFinite(room)){
          limit=Math.min(limit,Math.sqrt(2*brake*Math.max(0,room-4-.6*speed)));
        }
      }
      if(ahead>55){
        if(lineDuty && !separate && ahead<180 && (Math.abs(left)<10 || across*left<0)){
          limit=Math.min(limit,Math.sqrt(8**2+2*brake*Math.max(0,ahead-78)));
        }
        continue;
      }
      if(lineDuty && !separate && Math.abs(left)<10)limit=Math.min(limit,8);
      const rider=kind==='bike'||kind==='moto';
      // Conservative half-extents for the visible class, projected across
      // the rail. Use the same estimate for stationary and moving cars.
      const size=largeBodies.get(kind);
      const nose=Math.max(heavy?5.8:rider?1.15:2.35,size?.[0]??0);
      const half=Math.max(heavy?1.27:rider?0.5:.95,size?.[1]??0);
      const sin=Math.sqrt(Math.max(0,1-parallel*parallel));
      const radius=1.25+half*Math.abs(parallel)+nose*sin;
      const gap=ahead-nose*Math.abs(parallel)-half*sin;
      // In one observation interval a crossing car can cover the old
      // three-metre margin. Include the approach from the side street
      // when it is on course to enter the swept width.
      const enters=left*across<0 && Math.abs(parallel)<.67 && Math.abs(across)>.8;
      if(closest>11 && !enters && !(Math.abs(parallel)<.49 && left*across<0))continue;
      const meeting=Math.min(enters?3.2:2.2,Math.max(0,gap)/Math.max(1,speed-forward));
      // The rest of the 31 m car is still crossing after the cab
      // reaches this point. Look up to one more second into a side
      // street for service braking. Keep the hard-stop check at the nose.
      const horizonSide=enters?Math.min(3.2,meeting+1.05):meeting;
      const side=left+across*horizonSide;
      const nearest=left*side<0 ? 0 : Math.min(Math.abs(left),Math.abs(side));
      // A yielding lane can become a crossing as the car starts to turn.
      // Bound the short extrapolation to the next part of the manoeuvre.
      const yaw=c.angular_velocity??0;
      const horizon=Math.min(1.35,meeting);
      const steering=left*forward*yaw<0 && left*across<0 && Math.abs(yaw)>.08;
      const turnIn=Math.abs(parallel)>.63 && steering && Math.abs(left)<radius+3.4;
      const predicted=left+horizon*(across+.5*forward*yaw*horizon);
      const sweep=turnIn && (predicted*left<=0 ||
        Math.abs(predicted)<radius+.12+nose*Math.min(.7,Math.abs(yaw)*horizon));
      const near=nearest<radius+.12 && (enters||Math.abs(left)<radius+3);
      const bend=lineDuty && !near && !sweep && ahead<48 && Math.abs(left)<radius+2.5 &&
        Math.hypot(forward,across)<1.5 && onBend(c,nose,half,front+ahead,front,segments);
      const close=near||bend;
      const rest=heavy && lineDuty ? restingLorry(c,junction,previous) : undefined;
      const walking=close && !sweep && lineDuty && speed<1.1 && (
        roomBesideCar(c,lead,p,front+ahead-p.start,parallel,sin,nearest,previous) ||
        (rest && junction.clock-rest.since>=2 && (c.loose || left*across>=0) &&
          roomByLorry(c,p,left,front+ahead,segments,lead)));
      if(walking)limit=Math.min(limit,.75);
      const conflicting=sweep || (close && !walking);
      // A queue on a separate deck cannot trap us at the advance
      // reservation line. Keep each vehicle in all braking and speed
      // checks until clearDeck proves clearance at its actual distance.
      if(junction && conflicting && Math.abs(parallel)<.8 &&
        !(((c.level>0 && c.height>lead?.matrix?.[3]?.[1]) ||
          (c.level<0 && c.height<lead?.matrix?.[3]?.[1])) && clearDeck(c,lead,0,speed))){
        crossing.push({ahead,side:Math.sign(Math.sin(c.h)*p.fx-Math.cos(c.h)*p.fy)});
      }
      // Approach a braking car on the opposite track at a speed that
      // leaves a margin for a turn. Release once it stops clear of us.
      const turningAcross=steering && across<-.32 && left<radius+3.8;
      const oncoming=left>0 && (left<radius+1.23 || turningAcross) &&
        parallel<-.92 && forward<-1.2 && across<.1;
      // The rider ahead on the right can be braking for a turn before
      // any measurable yaw. Ease off while passing. Let a stopped rider
      // on a clear parallel lane go, and never demand the rail brake here.
      const passing=rider && left<0 && -left<radius+2.35 && parallel>.88 &&
        forward>.45 && across>-.16 && forward<speed+1.5;
      const slowing=c.braking===true && ahead<39 && (oncoming||passing);
      if(slowing)limit=Math.min(limit,passing?Math.max(4.35,forward-.8):4.35);
      // Újezd. A car that just passed on the right can touch the brake
      // before it moves sideways. Leave space for its turn. A single
      // dark observation between two brake flashes should not invite power.
      const flash=c.braking || previous.some(p=>p.id===c.id.slot && p.gen===c.id.generation && p.braking);
      const beside=!rider && left<0 && -left<radius+1.26 && across>-.17 &&
        parallel>.955 && ahead>8 && ahead<39 && forward>3.5 && forward>=speed-.35;
      const merging=beside && (flash || (yaw>.045 && across>.12));
      if(merging){
        const buffer=gap-2.7-.5*speed+forward**2/12;
        limit=Math.min(limit,Math.max(4.5,Math.sqrt(2*brake*Math.max(0,buffer))));
      }
      // A bicycle curling back towards the opposite rail can face away
      // for two observations. Keep the handle off power until it settles.
      const curling=rider && ahead<19 && Math.abs(yaw)>.86 &&
        Math.abs(left)<radius+4.1 && Math.hypot(across,forward)>2;
      if(curling)limit=Math.min(limit,2.25);
      // A car can check its speed for a pedestrian and then start across
      // the line again. Give it some room to accelerate into the crossing.
      // This only eases the approach. A stationary queue cannot block us.
      const t=Math.min(3.2,Math.max(0,gap)/Math.max(1,speed)+.75);
      const starting=Math.abs(parallel)<.49 && left*across<0 && Math.abs(across)>.27 &&
        Math.abs(left)<radius+Math.abs(across)*t+.68*t*t;
      if(starting)limit=Math.min(limit,Math.max(3.4,Math.sqrt(2*brake*Math.max(0,gap-3-.55*speed))));
      // Ohrada. A crossing driver starting a left turn can come back
      // towards our nose as both headings change. On a sharp curve
      // leave one section's length for the turn, before either vehicle
      // commits. Use the crossing driver's motion, not the side street
      // itself. A stopped car clear of the tracks can be passed.
      if(junction && enters && (starting || conflicting) && ahead<35){
        const here=road.find(q=>q.start+q.d>=front-3);
        if(here && Math.abs(here.fx*p.fy-here.fy*p.fx)>.30){
          const room=Math.max(0,gap-10.2-.60*speed);
          limit=Math.min(limit,Math.sqrt(2*Math.min(.78,brake)*room));
        }
      }
      const caution=slowing||merging||curling||starting||walking;
      let brakeNow=false;
      if(conflicting){
        // A turning vehicle can stop broadside with its rear still on the
        // tracks. Wait for actual clearance. For a straight leader allow
        // only the distance it needs to stop under hard braking (4.5 m/s²).
        const following=parallel>.92 && Math.abs(across)<.35 && Math.abs(yaw)<.14;
        const extra=following ? Math.max(0,forward)**2/9 : 0;
        // Oncoming road traffic can occupy our rail through a turn.
        // Leave about a section of track beyond its bumper so a taxi
        // can turn off or a truck can steer into its own lane. At rest
        // we should still be close enough to be in the driver's view.
        const headOn=junction && !rider && parallel<-.92 &&
          Math.abs(left)<1.9 && forward<.3;
        // On a bend the nearest rail segment can already point across
        // a driver facing the cab. Leave the corner open while the car
        // is on the swept track. Moving up to the bumper here blocks its
        // only exit as soon as the car starts turning across the rails.
        const cabAxis=junction && !heavy && !rider && !c.loose &&
          parallel<-.3 && parallel>=-.92 && forward<.3 && Math.abs(left)<radius &&
          road.find(q=>q.start+q.d>=front-3);
        const facingCab=cabAxis &&
          Math.abs(cabAxis.fx*p.fy-cabAxis.fy*p.fx)>.33 &&
          Math.cos(c.h)*cabAxis.fx+Math.sin(c.h)*cabAxis.fy<-.85;
        // A long vehicle can be stationary in the near lane, then cross
      // diagonally towards the cab. Reserve the distance it will close
      // before its tail clears our side. Otherwise it can swing into a
      // tram that has been at rest for several seconds.
      const diagonal=junction && heavy && parallel<-.22 && parallel>-.92;
      const through=Math.sign(Math.sin(c.h)*p.fx-Math.cos(c.h)*p.fy);
      // A yielding car on the near side can restart in a much
      // tighter turn than its approach suggests. Keep one nose
      // length in reserve while it is braking across our path.
      const yielding=c.braking && parallel<-.06 && parallel>-.5 && through*left<0;
      const restarting=parallel<-.12 && parallel>-.8 && forward<-.35 &&
        through*across>.35 && Math.hypot(forward,across)<2 && Math.abs(left)<1.25;
      const turnRoom=junction && !heavy && !rider && !c.loose &&
        (yielding || restarting) && Math.abs(left)<radius+.12;
      const advance=diagonal || turnRoom ?
        -parallel*Math.max(0,radius+.12-through*left)/sin+(turnRoom?nose:0) : 0;
      // A detached bus or lorry across the track can pivot around a
      // second vehicle when an oncoming tram moves up. Leave the part
      // of the overhang still pointing across the rails free to swing.
      const swing=junction && heavy && c.loose ? nose*sin : 0;
      const buffer=headOn||facingCab?11:2.7+Math.min(10.2,Math.max(advance,swing));
        const remaining=Math.max(0,gap-buffer-.5*speed+extra);
        // An oncoming driver turning broadside gradually ceases to
        // close head-on. A binary heading threshold pumps the brake.
        const closing=Math.max(0,-forward)*Math.min(1,Math.max(0,(-parallel-.22)/.58));
        // When a side-street vehicle is already pointing partly
        // towards us, leave room for the rest of the turn and some
        // acceleration. Otherwise we power up in the gap between
        // two cars as the first one finishes turning onto its lane.
        const turning=parallel<-.12 && forward<-.20 && Math.abs(across)>.35 &&
          (enters || Math.abs(left)<radius);
        const reserveSpeed=turning ? Math.min(5,Math.hypot(forward,across)*.9+1.6) : 0;
        const approach=Math.max(closing,reserveSpeed);
        const vmax=Math.sqrt(2*brake*remaining+approach**2)-approach;
        limit=Math.min(limit,vmax);
        // A vehicle can still enter too late for service braking. Use
        // the actual emergency input while it occupies or is closing on
        // the conflict. Do not demand a rail stop for a clear parallel lane.
        const hard=Math.max(.56,service+9.81*grade);
        const imminent=enters && (left*(left+across*meeting)<=0 ||
          Math.abs(left+across*meeting)<radius+.12);
        // Keep service braking until the tail has visibly cleared. Don't
        // add a rail brake for a car straightening onto the opposite
        // track if it clears with at least half a second in hand.
        const separating=parallel<-.95 && meeting>.85 && !c.braking &&
          Math.abs(left)>1.25+half+.12 && left*across>0 &&
          Math.abs(left)+.4*Math.abs(across)>radius+.035 &&
          Math.abs(across)>.6 && Math.abs(yaw)<.45;
        const intrusion=imminent || sweep || bend || Math.abs(left)<radius && !separating;
        const active=previous.some(p=>p.brakeNow && p.id===c.id.slot && p.gen===c.id.generation);
        // A faster car overtaking us and cutting in still merits service
        // braking. For an emergency decision credit only its first 300 ms
        // of forward movement under immediate hard braking at 8 m/s².
        const pullingAway=parallel>.955 && Math.abs(yaw)<.35 && forward>speed+1.5 &&
          forward>3.5 && gap>2 && !c.braking;
        const clearance=pullingAway ? Math.max(extra,forward*.30-.36) : extra;
        const margin=gap+clearance-1.42-.21*speed-.36*closing;
        const reserve=active?Math.max(.7,.25*speed):0;
        brakeNow=intrusion && speed>1.1 && margin<speed*speed/(2*hard)+reserve;
        if(brakeNow)emergency=true;
      }
      if(conflicting || caution || Math.abs(left)<radius+(rider?2.45:1.16)){
        cars.push({id:c.id.slot,gen:c.id.generation,kind,
          ahead,left,parallel,forward,across,yaw,braking:c.braking,conflicting,sweep,caution,brakeNow,
          ...(bend?{bend}:{}),...(rest?{rest}:{})});
      }
    }
    const box=junction && keepClear(front,junction.clock,crossing,junction.last);
    if(box){
      // An oblique lane may cross the centreline several metres
      // before the observed car. Leave space for the turning tail.
      const distance=box.entry-front-9.5-.55*speed;
      limit=Math.min(limit,Math.sqrt(2*brake*Math.max(0,distance)));
    }
    return {limit,cars,emergency,otherDeck,box};
  };
}

// Count simulated time during each actual control interval. Sampling the
// sparse drive log would miss short stops and merge distinct queues. The
// driver can creep in a jam, so a held interval need not have zero speed.
export function trafficHolds(){
  let count=0,total=0,longest=0,at=null,current=0,last=null;
  return {
    add({time,speed,name,distance,waiting,roadLimit,rail},end){
      if(!Number.isFinite(time)||!Number.isFinite(end)||end<time||(last!==null&&time<last))
        throw Error('invalid traffic observation clock');
      const held=distance>=9 && speed<=.6 &&
        ((waiting!=null&&waiting!==false) || (roadLimit??Infinity)<=.6 || (rail?.limit??Infinity)<=.6);
      if(!held||time!==last)current=0;
      last=end;
      if(!held||end===time)return;
      if(current===0)count++;
      current+=end-time;
      total+=end-time;
      if(current>longest){longest=current;at=name;}
    },
    summary(){
      const seconds=x=>Math.round(x*1000)/1000;
      return {count,total_s:seconds(total),longest_s:seconds(longest),before:at};
    },
  };
}

// A decision isn't a second. Near Motol a van moving at 0.3 m/s
// needed several observations per second. Measure forward progress on
// the game's monotonic clock, including held inputs, never wall time.
export function legWatch(start,station){
 let at=start,mark=station,last=station;
 return (clock,front,speed=0)=>{
   if(!Number.isFinite(front)||!Number.isFinite(clock)||clock<at)throw Error('invalid leg clock or station');
   if(front-mark>=1){mark=front;at=clock;}
   // At Senovážné the traffic cleared just before the deadline.
   // Allow a moving tram to finish its first metre, at most three
   // seconds. A rolling speed report alone cannot renew the clock.
   const pullingAway=front>last && speed>=.15 && clock-at<153;
   last=front;
   if(clock-at>=150&&!pullingAway)return 'less than one metre of progress in 150 s';
   if(clock-start>=900)return 'leg exceeded 15 simulated minutes';
   return null;
 };
}

// One decision for the diagnostic driver. Nothing here changes the speed,
// timetable or contact response in the game. Speeds are in m/s.
export function driverStep({front,distance,speed,handle,grade,limits,road,waiting,mass=48000,emergency=false,ceiling=Infinity,bookedIn=null,wet=0,separate=false}){
  if(emergency)return {throttle:-1,ticks:6,handbrake:true};
  // A full working includes fast segregated track. Adapt to the next
  // booked platform, allowing for the stop and exchange. Limit the
  // approach by available service braking on the current downgrade.
  const scheduled=bookedIn!==null;
  const decel=scheduled?Math.max(.26,Math.min(.8,.77*Math.min(68000/mass,9.81*(.20-.10*wet))+9.81*Math.min(grade,0))):.8;
  const pace=scheduled?Math.min(separate?12.9:11.45,Math.sqrt(228*decel),Math.max(8,distance/Math.max(1,bookedIn-23))):8;
  let cruise=pace;
  for(const [at,kmh] of limits){
    if(at<=front)cruise=Math.min(pace,kmh/3.6-.42);
    else if(at-front<(scheduled?156:55))cruise=Math.min(cruise,Math.sqrt((kmh/3.6-.55)**2+2*decel*Math.max(0,at-front-8)));
    else break;
  }
  cruise=Math.min(cruise,Math.max(0,ceiling-.45));
  const platform=Math.sqrt(2*Math.min(.74,decel)*Math.max(0,distance-1.25));
  const target=Math.min(cruise,road,platform);
  const fine=cruise<7 || grade<-.012 || distance<50 || road<cruise;
  const ticks=speed===0 && (waiting || target<.2) ? 60 : distance<6 ? 6 : fine ? 12 : 30;
  // Anticipate gravity during the input AND the time it takes a powered
  // handle to return to neutral. Avoid jumping straight to W on a descent.
  const dt=ticks/60,gravity=-9.81*grade-(1500+5*speed*speed)/mass;
  const thrust=58000/mass;
  // A linear return at 3.5/s leaves a triangular impulse after release.
  const tail=thrust/(2*3.5);
  const h0=Math.max(0,handle),h1=Math.min(1,h0+1.4*dt);
  const coast=speed+gravity*(dt+.22)+tail*h0**2;
  const powered=speed+gravity*(dt+.22)+thrust*dt*(h0+h1)/2+tail*h1**2;
  const throttle=coast>target+.07 || target<.2 ? -1
    : speed<target-.20 && powered<target+.1 ? 1 : 0;
  return {throttle,ticks};
}
