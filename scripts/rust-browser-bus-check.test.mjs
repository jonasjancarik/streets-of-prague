import assert from 'node:assert/strict';
import {test} from 'node:test';
import {passenger} from './rust-browser-bus-check.mjs';
test('ordinary bus observer requires same passenger/full-ID/sole-step readback',()=>{
 const id={slot:4,generation:2},a={id,reference:'176',kind:'bus',x:1,y:2,h:0,speed:2,along:10,dwell:0,hired:true,external_motion:{owner:3,sequence:40}};
 const x={b:{active:true,runtime:{epoch:3,vehicle:id,captions:{capacity:64,reserved:[]},actors:[a]}},s:{game:{driving:false,boarding:{play:null},walker:{x:1,y:2}},streaming:{physics:{epoch:3,scene:{steps:40},r2:{nearby_four_wheel:[{id,class:'bus',readback:{owner:3,sequence:40,wheel_count:4,mass:12000}}],proxies:[]}}}}};
 assert.equal(passenger(x,id),a);
 assert.throws(()=>passenger(x,{slot:5,generation:2}));
 for(const change of [y=>y.b.runtime.actors[0].hired=false,y=>y.s.game.walker.x++,y=>y.s.streaming.physics.r2.nearby_four_wheel[0].readback.sequence--,y=>y.s.streaming.physics.r2.proxies.push({key:{Car:id}})]){const y=structuredClone(x);change(y);assert.throws(()=>passenger(y,id));}
});
