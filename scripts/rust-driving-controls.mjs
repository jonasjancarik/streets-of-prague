// Existing playable-route Physical feedback, shared with read-only mission directions.
// It returns ordinary input only; it has no runtime, movement, clock or I/O owner.
const clamp=n=>Math.max(-1,Math.min(1,n));
export function pursuit(s,segment,start,points,{wheelbase=2.42,radius=5.28,cruise=3.5,turnSpeed=2,arrival=3,lookahead=6,earlyCornerBrake=false,reverse=false}={}){
  const actual=s.game.car,c=reverse?{...actual,h:actual.h+Math.PI}:actual,a=segment?points[segment-1]:start,b=points[segment];
  const dx=b[0]-a[0],dy=b[1]-a[1],len2=dx*dx+dy*dy;
  const t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/len2));
  if(t>.98&&Math.hypot(c.x-b[0],c.y-b[1])<(segment===points.length-1?arrival:7))return {reached:true};
  if(lookahead>6&&segment+1<points.length){
    // A long vehicle rounds the junction before reaching its sharp polyline
    // node. Advance when it has genuinely joined the outgoing segment.
    const n=points[segment+1],nx=n[0]-b[0],ny=n[1]-b[1],nn=nx*nx+ny*ny;
    const u=((c.x-b[0])*nx+(c.y-b[1])*ny)/nn;
    if(u>0&&u<=1&&Math.hypot(c.x-b[0],c.y-b[1])<=lookahead&&Math.hypot(c.x-b[0]-nx*u,c.y-b[1]-ny*u)<Math.hypot(c.x-a[0]-dx*t,c.y-a[1]-dy*t))return {reached:true};
  }
  let left=lookahead,at=[a[0]+dx*t,a[1]+dy*t];
  for(let k=segment;k<points.length;k++){
    const end=points[k],d=Math.hypot(end[0]-at[0],end[1]-at[1]);
    if(d>=left){at=[at[0]+(end[0]-at[0])*left/d,at[1]+(end[1]-at[1])*left/d];break;}
    left-=d;at=end;
  }
  const v=reverse?c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h):Math.hypot(c.vx,c.vy),distance=Math.hypot(at[0]-c.x,at[1]-c.y);
  const error=Math.atan2(Math.sin(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h),Math.cos(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h));
  const curve=2*Math.sin(error)/Math.max(distance,3);
  const range=Math.min(Math.atan(wheelbase/radius),.065+Math.atan(wheelbase*12/(v*v+1)));
  let target=Math.abs(error)>.3?turnSpeed:cruise;
  if(earlyCornerBrake){
    // Test-driver speed planning from the genuine next polyline segments. This
    // changes only ordinary input, never runtime physics, speed or route points.
    let ahead=Math.hypot(b[0]-(a[0]+dx*t),b[1]-(a[1]+dy*t));
    const heading=Math.atan2(dy,dx),horizon=v*v/6+8;
    for(let k=segment+1;k<points.length&&ahead<horizon;k++){
      const p=points[k-1],q=points[k],angle=Math.atan2(q[1]-p[1],q[0]-p[0]);
      if(Math.abs(Math.atan2(Math.sin(angle-heading),Math.cos(angle-heading)))>.2){target=Math.min(target,Math.sqrt(turnSpeed*turnSpeed+6*Math.max(0,ahead-2)));break;}
      ahead+=Math.hypot(q[0]-p[0],q[1]-p[1]);
    }
  }
  return {input:{throttle:(reverse?-1:1)*clamp((target-v)*.8),steer:(reverse?-1:1)*clamp((Math.atan(wheelbase*curve)+.0027*v*v*curve)/range)}};
}
export function cruiseStepCount(s,waypoint,input,limit){
  const c=s.game.car;
  if(!s.game.driving||s.game.paused||s.game.boarding?.play||Math.hypot(c.x-waypoint[0],c.y-waypoint[1])<4
    ||Math.abs(input.steer)>.25||Object.keys(input).some(k=>k!=='throttle'&&k!=='steer'))return 1;
  return limit;
}
