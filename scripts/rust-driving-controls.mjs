// Existing playable-route Physical feedback, shared with read-only mission directions.
// It returns ordinary input only; it has no runtime, movement, clock or I/O owner.
const clamp=n=>Math.max(-1,Math.min(1,n));
export function pursuit(s,segment,start,points,{wheelbase=2.42,radius=5.28,cruise=3.5,turnSpeed=2,arrival=3}={}){
  const c=s.game.car,a=segment?points[segment-1]:start,b=points[segment];
  const dx=b[0]-a[0],dy=b[1]-a[1],len2=dx*dx+dy*dy;
  const t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/len2));
  if(t>.98&&Math.hypot(c.x-b[0],c.y-b[1])<(segment===points.length-1?arrival:7))return {reached:true};
  let left=6,at=[a[0]+dx*t,a[1]+dy*t];
  for(let k=segment;k<points.length;k++){
    const end=points[k],d=Math.hypot(end[0]-at[0],end[1]-at[1]);
    if(d>=left){at=[at[0]+(end[0]-at[0])*left/d,at[1]+(end[1]-at[1])*left/d];break;}
    left-=d;at=end;
  }
  const v=Math.hypot(c.vx,c.vy),distance=Math.hypot(at[0]-c.x,at[1]-c.y);
  const error=Math.atan2(Math.sin(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h),Math.cos(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h));
  const curve=2*Math.sin(error)/Math.max(distance,3);
  const range=Math.min(Math.atan(wheelbase/radius),.065+Math.atan(wheelbase*12/(v*v+1)));
  return {input:{throttle:clamp(((Math.abs(error)>.3?turnSpeed:cruise)-v)*.8),steer:clamp((Math.atan(wheelbase*curve)+.0027*v*v*curve)/range)}};
}
export function cruiseStepCount(s,waypoint,input,limit){
  const c=s.game.car;
  if(!s.game.driving||s.game.paused||s.game.boarding?.play||Math.hypot(c.x-waypoint[0],c.y-waypoint[1])<4
    ||Math.abs(input.steer)>.25||Object.keys(input).some(k=>k!=='throttle'&&k!=='steer'))return 1;
  return limit;
}
