// End-to-end pilot with the live fleet. No clock, traffic or tram overrides.
import assert from 'node:assert/strict';
import {appendFileSync} from 'node:fs';
import {join} from 'node:path';

export async function drivePilot({call,step,shot,id,s,check,passenger,out,stops,limits,deskOnly}){
 const trace=(kind,data)=>appendFileSync(join(out,'pilot.jsonl'),JSON.stringify({kind,...data})+'\n');
 const actor=()=>passenger(s,id);
 const manual=()=>s.trams.runtime.manual;
 const run=()=>manual().duty;
 const gap=station=>station-actor().station-15.55;
 const advance=async (input,count)=>{s=await step(input,count);};
 const capture=async (label,view='eye')=>{s=await shot(label,view);};
 const clicked=new Set();
 const click=async index=>{
   const panel=(await call({op:'status'})).pointer_ui?.tram_panel;
   assert(panel?.[index],'key not visible '+index+' '+JSON.stringify(panel));
   const [x,y]=panel[index];
   for(const kind of ['move','press','release']){
     s=await call({op:'pointer',kind,...(kind==='move'?{x,y}:{})});
     assert(!s.error,s.error);
     if(kind!=='move')assert(s.pointer_consumed,'missed button '+index);
   }
   assert.equal(manual().t15.pressed,index+1);
   clicked.add(index);
   trace('click',{index,x,y,time:s.progress.clock});
 };
 check(s);
 await click(0);
 assert.equal(manual().t15.brightness,-1);
 await click(1);
 assert.equal(manual().t15.brightness,0);
 const panel=()=>manual().t15.panel;
 await click(10);
 assert(panel().night);
 await capture('night-display');
 await click(10);
 await click(11);
 assert.equal(manual().t15.brightness,1);
 await click(0);
 await click(12);
 assert(panel().automatic);
 await click(12);
 await click(13);
 assert(panel().lamp_test>0);
 await capture('lamp-test');
 await click(15);
 await click(16);
 await click(19);
 assert.deepEqual(panel().mirrors,[[0,0],[1,1]]);
 await capture('right-mirror');
 await click(17);
 await click(18);
 await click(14);
 assert.deepEqual(panel().mirrors,[[0,0],[0,0]]);
 for(const [i,speed] of [10,15,20,30,40,50].entries()){
   await click(20+i);
   assert.equal(panel().limit,speed);
 }
 await click(26);
 assert.equal(panel().limit,55);
 await click(27);
 assert.equal(panel().limit,50);
 const old=actor().ring??0;
 await click(2);
 assert.equal(actor().ring,old+1);
 await click(7);
 await advance({throttle:1},30);
 assert.equal(actor().speed,0);
 assert(manual().t15.emergency_latched);
 await capture('emergency');
 await click(3);
 assert(!manual().t15.emergency_latched);
 for(const [i,[station,name]] of stops.entries()){
   if(i>0){
     let waiting=null,still=0;
     for(let k=0;k<1100;k++){
       const a=actor(),distance=gap(station);
       if(distance<=8&&a.speed===0)break;
       assert(distance>=-9,'missed '+name);
       const {grade,handle,acceleration}=manual().t15;
       const sample={name,distance,speed:a.speed,grade,handle,acceleration,time:s.progress.clock,waiting:a.wait_for};
       trace('drive',sample);
       if(k===35 && i===4)await capture('bridge');
       if(k%100===0||waiting!==a.wait_for)console.log(name,Math.round(distance),a.speed.toFixed(1),a.wait_for);
       waiting=a.wait_for;
       still=a.speed===0?still+1:0;
       if(still===25)await capture('waiting-'+i);
       if(still>150){await capture('blocked-'+i);throw Error('Stationary before '+name+' '+JSON.stringify(sample));}
       // Moderate cruise through mixed traffic, anticipate each limit drop.
       const front=a.station+15.55;
       let cruise=8;
       for(const [at,kmh] of limits){
         if(at<=front)cruise=Math.min(8,kmh/3.6-.4);
         else if(at-front<55)cruise=Math.min(cruise,Math.sqrt((kmh/3.6-.5)**2+1.6*Math.max(0,at-front-7)));
         else break;
       }
       const target=Math.min(cruise,Math.sqrt(Math.max(0,1.5*(distance-3))));
       const throttle=a.speed>target+.1||distance<=3?-1:a.speed<target-.3?1:0;
       await advance({throttle},waiting&&a.speed===0?90:distance<50?12:30);
     }
   }
   assert.equal(actor().speed,0);
   assert(Math.abs(gap(station))<=9,'stop position '+name);
   console.log('Arrived',id,name,gap(station));
   await capture('stop-'+i);
   await click(4);
   for(let j=0;j<80&&!manual().locked;j++)await advance({},15);
   if(!manual().locked)await capture('no-release-'+i);
   assert(manual().locked);
   await advance({},75);
   if(i===0){
     await click(4);
     assert.equal(run().warning,0);
     await click(6);
     await advance({throttle:1},20);
     assert(run().warning>0);
     await click(4);
     assert.equal(run().warning,0);
     assert(manual().locked);
     const prefix=name==='Újezd'?'ujezd':'andel';
     await capture(prefix+'-exterior','third');
     await capture(prefix+'-overhead','overhead');
     await capture(prefix+'-open');
   }
   await click(6);
   await advance({throttle:1},60);
   assert.equal(actor().speed,0);
   assert(run().warning>0);
   if(i===0)await capture('warning');
   for(let j=0;manual().locked&&j<180;j++)await advance({},30);
   if(manual().locked)await capture('interlock-'+i);
   assert(!manual().locked,'door lock '+JSON.stringify(run()));
   assert.equal(run().served,i+1);
   assert.equal(run().missed,0);
   trace('service',{name,gap:gap(station),time:s.progress.clock,duty:run(),people:s.trams.runtime.passengers});
   if(i===0){
     const {on,off}=s.trams.runtime.passengers;
     await click(5);
     assert.equal(run().released,1);
     await advance({},60);
     assert(manual().locked);
     await click(6);
     for(let j=0;manual().locked&&j<90;j++)await advance({},30);
     assert(!manual().locked);
     assert.equal(run().served,1);
     assert.equal(s.trams.runtime.passengers.on,on);
     assert.equal(s.trams.runtime.passengers.off,off);
     await click(9);
     assert(run().automatic);
     await click(8);
     assert(run().demand);
     for(let j=0;manual().locked&&j<90;j++)await advance({},30);
     assert(!manual().locked);
     await click(9);
     assert(!run().automatic);
     assert.equal(run().served,1);
     if(deskOnly)break;
   }
 }
 assert.equal(clicked.size,28);
 if(deskOnly){
   await shot('desk-left','eye',.43,-.18);
   await shot('desk-right','eye',-.43,-.18);
   await shot('desk-detail','eye',0,-.16);
 }
 await capture('finished');
 s=await call({op:'tram',key:'interact'});
 for(let i=0;s.trams.runtime.active&&i<30;i++)await advance({},6);
 assert(!s.trams.runtime.active);
 const returned=s.trams.runtime.actors.filter(a=>a.id===id);
 assert.equal(returned.length,1);
 assert(!returned[0].rider);
 assert.equal(s.trams.runtime.takeovers,0);
 await capture('handover');
 console.log('Pilot passed, handed back',id);
}
