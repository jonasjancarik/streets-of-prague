// An intentional head-on encounter through ordinary Physical driving. The
// existing smoke owns process, readiness, GPU lock, evidence and final cleanup.
import assert from 'node:assert/strict';
const key=p=>`${p.id.slot}:${p.id.generation}`;
const clamp=n=>Math.max(-1,Math.min(1,n));
export async function encounter({call,step,mark}) {
  let s=await call({op:'interact'});
  assert(s.game.boarding.play,'impact scenario must use ordinary timed entry');
  for(let i=0;i<360;i++){
    s=await step();
    if(s.game.driving&&!s.game.boarding.play)break;
  }
  assert(s.game.driving&&!s.game.boarding.play,'ordinary hatch entry did not complete');
  assert(s.motion&&!s.motion.fault,'live motion owner must be installed');
  mark('impact-occupied',s);
  let receipt=null;
  // Drive north towards the naturally admitted southbound traffic, with a
  // modest leftward lane change. No actor placement, spawn or impulse command.
  for(let i=0;i<1800;i++){
    const before=new Set(s.traffic.poses.map(key));
    const c=s.game.car,v=Math.hypot(c.vx,c.vy);
    const target=[-3,c.y+8];
    const dx=target[0]-c.x,dy=target[1]-c.y,d=Math.hypot(dx,dy);
    const error=Math.atan2(Math.sin(Math.atan2(dy,dx)-c.h),Math.cos(Math.atan2(dy,dx)-c.h));
    const curve=2*Math.sin(error)/Math.max(d,3);
    const range=Math.min(Math.atan(2.42/5.28),.065+Math.atan(2.42*12/(v*v+1)));
    s=await step({throttle:clamp((6-v)*.8),steer:clamp((Math.atan(2.42*curve)+.0027*v*v*curve)/range)});
    assert(s.game.driving,'impact lost occupied foreground car');
    assert.equal(s.motion.fault,null,'actual body contact/motion failed');
    const event=s.motion.events.find(e=>e.detached);
    if(event){
      const id=event.detached,k=key({id});
      assert(before.has(k),'shunt minted an ID instead of transferring an existing Traffic actor');
      assert(!s.traffic.poses.some(p=>key(p)===k),'detached actor still owned by Traffic');
      const loose=s.motion.poses.find(p=>key(p)===k);
      assert(loose,'same detached lifetime missing from loose presentation');
      assert(event.hit>0&&event.crash,'impact omitted actual source contact/crash outcome');
      receipt={id,event,initial:structuredClone(loose),foreground:structuredClone(s.game.car)};
      mark('same-id-shunted',s);break;
    }
    if(i%300===299)mark(`impact-approach-${(i+1)/60}s`,s);
  }
  assert(receipt,'bounded ordinary Physical approach did not produce an actual same-ID shunt');
  for(let i=0;i<120;i++)s=await step({handbrake:true});
  const after=s.motion.poses.find(p=>key(p)===key({id:receipt.id}));
  assert(after,'transferred lifetime disappeared after its first coast steps');
  assert(Math.hypot(after.x-receipt.initial.x,after.y-receipt.initial.y)>.1,'new loose actor did not move after its contact step');
  assert(s.game.collisions>0,'foreground omitted its real contact outcome');
  receipt.after=structuredClone(after);mark('shunted-coasted',s);
  return {state:s,receipt};
}
