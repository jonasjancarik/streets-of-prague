import test from 'node:test';
import assert from 'node:assert/strict';
import {railProfile,routeSurvey,schedule} from './rust-tram-line9.mjs';
import {trackClearance} from './rust-tram-clearance.mjs';
import {lookout,driverStep,legWatch,trafficHolds,liveDrivers,railLookout,stationaryProbes,queueDrivers,queueObjects} from './rust-tram-lookout.mjs';

test('stopped car probes wrap on their own raw line and identify walkers separately from dwell',()=>{
  const network=[{ref:'9',pts:[[0,0],[20,0],[20,10],[0,10],[0,0]]}];
  const base={line:0,station:45,speed:0,dwell:0,parts:[{},{x:0,y:8},{}]};
  const actors=[{...base,id:8},{...base,id:9,dwell:1},{...base,id:10,speed:.05},{...base,id:11}];
  const poses=[{id:7,x:1.55,y:1.69},{id:2,x:1.55,y:1.71}];
  const s={trams:{runtime:{actors,lines:network}},crowd:{state:{poses}}};
  const rows=stationaryProbes(s,network,{x:1,y:0},11);
  assert.deepEqual(rows.map(a=>a.id),[8]);
  assert(Math.abs(rows[0].probe[0]-1.55)<1e-10);
  assert.deepEqual(rows[0].people.map(p=>p.id),[7]);
  assert.deepEqual(stationaryProbes(s,network,{x:200,y:80}),[]);
});

test('a queue keeps nearby post and tree positions from a full physics reply',()=>{
  const seen=[{id:3,gen:9}];
  const cars=[{id:{slot:3,generation:9},x:90.56,y:2682.517}];
  const post={centre:[89.43,70.98,-2684.69],detached:false,source:{part:22}};
  const tree={root:[94,73,2682.2],ordinal:17};
  const frame={traffic_sign_posts:{active:[post,{centre:[102,70,-2684]}]},trunks:{active:[tree]}};
  assert.deepEqual(queueObjects(frame,cars,seen),[
    {kind:'traffic_sign_posts',x:89.43,y:2684.69,z:70.98,detached:false,part:22},
    {kind:'trunks',x:94,y:2682.2,z:73,detached:undefined,part:17},
  ]);
  assert.equal(queueObjects({},cars,seen),undefined);
  assert.equal(queueObjects(frame,cars,[{id:3,gen:10}]),undefined);
  assert.equal(queueObjects(frame,cars,[]),undefined);
});

test('long waits record nearby walkers at the nose of a turning bus',()=>{
  const bus={id:{slot:87,generation:6},class:'bus',x:-465.31,y:2563.06,h:1.979};
  const walker={id:{slot:14,generation:10},x:-467.36,y:2570.68,height:62.36,level:0,state:'Walk',held:false};
  const poses=[walker,{...walker,x:-462},{...walker,y:2558},{...walker,y:2585}];
  const [pose]=queueDrivers({actors:[]},[bus],[{id:87,gen:6}],poses);
  assert.deepEqual(pose.walkers,[walker]);
  assert.equal(poses.length,4);
});

test('long waits follow a detached driver through release and never adopt a reused slot',()=>{
  const key=26*2**32+50+3;
  const r={actors:[{id:7,shove:[key],shove_count:0},{id:8,shove:[key],shove_count:1}]};
  const source={id:{slot:50,generation:26},class:'mpv',x:10,y:15,vx:0,vy:0};
  const seen=[{id:50,gen:26}];
  const moved={...source,loose:true,seated_after_crash:true,x:10.4,vx:-1.5};
  const drivers=liveDrivers({poses:[source]},{poses:[moved]});
  const [pose]=queueDrivers(r,drivers,seen);
  assert.deepEqual(pose.shoving,[8]);
  assert.equal(pose.x,10.4);
  assert.equal(pose.seated_after_crash,true);
  assert.deepEqual(queueDrivers(r,[{...source,id:{slot:50,generation:27}}],seen),
    [{id:50,gen:26,missing:true}]);
  assert.equal(source.x,10);
});

const car={id:{slot:69,generation:2},class:'hatch',x:20,y:1.55,h:Math.PI,vx:-10,vy:0};
const straight=lookout([[0,0],[12,0],[38,0],[60,0]]);

test('driver slows for a standing oncoming car and releases after it steers clear',()=>{
  const moving=straight(0,8,[car]);
  const stopped=straight(0,8,[{...car,vx:0}]);
  assert(moving.limit < stopped.limit && stopped.limit<8);
  assert(stopped.cars[0].conflicting);
  assert.equal(straight(0,8,[{...car,y:2.8}]).limit,Infinity);
  assert.equal(straight(0,8,[{...car,x:3.7,vx:0}]).limit,0);
  assert.equal(straight(25,4,[car]).limit,Infinity);
});

