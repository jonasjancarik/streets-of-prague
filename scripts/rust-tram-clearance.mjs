// Read-only survey for the diagnostic driver. A distant parallel car can
// be on an entirely separate carriageway. Classify just the track occupied
// by this working. Probe adjacent tiles across seams and treat holes in
// the source as shared street. Never grant a signal or a right of way.
import {existsSync, readFileSync} from 'node:fs';
import {join} from 'node:path';

export function trackClearance(pts, first, last, index, load) {
  const {origin:[ox,oy],tile}=index;
  const guard=6;
  const start=Math.floor(first),end=Math.ceil(last);
  const unsafe=new Uint8Array(end-start+1);
  // Group one-metre chainage samples by tile. Keep only the groups while
  // reading each tile once. No map tiles remain in the driver's closure.
  const groups=new Map();
  let station=0,next=start;
  for(let i=1;i<pts.length && next<=end;i++){
    const [x,y]=pts[i-1],[u,v]=pts[i];
    const d=Math.hypot(u-x,v-y);
    if(!d)continue;
    while(next<=end&&next<=station+d){
      const f=(next-station)/d,a=x+(u-x)*f,b=y+(v-y)*f;
      const col=dx=>Math.floor((ox+a+dx)/tile);
      const row=dy=>Math.floor((oy+b+dy)/tile);
      for(let j=row(-guard);j<=row(guard);j++){
        for(let k=col(-guard);k<=col(guard);k++){
          const key=k+'_'+j;
          if(!groups.has(key))groups.set(key,[]);
          groups.get(key).push([next-start,a,b]);
        }
      }
      next++;
    }
    station+=d;
  }
  unsafe.fill(1,next-start);
  for(const [key,samples] of groups){
    const roads=load(key);
    if(!Array.isArray(roads)){
      for(const [i] of samples)unsafe[i]=1;
      continue;
    }
    for(const edge of roads){
      const points=edge.sourceLane?.path??edge.pts;
      for(let j=1;j<points.length;j++){
        const [x,y]=points[j-1],[u,v]=points[j],dx=u-x,dy=v-y;
        const n=dx*dx+dy*dy;
        const l=Math.min(x,u)-guard,r=Math.max(x,u)+guard;
        const t=Math.min(y,v)-guard,b=Math.max(y,v)+guard;
        for(const [i,a,c] of samples){
          if(unsafe[i]||a<l||a>r||c<t||c>b)continue;
          const f=n===0?0:Math.min(1,Math.max(0,((a-x)*dx+(c-y)*dy)/n));
          if((a-x-f*dx)**2+(c-y-f*dy)**2<=guard**2)unsafe[i]=1;
        }
      }
    }
  }
  // Constant-time interval query with 12 m extra on both ends for a
  // turning vehicle and the uncertainty between lane and body centre.
  const blocked=new Uint32Array(unsafe.length+1);
  for(let i=0;i<unsafe.length;i++)blocked[i+1]=blocked[i]+unsafe[i];
  return (at,travel)=>{
    const a=Math.floor(Math.min(at,at+travel))-12-start;
    const b=Math.ceil(Math.max(at,at+travel))+13-start;
    return a>=0&&b<blocked.length&&blocked[a]===blocked[b];
  };
}

export function lineClearance(folder,pts,stops) {
  const path=join(folder,'index.json');
  if(!existsSync(path))return null;
  const index=JSON.parse(readFileSync(path));
  if(!Number.isFinite(index.tile)||index.tile<20||!index.origin?.every(Number.isFinite))return null;
  return trackClearance(pts,stops[0][0],stops.at(-1)[0],index,key=>{
    const f=join(folder,'tiles',key+'.json');
    return existsSync(f)?JSON.parse(readFileSync(f)).drive:null;
  });
}
