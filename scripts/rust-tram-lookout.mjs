// Read-only driver aid for the scripted road test. Project nearby traffic
// onto the actual centreline, including curves. It only changes W/S timing.
export function lookout(pts){
  let length=0;
  const segments=[];
  for(let i=1;i<pts.length;i++){
    const [x,y]=pts[i-1],[u,v]=pts[i];
    const d=Math.hypot(u-x,v-y);
    if(!d)continue;
    segments.push({start:length,x,y,fx:(u-x)/d,fy:(v-y)/d,d});
    length+=d;
  }
  return (front,speed,traffic)=>{
    const road=segments.filter(p=>p.start+p.d>=front-6 && p.start<=front+60);
    const cars=[];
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
      if(closest>11)continue;
      const {p,left,ahead}=lane;
      if(ahead<0 || ahead>55)continue;
      const forward=p.fx*c.vx+p.fy*c.vy;
      const across=p.fx*c.vy-p.fy*c.vx;
      const parallel=Math.cos(c.h)*p.fx+Math.sin(c.h)*p.fy;
      const heavy=['bus','minibus','artic','truck','garbage'].includes(c.class);
      // Conservative half-extents for the visible class, projected across
      // the rail. Use the same estimate for stationary and moving cars.
      const nose=heavy?5.8:2.35,half=heavy?1.27:.95;
      const sin=Math.sqrt(Math.max(0,1-parallel*parallel));
      const radius=1.25+half*Math.abs(parallel)+nose*sin;
      const gap=ahead-nose*Math.abs(parallel)-half*sin;
      const meeting=Math.min(2.2,Math.max(0,gap)/Math.max(1,speed-forward));
      const side=left+across*meeting;
      const nearest=left*side<0 ? 0 : Math.min(Math.abs(left),Math.abs(side));
      // A yielding lane can become a crossing as the car starts to turn.
      // Bound the short extrapolation to the next part of the manoeuvre.
      const yaw=c.angular_velocity??0;
      const horizon=Math.min(1.35,meeting);
      const turnIn=parallel<-.80 && left*yaw>0 && left*across<0 &&
        Math.abs(yaw)>.08 && Math.abs(left)<radius+1.6;
      const predicted=left+horizon*(across+.5*forward*yaw*horizon);
      const sweep=turnIn && (predicted*left<=0 ||
        Math.abs(predicted)<radius+.12+nose*Math.min(.7,Math.abs(yaw)*horizon));
      const conflicting=sweep || (nearest<radius+.12 && Math.abs(left)<radius+3);
      // Approach a braking car on the opposite track at a speed that
      // leaves a margin for a turn. Release once it stops clear of us.
      const caution=c.braking===true && ahead<39 && left>0 &&
        left<radius+1.23 && parallel<-.92 && forward<-1.2 && across<.1;
      if(caution)limit=Math.min(limit,4.35);
      if(conflicting){
        // Brake for occupied track. Give an oncoming car time and space
        // to steer clear. A car already leaving the rails can roll clear.
        const leaving=left*across>0 && Math.abs(across)>.35 && Math.abs(side)>radius+.42;
        if(!leaving){
          const remaining=Math.max(0,gap-2.7);
          const vmax=parallel<-.7
            ? Math.sqrt(1.7*remaining+Math.min(0,forward)**2)+Math.min(0,forward)
            : Math.sqrt(1.7*remaining+Math.max(0,forward)**2);
          limit=Math.min(limit,vmax);
        }
      }
      if(conflicting || caution || Math.abs(left)<radius+1.16){
        cars.push({id:c.id.slot,gen:c.id.generation,kind:c.class,
          ahead,left,parallel,forward,across,yaw,conflicting,sweep,caution});
      }
    }
    return {limit,cars};
  };
}