test('Slánská taxi queue on the bridge clears the nose only with vertical clearance',()=>{
  // The actual 81/35 encounter on the outbound C–B run in local track axes.
  const cab={matrix:[[],[],[],[0,161.04963,0,1]],primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
  const taxi={...car,id:{slot:35,generation:5},class:'taxi',x:3.268,y:-.53,h:-1.567,
    vx:0,vy:-.005,braking:true,level:1,height:166.42209,transform:{origin:[0,0,166.42220]}};
  const sight=(patch={},p=cab)=>straight(0,0,[{...taxi,...patch}],-.056,0,48000,[],true,p);
  const bridge=sight();
  assert.equal(bridge.limit,Infinity);
  assert.equal(bridge.otherDeck[0].id,35);
  for(const patch of [{height:161},{height:165.1},{height:null},{transform:null},{loose:true},
    {transform:{origin:[0,0,162]}}])assert.equal(sight(patch).limit,0);
  assert.equal(sight({},null).limit,0);
  assert.equal(sight({},{...cab,primitive:{Box:{}}}).limit,0);
  assert.equal(sight({x:18}).otherDeck.length,0);
  const below=y=>sight({height:y,transform:{origin:[0,0,y]}});
  assert.equal(below(154).limit,Infinity);
  assert.equal(below(156).limit,0);
  const ramp={...taxi,height:161.8,transform:{origin:[0,0,161.8]}};
  assert(straight(0,4,[ramp],0,0,48000,[],true,cab).emergency);
  assert(!straight(0,4,[taxi],0,0,48000,[],true,cab).emergency);
});

test('Most Legií allows the tram above an upright SUV only with both measured heights',()=>{
  // The actual 85/21 encounter on the approach to Národní divadlo in local rail axes.
  const cab={matrix:[[],[],[],[0,13.16093,0,1]],primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
  const transform={origin:[3.848,.301,7.83437],axes:[[0,1,0],[-1,0,0],[0,0,1]]};
  const suv={...car,id:{slot:21,generation:33},class:'suv',x:3.848,y:.301,h:1.70484,
    vx:0,vy:0,level:-1,height:7.83416,loose:false,braking:true,transform};
  const sight=patch=>straight(0,0,[{...suv,...patch}],.007,0,48000,[],true,cab);
  const bridge=sight({});
  assert.equal(bridge.limit,Infinity);
  assert.equal(bridge.otherDeck[0].id,21);
  for(const patch of [{height:10},{level:0},{loose:true},{class:'truck'},{class:'unknown'},
    {transform:null},{transform:{origin:transform.origin}},
    {transform:{...transform,origin:[3.848,.301,11]}},
    {transform:{...transform,origin:[5,.301,7.83]}},
    {transform:{...transform,axes:[[0,0,1],[0,1,0],[-1,0,0]]}}]){
    assert.equal(sight(patch).limit,0);
  }
  assert.equal(sight({x:18,transform:{...transform,origin:[18,.301,7.83]}}).otherDeck.length,0);
});

test('a queue below the bridge still has to clear the grade envelope as the cab approaches',()=>{
  const cab={matrix:[[],[],[],[0,13.16,0,1]],primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
  const scan=lookout([[0,0],[90,0]]);
  const road=(x,sign,level)=>({...car,id:{slot:x,generation:4},class:'suv',level,height:7.83,loose:false,
    x,y:.3,h:sign*Math.PI/2,vx:0,vy:0,braking:true,transform:{origin:[x,.3,7.83],axes:[[0,sign,0],[-sign,0,0],[0,0,1]]}});
  const read=(level,front=0)=>scan(front,0,[road(14,1,level),road(22,-1,level)],0,0,46000,[],true,cab,{clock:10});
  const unknown=read(null),below=read(-1);
  assert(unknown.box);
  assert.equal(below.box,null);
  assert(below.cars.some(c=>c.id===14 && c.conflicting));
  assert.equal(below.otherDeck.length,0);
  assert.equal(read(-1,10).otherDeck[0].id,14);
});

test('riders occupy the rails even when the four-wheel pose list is empty',()=>{
  for(const kind of ['bike','moto']){
    const rider={id:{slot:38,generation:5},kind,x:30,y:.49,h:-Math.PI/2,vx:0,vy:-4.7};
    const road=liveDrivers({poses:[],cycle_poses:[rider]});
    const sight=straight(0,8,road);
    assert.equal(sight.cars[0].kind,kind);
    assert(sight.limit<8 && sight.cars[0].conflicting);
    assert.equal(straight(0,4,[{...rider,h:0,vy:0,x:3.2,y:.5}]).limit,0);
    assert.equal(straight(0,8,[{...rider,h:0,vy:0,y:2.25}]).limit,Infinity);
  }
  assert.deepEqual(liveDrivers({poses:[car]}),[car]);
});

test('traffic time counts live decisions including creeping and an unfinished queue',()=>{
  const holds=trafficHolds();
  const cab={time:1,speed:0,name:'Biskupcova',distance:80,waiting:null,roadLimit:0};
  holds.add(cab,2);
  holds.add({...cab,time:2,speed:.42},2.2);
  holds.add({...cab,time:2.2,roadLimit:Infinity,rail:{limit:0}},3);
  assert.deepEqual(holds.summary(),{count:1,total_s:2,longest_s:2,before:'Biskupcova'});
  // Ordinary departure, an approaching platform, motion and a timetable
  // hold between stops must not extend or join traffic delays.
  holds.add({...cab,time:3,roadLimit:Infinity},4);
  holds.add({...cab,time:4,distance:7},5);
  holds.add({...cab,time:5,speed:.8},6);
  holds.add({...cab,time:92,name:'Ohrada',roadLimit:Infinity,waiting:10},93);
  holds.add({...cab,time:140,name:'Anděl'},290);
  assert.deepEqual(holds.summary(),{count:3,total_s:153,longest_s:150,before:'Anděl'});
  assert.throws(()=>holds.add(cab,0),/clock/);
});

test('a late restart on Senovážné must actually clear one metre',()=>{
  const moving=legWatch(0,23301.93);
  assert.equal(moving(149.8,23302.1,.68),null);
  assert.equal(moving(150,23302.367,1.02),null);
  assert.equal(moving(150.7,23303.2,1.35),null);
  assert.equal(moving(153,23305,1.9),null);
  const still=legWatch(0,30);
  assert.equal(still(149,30.2,.25),null);
  assert.match(still(150,30.2,.25),/metre/);
  const creep=legWatch(0,30);
  assert.equal(creep(150,30.2,.16),null);
  assert.match(creep(153,30.7,.17),/metre/);
});

test('a Motol queue can make progress for more than 1100 short control decisions',()=>{
  const moving=legWatch(116200,3968);
  for(let n=0;n<=1300;n++)assert.equal(moving(116200+.2*n,3968+.06*n),null);
  const stopped=legWatch(116200,3968);
  assert.equal(stopped(116349,3968.99),null);
  assert.match(stopped(116350,3968.99),/metre/);
  const crawling=legWatch(86400,0);
  for(let n=1;n<9;n++)assert.equal(crawling(86400+100*n,n),null);
  assert.match(crawling(87300,9),/15 simulated/);
  assert.throws(()=>crawling(86400,0),/clock/);
});

test('Spálená allows the released SUV but stops for the same car after it rolls back',()=>{
  // Same slot, driver and undamaged chassis. The centreline bends
  // slightly at the crosswalk. Keep the actual pose and yaw at each end.
  const scan=lookout([[-3276.15,2170.05],[-3236.91,2168.02],[-3151.74,2164.52]]);
  const driver={id:{slot:21,generation:32},class:'suv',loose:true,seated_after_crash:true,broken:0};
  const here=(x,y,h,vx,vy)=>scan(28.994,0,[{...driver,x,y,h,vx,vy}]);
  const stopped=here(-3234.24549,2165.37099,-.06664,.272925,-.016586);
  assert(stopped.limit>2 && !stopped.cars.some(c=>c.conflicting));
  const blocking=here(-3242.48118,2166.31326,.061206,-.016323,.000001);
  assert(blocking.cars.some(c=>c.conflicting));
  assert.equal(blocking.limit,0);
});

test('Jindřišská checks the actual resting lorry and both bogies before easing past',()=>{
  const path=[[-2770.51,2593.2],[-2694.01,2669.55],[-2683.09,2680.8],[-2674.17,2690.19],[-2620,2750]];
  const front=106.4;
  const box={primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
  const axes=[[-.030299,.999535,-.003321],[-.001185,.003286,.999994],[.999540,.030302,.001084]];
  const x=-2683.78204,y=2672.76073;
  const truck={id:{slot:10,generation:33},class:'garbage',x,y,h:1.6010997,
    vx:0,vy:0,angular_velocity:0,loose:true,braking:true,transform:{origin:[x,y,17.427],axes}};
  const scan=lookout(path);
  const check=(route=scan,body=truck,clock=5,previous=[],actors=[],speed=0,lead=box)=>
    route(front,speed,[body],0,0,48000,previous,true,lead,{clock,actors});
  const first=check();
  assert.equal(first.limit,0);
  assert.equal(check(scan,truck,6.99,first.cars).limit,0);
  assert.equal(check(scan,truck,7,first.cars).limit,.75);
  assert.equal(check(scan,truck,7,first.cars,[],1.4).limit,0);
  assert.equal(check(scan,truck,7,first.cars,[],0,null).limit,0);
  const shove=[{shove_count:1,shove:[33*2**32+13]}];
  assert.equal(check(scan,truck,7,first.cars,shove).limit,0);
  const marked={...truck,transform:{...truck.transform,origin:[x,y,17.4]}};
  assert.equal(check(scan,marked,7,first.cars).limit,0);
  const still=(body,route=scan)=>check(route,body,8,check(route,body).cars);
  assert.equal(still({...truck,braking:false}).limit,0);
  assert.equal(still({...truck,angular_velocity:.04}).limit,0);
  assert.equal(still({...truck,vy:.02}).limit,0);
  assert.equal(still({...truck,transform:null}).limit,0);
  const closer={...truck,y:y+.4,transform:{origin:[x,y+.4,17.427],axes}};
  assert.equal(still(closer).limit,0);
  const reversed=axes.map((a,i)=>i===0?a:a.map(v=>-v));
  assert.equal(still({...truck,transform:{...truck.transform,axes:reversed}}).limit,0);
  const bend=lookout([...path.slice(0,3),[-2671,2685],path.at(-1)]);
  assert.equal(still(truck,bend).limit,0);
});

test('Olšanská allows a slow pass beside the braked refuse truck only while its full profile clears',()=>{
  const path=[[-133.97,2623.26],[231.34,2713.24]];
  const front=225.7822;
  const box={primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
  const axes=[[.58784647,.80859412,.02474008],[-.80880671,.58807022,-.00226141],
    [-.01637746,-.01868058,.99969136]];
  const x=94.303327,y=2673.643232;
  const truck={id:{slot:109,generation:5},class:'garbage',x,y,h:.94218,
    vx:-.00307205,vy:-.00312364,angular_velocity:-.000128,loose:false,braking:true,broken:0,
    transform:{origin:[x,y,70.891],axes}};
  const scan=lookout(path);
  const check=(body=truck,clock=5,previous=[],speed=0,route=scan)=>
    route(front,speed,[body],0,1,48000,previous,true,box,{clock,actors:[]});
  const first=check();
  assert.equal(first.limit,0);
  assert.equal(check(truck,6.99,first.cars).limit,0);
  const pass=check(truck,7,first.cars);
  assert.equal(pass.limit,.75);
  assert.equal(pass.cars[0].conflicting,false);
  const still=body=>check(body,8,check(body).cars).limit;
  assert.equal(check(truck,7,first.cars,1.2).limit,0);
  assert.equal(check({...truck,id:{...truck.id,generation:6}},7,first.cars).limit,0);
  assert.equal(still({...truck,braking:false}),0);
  assert.equal(still({...truck,loose:true}),0);
  assert.equal(still({...truck,broken:1}),0);
  assert.equal(still({...truck,vy:.003}),0);
  assert.equal(still({...truck,angular_velocity:.05}),0);
  assert.equal(still({...truck,transform:null}),0);
  const closer={...truck,x:x-.048,y:y+.194,transform:{origin:[x-.048,y+.194,70.891],axes}};
  assert.equal(still(closer),0);
  const bend=lookout([path[0],[90,2678.4],[100,2678.4],path[1]]);
  const curved=check(truck,7,first.cars,0,bend);
  assert.equal(curved.cars[0].conflicting,true);
  assert.equal(curved.limit,check(truck,5,[],0,bend).limit);
});

test('Biskupcova permits a crawl only past a braked compact car on a straight with clearance',()=>{
  const path=[[173.82,3383.27],[195.53,3318.31],[209.55,3278.05],[288.92,3038.11]];
  const front=Math.hypot(21.71,64.96)+6.437;
  const tram={primitive:{Box:{half:[5.1,1.57,1.25]}}};
  const hatch={...car,id:{slot:33,generation:10},loose:true,braking:true,
    x:196.310072,y:3306.610757,h:-.79276294,vx:-.002925,vy:.001663,angular_velocity:.000002,
    transform:{axes:[null,null,[-.021772,.011012,.999702]]}};
  const scan=lookout(path);
  const first=scan(front,0,[hatch],0,0,48000,[],true,tram);
  assert.equal(first.limit,0);
  const pass=(change={},speed=0,previous=first.cars,route=scan,lead=tram)=>
    route(front,speed,[{...hatch,...change}],0,0,48000,previous,true,lead);
  assert.equal(pass().limit,.75);
  assert.equal(pass({},.7).limit,.75);
  assert.equal(pass({},1.3).limit,0);
  assert.equal(pass({x:hatch.x+.09}).limit,0);
  assert.equal(pass({class:'estate'}).limit,0);
  assert.equal(pass({loose:false}).limit,0);
  assert.equal(pass({braking:false}).limit,0);
  assert.equal(pass({vx:.04}).limit,0);
  assert.equal(pass({angular_velocity:.004}).limit,0);
  assert.equal(pass({transform:null}).limit,0);
  assert.equal(pass({id:{slot:33,generation:11}}).limit,0);
  assert.equal(pass({},0,first.cars,scan,null).limit,0);
  const bend=lookout([path[0],path[1],[200.5,3304.04],[215,3294]]);
  assert.equal(pass({},0,first.cars,bend).limit,0);
});

test('keep braking as a bus swings back across the line before Krematorium Motol',()=>{
  const scan=lookout([[0,0],[100,0]]);
  const read=(x,y,h,vx,vy,yaw)=>scan(0,8,[{...car,class:'bus',x,y,h,vx,vy,
    angular_velocity:yaw}],0,0,43950,[],true,null,{clock:0,last:null});
  const first=read(50.78,-2.43,Math.acos(.68),1.5,4.12,.52);
  const crossing=read(41.36,2.74,Math.acos(.13),-1.19,4.22,.52);
  const away=read(29.11,7.03,Math.acos(-.48),-3.42,2.71,.52);
  const back=read(1.17,7.44,-2.98,-3.62,-2.32,.51);
  assert(first.limit<7.5 && first.limit>5);
  assert(crossing.limit<first.limit && away.limit<crossing.limit);
  assert.equal(back.limit,0);
  assert.equal(read(1.17,7.44,-2.98,0,0,0).limit,8);
  assert.equal(read(18,9,Math.PI,-3,0,.03).limit,8);
});

test('before Újezd a yielding sedan can turn back towards a stationary cab',()=>{
  const sedan={...car,class:'sedan',y:-3.1,h:Math.acos(-.15),vx:0,braking:true};
  const read=(x,changes)=>straight(0,0,[{...sedan,x,...changes}],0,0,48000,[],true,null,{clock:10});
  assert.equal(read(7.2).limit,0);
  assert(read(10).limit>0);
  assert.equal(read(5.1,{y:.12,h:Math.acos(-.55),vx:-.88,vy:1.46,braking:false}).limit,0);
  assert(read(7.2,{y:3.1}).limit>0);
  assert(read(7.2,{y:-4.6}).limit>0);
});

test('Opletalova keeps the cab clear of a displaced truck and the bike beside it',()=>{
  const path=[[-2243.78,2949.19],[-2236.61,2949.97],[-2225.38,2950.07],
    [-2215.11,2948.69],[-2206.81,2946.46],[-2198.33,2943.04],[-2190.15,2938.94]];
  const scan=lookout(path);
  const truck={id:{slot:66,generation:39},class:'garbage',x:-2212.33,y:2946.1,
    h:1.378,vx:0,vy:0,braking:true,loose:true};
  const bike={id:{slot:17,generation:19},class:'bike',x:-2214.2,y:2949.1,
    h:-.19,vx:0,vy:0,braking:true};
  const check=(front,speed,vehicles,wet=0)=>scan(front,speed,vehicles,
    .004,wet,45000,[],true,null,{clock:0,last:null});
  const stop=25.75-3.5; // 3.5 m short of the observed halt
  for(const wet of [0,1]){
    assert.equal(check(stop,0,[truck,bike],wet).limit,0);
    assert.equal(check(stop,2,[truck],wet).limit,0);
    assert(check(stop-4,0,[truck],wet).limit>0);
    assert(check(stop,0,[{...truck,loose:false},bike],wet).limit>0);
    assert(check(stop,0,[{...truck,y:2961}],wet).limit>0);
    assert(check(stop,0,[bike],wet).limit>0);
  }
});

test('before Kněžská luka a crossing bus needs room beyond its parked nose',()=>{
  const scan=lookout([[2407.41,3569.79],[2350.26,3580.67],[2338.77,3582.4],
    [2331.63,3583.21],[2025.42,3610.21]]);
  const bus={...car,id:{slot:3,generation:1},class:'bus',x:2321.181304,y:3588.487541,
    h:-.907699,vx:0,vy:0,braking:true};
  const here=(front,obstacle)=>scan(front-17513.22363,0,[{...bus,...obstacle}],0,0,48000,[],true,null,{clock:10});
  // At this position there used to be over seven metres of
  // apparent free travel left, yet the rear would still hit the cab.
  const hold=17586;
  assert.equal(here(hold,{}).limit,0);
  assert.equal(here(hold,{x:2324.43,y:3584.48,h:-.87,vx:1.82,vy:-2.1}).limit,0);
  assert.equal(here(hold,{x:2327.26,y:3580.25,h:-1.084}).limit,0);
  assert(here(hold,{x:2328.9,y:3574.4,h:-1.16}).limit>0);
  assert(here(17562,{}).limit>0);
  assert(here(hold,{class:'hatch'}).limit>0);
});

test('a hatchback pushed off the traffic list is still in the way on Spálená',()=>{
  const mini={id:{slot:37,generation:34},class:'mini',x:3.4,y:.85,h:0,vx:0,vy:0,loose:true};
  const retired={...mini,loose:false,x:18}, earlier={...mini,id:{slot:37,generation:30},x:50};
  const motion={poses:[mini,{...mini,loose:false,x:13},{...mini,id:null}]};
  const traffic={poses:[]};
  const road=liveDrivers(traffic,motion);
  assert.deepEqual(road,[mini]);
  assert.equal(straight(0,4,road).limit,0);
  assert.deepEqual(liveDrivers({poses:[earlier,retired]},motion),[earlier,mini]);
  const network=[{ref:'9',pts:[[0,0],[20,0],[20,10],[0,10],[0,0]]}];
  const train={id:91,line:0,station:45,speed:0,dwell:0,parts:[{},{x:0,y:8},{}],
    shove:[146028888104],shove_count:1};
  const s={trams:{runtime:{actors:[train],lines:network}},motion};
  const [probe]=stationaryProbes(s,network,{x:1,y:0});
  assert.deepEqual(probe.detached.map(p=>[p.id,p.pushed]),[[mini.id,true]]);
  train.shove_count=0;
  assert.equal(stationaryProbes(s,network,{x:1,y:0})[0].detached[0].pushed,false);
});

test('ease off before overtaking a braking rider who may turn across the track',()=>{
  const rider={id:{slot:25,generation:11},kind:'moto',x:19,y:-3.22,h:0,vx:6.4,vy:0,braking:true};
  const careful=straight(0,8,[rider]);
  assert(careful.limit<6.4 && !careful.emergency && careful.cars[0].caution);
  assert(!careful.cars[0].conflicting);
  for(const clear of [{vx:0},{y:3.2},{y:-5.2},{vy:-.3},{braking:false}]){
    assert.equal(straight(0,8,[{...rider,...clear}]).limit,Infinity);
  }
  const approach={...rider,x:13.91,y:-2.68,h:.16,vx:4.01,vy:1.08};
  assert(straight(0,7.96,[approach]).cars[0].conflicting);
  const turn={...rider,x:11.91,y:-2.23,h:.17,vx:2.09,vy:.92,angular_velocity:.24};
  assert(straight(0,7.77,[turn]).emergency);
  assert(!straight(0,3.1,[turn]).emergency);
});

test('a braking estate starts to turn across the track at Arbesovo náměstí',()=>{
  const estate={...car,class:'estate',x:35.48,y:3.1,vx:-4.59,vy:.032,braking:true};
  const careful=straight(0,3.8,[estate]);
  assert.equal(careful.limit,4.35);
  assert(!careful.cars[0].conflicting);
  const crossing={...estate,x:16.12,vy:-.275,angular_velocity:.22};
  const turning=straight(0,6.29,[crossing]);
  assert(turning.cars[0].sweep);
  assert(turning.limit<careful.limit);
  for(const clear of [{vx:0,vy:0},{vy:.5},{y:-3.1},{braking:false}]){
    assert.equal(straight(0,5,[{...estate,...clear}]).limit,Infinity);
  }
});

const pickupApproach=lookout([[328.6,3458.96],[191.52,3420.3],[187.04,3418.47],
  [184.96,3417.27],[181.84,3414.95],[180.24,3413.46],[177.28,3409.96],
  [174.63,3405.45],[173.63,3403.07],[172.57,3399.26],[172.12,3396.33],[172,3393.01]]);
const opApproach=lookout([[-2121.03,2905.71],[-2195.54,2945.3],[-2205.59,2949.43],
  [-2212.7,2951.43],[-2225.17,2953.27],[-2236.76,2953.15],[-2244.85,2952.34]]);

function cornerScan(scan,front,speed,car,d=0){
  const c={...car,x:car.x+d*Math.cos(car.h),y:car.y+d*Math.sin(car.h)};
  return scan(front,speed,[c],0,0,43950,[],true,null,{clock:0,last:null});
}
const pickup={id:{slot:65,generation:3},class:'pickup',x:180.05465,y:3418.65890,
  h:2.123816,vx:-.0493,vy:.0531,angular_velocity:.007,braking:true};
const crossingBus={id:{slot:23,generation:30},class:'bus',x:-2207.42006,y:2956.87619,
  h:.606586,vx:-.00077,vy:.00243,angular_velocity:-.00089};

test('account for the entire pickup and the swing of the nose past Ohrada',()=>{
  const read=(d,speed=0)=>cornerScan(pickupApproach,150.78,speed,pickup,d);
  assert.equal(read(0).limit,0);
  assert.equal(read(0,2.31).emergency,true);
  // Even the correct length projected at the nearest tangent misses
  // the rear corner of this vehicle a further 45 cm along its road.
  const tail=read(.45);
  assert.equal(tail.cars[0].bend,true);
  assert.equal(tail.limit,0);
  assert.equal(tail.emergency,false);
  assert(read(1.25).limit>0);
});

test('hold for the tail of the bus on Opletalova until the 15T fits on the bend',()=>{
  const read=d=>cornerScan(opApproach,91.68,0,crossingBus,d);
  assert.equal(read(0).limit,0);
  assert.equal(read(.25).cars[0].bend,true);
  assert.equal(read(.25).limit,0);
  assert(read(1).limit>0);
});

const ohradaCorner=lookout([[191.52,3420.3],[187.04,3418.47],[184.96,3417.27],
    [181.84,3414.95],[180.24,3413.46],[177.28,3409.96],[174.63,3405.45],
    [173.63,3403.07],[172.57,3399.26],[172.12,3396.33],[172,3393.01]]);

test('leave the oncoming SUV space to cross the bend between Ohrada and Biskupcova',()=>{
  const suv={...car,id:{slot:51,generation:9},class:'suv',x:177.87,y:3407.83,
    h:.108,vx:0,vy:0,braking:true};
  const scan=(front,speed,obs={})=>ohradaCorner(front,speed,[{...suv,...obs}],
    -.0126,0,43950,[],true,null,{clock:0,last:null});
  const stopped=scan(9.95,0);
  assert(stopped.cars[0].parallel>-.7 && stopped.cars[0].conflicting);
  assert.equal(stopped.limit,0);
  assert.equal(scan(9.95,2.17).limit,0);
  assert(!stopped.emergency);
  assert(scan(0,0).limit>0);
  assert(scan(9.95,0,{x:176.64,y:3421.26,h:1.75}).limit>0);
  assert(scan(9.95,0,{loose:true}).limit>0);
});

test('leave the turn off Ohrada clear while a hatch is entering from the right',()=>{
  const scan=ohradaCorner;
  const first={...car,x:155.421,y:3412.316,h:-.853,vx:3.67,vy:-3.37,angular_velocity:.452};
  const next={...first,x:160.636,y:3409.519,h:-.364,vx:4.762,vy:-1.410,angular_velocity:.313};
  const read=(x,speed,c)=>scan(x,speed,[c],-.0126,0,43950,[],true,null,{clock:0,last:null});
  const a=read(5.28,3.72,first),b=read(9.77,3.73,next);
  assert(a.limit>2 && a.limit<3.45);
  assert(b.limit<a.limit && b.limit<2.);
  assert.equal(a.emergency||b.emergency,false);
  assert(read(9.77,3.73,{...next,vx:0,vy:0,angular_velocity:0}).limit>3.73);
});

test('leave the oncoming taxi space to turn off Senovážné náměstí',()=>{
  const scan=lookout([[0,0],[100,0]]);
  const taxi={...car,id:{slot:88,generation:8},class:'taxi',x:27,y:.54,h:Math.PI,vx:-.27,vy:0};
  const read=(x,speed,road)=>scan(x,speed,[road],0,0,43950,[],true,null,{clock:0,last:null});
  const far=read(0,0,taxi),turn=read(12,4.68,taxi),wait=read(14,0,taxi);
  assert(far.limit>3);
  assert.equal(turn.limit,0);
  assert.equal(turn.emergency,false);
  assert.equal(wait.limit,0);
  assert(read(14,0,{...taxi,y:3.85,h:1.04,vx:1,vy:2}).limit>0);
  assert(read(14,0,{...taxi,h:0,vx:0}).limit>0);
});

test('the queue above Slánská cannot reserve the track underneath the bridge',()=>{
  // The actual 81/39/17 queue in the leading section's local axes.
  // At 9.5 m the 14% grade envelope still overlaps the motorbike.
  const scan=lookout([[0,0],[90,0]]);
  const bike={...car,id:{slot:39,generation:5},class:'moto',x:9.48,y:1.55,h:-1.56847,
    vx:0,vy:-.00635,level:1,height:166.46518,transform:{origin:[0,0,166.46518]}};
  const far={...car,id:{slot:17,generation:6},x:25.7,y:-.67,h:1.57571,
    vx:0,vy:-.00259,level:1,height:166.45727,transform:{origin:[0,0,166.46063]}};
  const read=(x,clock,last=null,patch={})=>{
    const lead={matrix:[[],[],[],[x-5.1,161.40656-.046*x,0,1]],
      primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}}};
    return scan(x,0,[{...bike,...patch},{...far,...patch}],-.05265,0,45375,[],true,lead,{clock,last});
  };
  const lower=read(0,40,null,{level:0});
  assert.equal(lower.limit,0);
  assert(lower.box);
  const approach=read(0,42,lower.box);
  assert.equal(approach.box,null);
  assert(approach.limit>0 && approach.limit<4);
  assert(approach.cars.some(c=>c.id===39 && c.conflicting));
  assert.equal(approach.otherDeck.length,0);
  assert.equal(read(6,45).otherDeck[0].id,39);
  for(const patch of [{level:null},{height:161.8},{transform:null},{loose:true}]){
    assert.equal(read(0,40,null,patch).limit,0);
  }
});

test('wait outside both lanes of a queued crossing before Slánská',()=>{
  // The head of the queue had to cross at 505 m. A stop at 517 m
  // left the middle car across its lane, with a taxi blocking the cab.
  const scan=lookout([[0,0],[470,0],[504,0],[536,0],[625,0]]);
  const near={...car,x:510.4,y:1.6,h:-Math.acos(.3),vx:.7,vy:-2.7};
  const far={...car,id:{slot:13,generation:2},x:521.2,y:1.4,h:Math.acos(.3),vx:.3,vy:1.2};
  const read=(x,speed,cars,clock,last=null)=>scan(x,speed,cars,0,0,48000,[],true,null,{clock,last});
  const first=read(495,4.5,[far,near],29192.8);
  assert(first.box && first.box.entry===near.x && first.box.exit===far.x);
  assert(first.limit<3);
  assert.equal(first.emergency,false);
  const queued={...far,x:519,y:-2.6,h:Math.acos(.7),vx:0,vy:0};
  const still=read(501,0,[queued],29197.6,first.box);
  assert.equal(still.limit,0);
  assert.equal(read(501,0,[],29198.8,still.box).limit,0);
  assert.equal(read(501,0,[],29199.3,still.box).limit,Infinity);
  assert.equal(read(501,0,[queued],29200).box,null);
  assert.equal(read(501,0,[near,{...queued,h:near.h}],29200).box,null);
  assert.equal(read(516,0,[queued],29200,still.box).box,null);
});

test('check both directions of crossing traffic and a departing lane',()=>{
  for(const sign of [-1,1]){
    const cut={...car,x:14,y:4*sign,h:-sign*Math.PI/2,vx:0,vy:-3.5*sign};
    assert(straight(0,7,[cut]).limit < 7);
    assert.equal(straight(0,7,[{...cut,vy:3.5*sign}]).limit,Infinity);
  }
  assert(straight(0,7,[{...car,x:28,h:0,vx:9}]).limit>7);
});

test('brake for the next estate across the tracks between Švandovo and Újezd',()=>{
  // The turning sedan cleared the rail at 127551.01. The following
  // estate, moving across at 5.1 m/s, would stop with its tail in the way.
  for(const sign of [-1,1]){
    const estate={...car,class:'estate',x:13.2,y:sign*7.9,h:-sign*1.36,vx:1.1,vy:-sign*5.1};
    const early=straight(0,5.1,[estate]);
    assert(early.limit<5.1 && early.cars[0].conflicting);
    const later={...estate,x:10.9,y:sign*5.3};
    const late=straight(0,5.7,[later]);
    assert(late.emergency);
    assert.deepEqual(driverStep({speed:5.7,road:late.limit,emergency:true}),
      {throttle:-1,ticks:6,handbrake:true});
    const clear=straight(0,5.7,[{...later,vy:sign*5.1}]);
    assert(!clear.emergency && clear.limit===Infinity);
    const parallel=straight(0,5.7,[{...later,h:Math.PI,vx:-6,vy:0}]);
    assert(!parallel.emergency && parallel.limit===Infinity);
    assert(!straight(0,0,[{...later,y:0}]).emergency);
  }
});

test('the tram still occupies the crossing one second after the nose reaches it',()=>{
  const sedan={...car,class:'sedan',x:8.2,y:-12,h:Math.PI/2,vx:0,vy:4.3};
  const alert=straight(0,4.4,[sedan],-.008);
  assert(alert.cars[0].conflicting && !alert.emergency && alert.limit<4);
  assert.equal(straight(0,4.4,[{...sedan,vy:1}]).limit,Infinity);
  const close={...sedan,x:3.62,y:-6.45,h:Math.acos(-.08),vx:.56,vy:4.04};
  assert(straight(0,3.83,[close],-.008).emergency);
  // A driver reaching only the side of the tram merits caution, not a
  // rail brake. If a car will enter the nose envelope, use the latter.
  assert(!straight(0,3.83,[{...close,y:-8.5}],-.008).emergency);
});

test('hold service braking as a hatch straightens onto the opposite track',()=>{
  const hatch={...car,x:14.40,y:2.46,h:-Math.acos(-.97),vx:-5.58,vy:1.06,angular_velocity:.28};
  const road=straight(0,4.91,[hatch],-.001);
  assert(road.limit<2 && !road.emergency && road.cars[0].conflicting);
  for(const changed of [{vy:-.8},{braking:true},{y:2.11},{x:9},{vy:.1}]){
    assert(straight(0,4.91,[{...hatch,...changed}],-.001).emergency);
  }
  assert.equal(straight(0,4.0,[{...hatch,y:2.8,h:Math.acos(-.99)}]).limit,Infinity);
});

test('anticipate an oncoming turn and hold the brake across marginal samples',()=>{
  const suv={...car,class:'suv',x:31.6,y:5.72,h:Math.acos(-.99),
    vx:-4.6,vy:-.53,angular_velocity:.19,braking:true};
  const early=straight(0,7.91,[suv],.009);
  assert(early.limit<4.5 && !early.emergency);
  assert.equal(straight(0,7.91,[{...suv,angular_velocity:0,vy:0}],.009).limit,Infinity);
  const first={...suv,x:20.15,y:4.44,h:Math.acos(-.89),vx:-2.22,vy:-1.79,
    angular_velocity:.42,braking:false};
  const hard=straight(0,7.41,[first],.008,0,47475);
  assert(hard.emergency && hard.cars[0].brakeNow);
  const next={...first,x:16.58,y:3.56,h:Math.acos(-.78),vx:-2.10,vy:-2.57,
    angular_velocity:.53};
  const another={...next,id:{slot:69,generation:3}};
  const frame=(car,speed)=>straight(0,speed,[car],.008,0,47475,hard.cars);
  // No gap at the intermediate heading. With slightly less speed
  // only the previous emergency application needs to be sustained.
  assert(frame(next,6.20).emergency);
  assert(!frame(another,5.55).emergency);
  assert(frame(next,5.55).emergency);
  assert(!frame(next,5.25).emergency);
});

test('keep off power between a turning SUV and a second vehicle from the same street',()=>{
  // Readings taken on the Arbesovo – Švandovo run. The first rear
  // bumper moves clear while the van behind is still approaching.
  const suv={...car,class:'suv',x:10.9,y:2.7,h:Math.acos(-.99),
    vx:-5.7,vy:.5,angular_velocity:.16};
  const van={...car,class:'van',x:22.2,y:-5,h:Math.acos(-.21),vx:-.3,vy:1.2};
  for(const [x,y,vx,vy,cos] of [[22.2,-5,-.3,1.2,-.21],[20.4,-4.5,-.3,1.1,-.22],
    [18.7,-4.1,-.4,1.4,-.24],[16.7,-3.4,-.7,1.9,-.27]]){
    const traffic=[suv,{...van,x,y,vx,vy,h:Math.acos(cos)}];
    const sight=straight(0,4.1,traffic,-.007);
    assert(!sight.emergency);
    const step=driverStep({speed:4.1,front:8320,distance:225,handle:0,
      grade:-.007,limits:[[0,50]],road:sight.limit});
    assert(step.throttle<=0,'power before the following van clears');
  }
  assert.equal(straight(0,4.1,[suv],-.007).limit,Infinity);
});

test('stay off power while a fast turn curls back towards the opposite rail',()=>{
  const rider={...car,kind:'bike',class:'bike',vx:-4.2,vy:2.4,x:12.9,y:4.7,
    h:Math.acos(-.8),angular_velocity:1.31};
  const scan=straight(0,2.5,[rider]);
  assert(scan.cars[0].caution && !scan.emergency);
  assert(scan.limit<=2.5);
  assert.equal(straight(0,2.5,[{...rider,angular_velocity:.06}]).limit,Infinity);
  const back={...rider,x:7.05,y:5.16,vx:-4.16,vy:-1.62,h:-Math.acos(-.976)};
  assert(straight(0,3.3,[back]).emergency);
  assert(!straight(0,2.25,[back]).emergency);
});

test('allow for a hesitant driver resuming a crossing at Národní divadlo',()=>{
  const creep={...car,x:32,y:-10.4,h:Math.PI/2,vx:0,vy:1.28};
  const early=straight(0,8,[creep]);
  assert(early.cars[0].caution && early.limit<7.3 && !early.emergency);
  assert.equal(straight(0,8,[{...creep,vy:0}]).limit,Infinity);
  assert.equal(straight(0,8,[{...creep,vy:-1.3}]).limit,Infinity);
  assert(straight(0,7.9,[{...creep,x:23.76,y:-8.96,vy:2.47}]).emergency);
});

test('leave a service braking margin for a passing car signalling a cut-in at Újezd',()=>{
  const suv={...car,class:'suv',x:10.3,y:-3.1,h:0,vx:9.8,vy:0,braking:true};
  const signal=straight(0,8,[suv]);
  assert(signal.limit>4 && signal.limit<6.2 && !signal.emergency);
  assert(signal.cars[0].caution && !signal.cars[0].conflicting);
  const dark={...suv,braking:false};
  const next=straight(0,7.9,[dark],0,0,48000,signal.cars);
  assert(next.limit<6.2);
  assert.equal(straight(0,7.9,[dark],0,0,48000,next.cars).limit,Infinity);
  const changed={...dark,id:{...dark.id,generation:3}};
  assert.equal(straight(0,8,[changed],0,0,48000,signal.cars).limit,Infinity);
  for(const clear of [{x:6},{vx:0},{y:3.1},{y:-3.7},{vy:-.3},{braking:false}]){
    assert.equal(straight(0,8,[{...suv,...clear}]).limit,Infinity);
  }
  const turn={...suv,x:15.5,y:-2.91,h:.06,vy:.6,angular_velocity:.21};
  assert(straight(0,7.6,[turn]).emergency);
  assert(!straight(0,4.7,[turn]).emergency);
});

test('service brake for the overtaking MPV while its tail is still pulling away',()=>{
  const mpv={...car,class:'mpv',x:7.40,y:-3.10,
    h:Math.acos(.994),vx:9.74,vy:1.28,angular_velocity:.154};
  const sight=straight(0,3.62,[mpv]);
  assert(sight.limit<1.6 && sight.cars[0].sweep && !sight.emergency);
  for(const changed of [{vx:3.9},{braking:true},{angular_velocity:.49},{x:4}]){
    assert(straight(0,3.62,[{...mpv,...changed}]).emergency);
  }
});

test('the same obstruction on wet rails can require the emergency input sooner',()=>{
  const stalled={...car,x:16,y:0,vx:0};
  assert(!straight(0,5,[stalled],0,0).emergency);
  assert(straight(0,5,[stalled],0,1).emergency);
  assert(!straight(0,5,[{...stalled,y:3.3}],0,1).emergency);
});

test('follow the rails round a corner and ignore cars on their tangent',()=>{
  const turn=lookout([[0,0],[10,0],[10,0],[10,65]]);
  const cutting={...car,x:10,y:14,h:Math.PI/2,vx:0,vy:0};
  // A car parked on the approach tangent is clear. A car moving
  // towards the exit at 10 m/s crosses just behind the cab after 1 s.
  const result=turn(7,7,[cutting,{...car,vx:0}]);
  const entering=turn(7,7,[car]);
  assert(entering.cars[0].conflicting && !entering.emergency);
  assert.equal(turn(7,7,[{...car,vx:10,h:0}]).limit,Infinity);
  assert.equal(result.cars.length,1);
  assert.equal(result.cars[0].ahead,17);
  assert(result.limit < 7);
  assert.equal(turn(7,7,[]).limit,Infinity);
});

test('a left turn can come to a halt before the tail clears the east end of the bridge',()=>{
  const samples=[
    // Measured front gap, lateral offset, heading cosine, along/across speeds, yaw rate.
    [10.33,-3.97,.99,4.31,.90,.33],
    [10.38,-2.01,.84,3.24,3.05,.59],
    [9.34,.54,.55,1.78,4.06,.56],
    [8.03,2.13,.40,.66,1.90,.12],
    [6.18,2.42,.39,0,0,0],
  ];
  for(const [x,y,cos,vx,vy,angular_velocity] of samples){
    const suv={...car,class:'suv',x,y,h:Math.acos(cos),vx,vy,angular_velocity};
    const normal=straight(0,3.7,[suv]);
    const hill=straight(0,3.7,[suv],-.055);
    assert(hill.cars[0].conflicting);
    assert(hill.limit<3.7 && hill.limit<=normal.limit);
    assert.equal(straight(0,3.7,[{...suv,y:4.7}]).limit,Infinity);
  }
});

// Dry low-speed approximation. Decisions must work across many input
// intervals, including a restart while the lever is still in full brake.
function approach(grade,speed,handle,distance,limits){
  let peak=0,front=0;
  for(let n=0;n<550;n++){
    const {throttle,ticks}=driverStep({front,distance,speed,handle,grade,limits,road:Infinity});
    for(let i=0;i<ticks;i++){
      const delta=(throttle===0 || handle*throttle<0 ? 3.5 : 1.4)/60;
      handle+=Math.min(delta,Math.max(-delta,throttle-handle));
      const accel=(handle*(handle>0 ? 58000 : 68000)-1500-5*speed**2)/48000-9.81*grade;
      if(speed>0 || handle>0)speed=Math.max(0,speed+accel/60);
      front+=speed/60;
      distance-=speed/60;
      if(front>=limits.at(-1)[0])peak=Math.max(peak,speed*3.6);
    }
    if(speed===0 && distance<8)return {peak,distance};
  }
  assert.fail('driver stopped short or failed to brake');
}

test('observe the 15 km/h restriction through steep descents and rolling restarts',()=>{
  for(const grade of [-.061,-.053,-.035,-.012,0,.033]){
    const {peak,distance}=approach(grade,2.68,-1,134.8,[[0,15]]);
    assert(peak>12 && peak<15,`peak ${peak} km/h at grade ${grade}`);
    assert(Math.abs(distance)<2.1,`gap ${distance} at grade ${grade}`);
  }
});

test('anticipate the drop to 15 km/h before a curve and settle at the platform',()=>{
  const {peak,distance}=approach(-.035,8,0,124,[[0,50],[48,15]]);
  assert(peak<15 && Math.abs(distance)<2.1);
});

// The occupied line can turn under a side-on vehicle. The straight
// tangent from the driver's window alone would miss this one.
test('brake for a crossing after a curve, clear parallel and trailing stock',()=>{
  const scan=railLookout([[0,0],[20,0],[20,0],[20,80]]);
  const tram=(id,x,y,angle=0)=>({id,speed:8,
    parts:[10.45,0,-10.45].map(d=>({x:x+d*Math.cos(angle),y:y+d*Math.sin(angle),angle}))});
  const car=tram(3,-15.55,0);
  const crossing=tram(9,8,7);
  const rail=scan(0,car,[car,crossing]);
  assert.equal(rail.id,9);
  assert.equal(rail.gap,25);
  assert(rail.limit<car.speed && rail.limit>0);
  assert(scan(0,car,[crossing],-.044,1).limit<rail.limit);
  assert.equal(scan(0,car,[car,tram(5,-62,0),tram(8,23,36,Math.PI/2)]),null);
  const stopped=scan(0,car,[car,tram(10,18,0)]);
  assert(stopped.emergency && stopped.limit===0);
});

test('hold the lower EMA limit while the rear is leaving a bend',()=>{
  const ahead={front:50,distance:250,speed:4,handle:0,grade:0,limits:[[0,15],[45,50]],road:Infinity};
  assert.equal(driverStep({...ahead,ceiling:15/3.6}).throttle,-1);
  assert.equal(driverStep({...ahead,ceiling:50/3.6}).throttle,1);
});

test('dispatch sheets start and finish on different platforms and keep both Žižkov calls',()=>{
  const line={ref:'9',pts:[[0,0],[3,4],[12,4]],stops:Array.from({length:76},(_,n)=>[n,'',''])};
  for(const [i,name,side] of [[0,'Sídliště Řepy','C'],[37,'Spojovací','B'],[38,'Spojovací','A'],[75,'Sídliště Řepy','L']])line.stops[i]=[i,name,side];
  for(const [i,side] of [[29,'D'],[30,'B'],[45,'A'],[46,'C']])line.stops[i]=[i,'Nákladové nádraží Žižkov',side];
  for(const [direction,first] of [['out',0],['back',38]]){
    const sheet=schedule(line,direction);
    assert.equal(sheet.first,first);
    assert.equal(sheet.length,14);
    assert.deepEqual(sheet.stops,line.stops.slice(first,first+38));
  }
  line.stops[45][2]='C';
  line.stops[46][2]='A';
  assert.throws(()=>schedule(line,'back'));
  line.stops[45][2]='A';
  assert.throws(()=>schedule(line,'back'));
  assert.doesNotThrow(()=>schedule(line,'out'));
});

test('track report uses each sealed section and flags a jump independently of the grade',()=>{
  const flags=[];
  const profile=railProfile(5,(kind,data)=>flags.push([kind,data]));
  const frame=(base,tip=0)=>({trams:{runtime:{actors:[{id:5,halt:2,speed:5}],
    physics:{frozen:[{id:5,parts:[0,.42,.84+tip].map(h=>({matrix:[[1,.04],[],[],[0,base+h]]}))}]}}}});
  profile.observe(frame(2),135);
  profile.observe(frame(2.16),139);
  assert.equal(flags.length,0);
  assert(profile.stats.maxGrade>.04 && profile.stats.maxGrade<.041);
  profile.observe(frame(2.24,2.1),141);
  assert.equal(flags.length,1);
  assert.equal(flags[0][0],'check-rail');
  assert.equal(profile.stats.metres,6);
  assert.equal(profile.stats.maxSpeed,5);
  assert.throws(()=>profile.observe(frame(10),171),/position change/);
  assert.throws(()=>profile.observe(frame(NaN),142),/elevation/);
});

test('bogie readings retain grade sign, section and independent calls with the same name',()=>{
  const report=railProfile(9,()=>{});
  function at(halt,front,grades){
    const parts=grades.map(g=>({matrix:[[1,Math.sin(Math.atan(g))],[],[],[0,18]]}));
    report.observe({trams:{runtime:{actors:[{id:9,speed:5,halt}],physics:{frozen:[{id:9,parts}]}}}},front);
  }
  at(29,100,[-.072,.048,0]);
  at(29,102,[0,.02,.026]);
  at(30,104,[.01,0,.056]);
  const {sections,maxSectionGrade}=report.stats;
  assert.equal(sections[29].samples,2);
  assert.equal(sections[29].front,100);
  assert.equal(sections[29].part,0);
  assert(Math.abs(sections[29].grade+.072)<1e-8);
  assert.equal(sections[30].part,2);
  assert(Math.abs(sections[30].grade-.056)<1e-8);
  assert.equal(maxSectionGrade,-sections[29].grade);
});

test('pedestrian observation uses the moving section in 3D and counts each lifetime once',()=>{
  const flags=[];
  const path=routeSurvey([[0,0],[64,0],[64,64],[0,64],[0,0]],(label,d)=>flags.push([label,d]));
  const parts=[6,16.45,26.9].map(x=>({
    matrix:[[1,0,0],[0,1,0],[0,0,1],[x,6,0]],
    primitive:{Box:{half:[5.1,1.57,1.25],offset:[0,1.85,0]}},
  }));
  const t={halt:29,speed:0,parts:parts.map(p=>({x:p.matrix[3][0],y:0,angle:0}))};
  const walker=(generation,y,height=6)=>({id:{slot:30,generation},x:16.45,y,height,state:'walk'});
  const poses=[walker(1,.7),walker(2,1.6),walker(3,.8,11),walker(4,0,1),walker(5,3)];
  const observe=()=>path.observe({crowd:{state:{poses}}},32,t,{parts});
  observe();
  assert.equal(path.stats.walkersNear,0);
  t.speed=1;
  observe();observe();
  assert.equal(path.stats.walkersNear,2);
  assert.equal(path.stats.walkersInside,1);
  assert.equal(flags.length,1);
  assert.equal(flags[0][0],'check-walker');
  assert.equal(flags[0][1].key,'30:1');
  assert.equal(flags[0][1].part,1);
  assert.equal(flags[0][1].along,0);
  assert.equal(flags[0][1].right,-.7);
  poses[0].id.generation=6;
  observe();
  assert.equal(path.stats.walkersInside,2);
});

test('track survey separates sustained walking along a rail from crossing and reuse',()=>{
  const flags=[];
  const path=routeSurvey([[0,0],[64,0],[64,0],[64,64],[0,64],[0,0]],(label,d)=>flags.push([label,d]));
  const parts=[6,16.45,26.9].map(x=>({matrix:[[],[],[],[x,6,0]]}));
  const tram={halt:2,speed:0,parts:parts.map(p=>({x:p.matrix[3][0],y:0,angle:0}))};
  for(let i=0;i<=6;i++){
    const walker=(slot,x,y,extra={})=>({id:{slot,generation:1},x,y,state:'walk',...extra});
    const poses=[
      walker(1,23+i*.5,.8),
      walker(2,20,-1.5+i*.5),
      walker(3,10+i*.5,1.66),
      walker(4,10+i*.5,-1,{held:i===3}),
      walker(5,10+i*.5,0,{id:{slot:5,generation:i<3?1:2}}),
      walker(6,63,i<3?i*.5+4:i*.5+36),
      walker(7,31+i*.5,-.4,{state:'flee'}),
      walker(8,63,33-i*.5),
    ];
    for(let n=0;n<2;n++)path.observe({progress:{clock:i*.25},crowd:{state:{poses}}},32,tram,{parts});
  }
  assert.deepEqual(flags.map(([k,d])=>[k,d.key,d.along,d.here.time]),
    [['check-track-walk','1:1',2,1],['check-track-walk','8:1',2,1]]);
  assert.deepEqual(path.stats.trackWalks,{observed:7,steps:32,maxAlong:3,review:2});
});

test('a drifting parking row records the first motion for each city lease',()=>{
  const flags=[];
  const path=routeSurvey([[0,0],[64,0],[64,64],[0,64],[0,0]],(label,d)=>flags.push([label,d]));
  const parts=[6,16.45,26.9].map(x=>({matrix:[[],[],[],[x,6,0]]}));
  const tram={wait_for:null,halt:2,speed:0,parts:parts.map(p=>({x:p.matrix[3][0],y:0,angle:0}))};
  const id={slot:6440,generation:1};
  const row={id,x:12,y:4,h:2.41,logical:true,ticket:{tile:[23,54]}};
  path.observe({parking:{live:{nearby:[row]}}},32,tram,{parts});
  const cabin={id,empty:true,source_parked_handback:{sequence:7722}};
  const pose={id,x:13,y:4,vx:.15,vy:0,loose:true,transform:{axes:[[1,0,.07],[0,1,.013],[0,0,1]]}};
  for(const body of [{...pose,vx:0},pose,pose,{...pose,id:{...id,generation:2}}]){
    path.observe({motion:{poses:[body]},player_vehicle:{loose_cabins:[cabin]}},32,tram,{parts});
  }
  assert.deepEqual(flags.map(([label,p])=>[label,p.id.generation,p.before?.x,p.handback]),
    [['displaced',1,12,7722],['displaced',2,undefined,undefined]]);
  assert.deepEqual(flags[0][1].axes,[.07,.013,1]);
});

test('station clearance uses the actual pose and elevation of each parked bike',()=>{
  const flags=[];
  const path=routeSurvey([[0,0],[64,0],[64,64],[0,64],[0,0]],(label,d)=>flags.push([label,d]));
  const parts=[6,16.45,26.9].map(x=>({matrix:[[],[],[],[x,6,0]]}));
  const tram={wait_for:null,halt:2,speed:0,parts:parts.map(p=>({x:p.matrix[3][0],y:0,angle:0}))};
  const bike=(generation,h,height=6)=>({id:{slot:30,generation},x:16.45,y:2,h,height,station_id:'test'});
  const across=bike(1,Math.PI/2);
  const bikes=[across,bike(2,0),bike(3,Math.PI/2,-1),{...bike(4,Math.PI/2),rented:true}];
  const state={shared_bikes:{runtime:{bikes}}};
  for(let i=0;i<2;i++)path.observe(state,32,tram,{parts});
  assert.equal(path.stats.parkedBikesNear,2);
  assert.equal(path.stats.parkedBikesInside,1);
  assert.equal(flags.length,1);
  assert.equal(flags[0][0],'check-bike');
  assert.equal(flags[0][1].bike,across);
  assert(Math.abs(flags[0][1].gap+.4)<.001);
});

test('measure all six bogies through the loop origin and count roadside heads once',()=>{
  const flags=[];
  const path=routeSurvey([[0,0],[64,0],[64,64],[0,64],[0,0]],(label,d)=>flags.push([label,d]));
  const parts=[26,15.55,5.1].map(y=>({matrix:[[],[],[],[0,6,-y]]}));
  const tram={wait_for:0,halt:0,speed:12,parts:[26,15.55,5.1].map(y=>({x:0,y:y-.2}))};
  const signal=(key,walk,z)=>({key,walk,root:[[],[],[],[1,2,z]]});
  const state={streaming:{failed:0},signal_heads:{instances:[signal(4,false,4),signal(5,true,15),signal(6,false,29)]}};
  for(const [bodies,work] of [[74,11220],[73,14280],[76,12591]]){
    state.physics={trunks:{selection_required_new_bodies_work_peak:[4,1,bodies,work,1080]},scene:{chunks:25}};
    path.observe(state,.2,tram,{parts});
  }
  assert.equal(path.stats.treeSamples,3);
  const scene={chunks:27,chunk_limit:49,props:97,prop_limit:160,suspended_posts:34,detached:62};
  state.physics={scene};
  path.observe(state,.2,tram,{parts});
  scene.chunks=14;scene.suspended_posts=39;scene.props=90;
  path.observe(state,.2,tram,{parts});
  assert.equal(path.stats.sourcePeak.chunks,27);
  assert.equal(path.stats.propPeak.props,97);
  assert.equal(path.stats.postPeak.suspended,39);
  assert.equal(path.stats.postPeak.chunks,14);
  scene.suspended_posts=63;
  assert.throws(()=>path.observe(state,.2,tram,{parts}),/support receipt/);
  delete state.physics;
  assert.deepEqual(path.stats.treePeak,{front:.2,halt:0,required:4,added:1,bodies:73,work:14280,chunks:25});
  assert(path.stats.maxActorOffset<1e-8);
  assert(path.stats.maxOffset<1e-8);
  assert.equal(path.stats.roadHeads,1);
  assert.equal(path.stats.walkHeads,1);
  assert.equal(path.stats.yieldedTo,1);
  assert.equal(flags.length,0);
  parts[1].matrix[3][0]+=.4;
  state.streaming.failed=1;
  path.observe(state,.2,{...tram,wait_for:null},{parts});
  assert.equal(path.stats.maxOffset,.4);
  assert.equal(path.stats.streamFailures,1);
  assert.equal(path.stats.mismatch,1);
  assert.equal(flags[0][0],'check-path');
  assert.equal(flags[0][1].i,1);
});

test('separate a parallel road only with continuous lane coverage away from junctions',()=>{
  const pts=[[0,0],[400,0]],index={origin:[100,100],tile:250};
  const roads=[{pts:[[0,7],[400,7]]},{pts:[[250,-20],[250,20]]}];
  const clear=trackClearance(pts,0,400,index,()=>roads);
  assert(clear(160,28) && clear(178,-50));
  assert(!clear(222,20) && !clear(286,-40));
  assert(!clear(13,-6) && !clear(379,15));
  assert(!trackClearance(pts,0,400,index,key=>key==='1_0'?null:roads)(140,4),'missing adjacent tile');
  const scan=lookout(pts,clear);
  const c={...car,h:0,vx:9,vy:0,x:173,y:7,angular_velocity:0,braking:false};
  const cap=other=>scan(100,10,[{...c,...other}],0,0,48000,[],true).limit;
  assert.equal(cap({}),Infinity);
  assert.equal(cap({y:3}),8);
  assert.equal(cap({vy:-2}),8);
  assert.equal(cap({angular_velocity:-.1}),8);
  assert.equal(cap({braking:true}),8);
  assert.equal(cap({vx:0}),8);
  assert.equal(scan(160,10,[{...c,x:230}],0,0,48000,[],true).limit,8);
  const moving={front:100,distance:637,speed:11.6,handle:0,grade:0,limits:[[0,50]],road:Infinity,ceiling:50/3.6,bookedIn:60,separate:true};
  assert.equal(driverStep(moving).throttle,1);
  assert.equal(driverStep({...moving,separate:false}).throttle,-1);
  assert.equal(driverStep({...moving,ceiling:9}).throttle,-1);
  assert.equal(driverStep({...moving,road:8}).throttle,-1);
});

test('use clear open track to keep time and coast for traffic beyond the street lookout',()=>{
  const moving={front:100,distance:637,speed:9.2,handle:0,grade:0,limits:[[0,50]],road:Infinity,ceiling:50/3.6,bookedIn:60};
  assert.equal(driverStep(moving).throttle,1);
  assert.equal(driverStep({...moving,bookedIn:120}).throttle,-1);
  assert.equal(driverStep({...moving,grade:-.06,wet:1}).throttle,-1);
  assert.equal(driverStep({...moving,limits:[[0,50],[144,15]]}).throttle,-1);
  const road=lookout([[0,0],[400,0]]);
  const far=road(100,9.2,[{...car,x:173,y:2.8}],0,0,48000,[],true);
  assert.equal(far.limit,8);
  assert.equal(driverStep({...moving,road:far.limit}).throttle,-1);
  assert.equal(road(100,9.2,[{...car,x:173,y:2.8}]).limit,Infinity);
});
