// Real Traffic.update, actual Car/Route and actual Signals.ahead; no GPU/browser.
import './offline-city.mjs';
import {loadModels,network as N,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
await loadModels();const {Traffic}=await import('../src/traffic.ts'),{Signals}=await import('../src/signals.ts');
const root=new URL('../',import.meta.url),raw=(id,u,v,pts,patch={})=>({id,u,v,pts,width:9,oneway:true,hw:'residential',...patch});
const straight=[raw('a','p','q',[[0,0],[300,0]])],bend=[raw('a','p','q',[[0,0],[50,0],[55,50],[120,55],[160,0],[300,0]])],junction=[raw('a','p','q',[[0,0],[60,0]]),raw('b','q','r',[[60,0],[60,-100]]),raw('c','r','s',[[60,-100],[200,-100]])];
const scenarios=[
 {name:'parked straight',roads:straight,agents:[{kind:'sedan',edge:0,s:5,speed:8},{kind:'suv',edge:0,s:20,speed:5}],parked:[{edge:0,s:60,lat:1.4,kind:'van'},{edge:0,s:90,lat:2.6},{edge:0,s:100,lat:-2}]},
 {name:'bent lane projection',roads:bend,agents:[{kind:'sedan',edge:0,s:5,speed:8},{kind:'van',edge:0,s:20,speed:5}],parked:[{edge:0,s:60,lat:1.6},{edge:0,s:90,lat:2.5},{edge:0,s:115,lat:-2.3}]},
 {name:'junction standing',roads:junction,agents:[{kind:'hatch',edge:0,s:10,speed:6,plan:[1,2]},{kind:'sedan',edge:0,s:30,speed:4,plan:[1,2]}],parked:[{edge:1,s:5,lat:1.6},{edge:1,s:14,lat:2.3}]},
 {name:'blocked player foot horns retreat',roads:straight,agents:[{kind:'hatch',edge:0,s:30,speed:3},{kind:'sedan',edge:0,s:12,speed:5}],extra:[{x:40,y:0,z:0,r:.5,vx:0,vy:0,kind:'player'}],release:18},
 {name:'player car typed identity',roads:straight,agents:[{kind:'hatch',edge:0,s:30,speed:3}],parked:[{edge:0,s:40,lat:0,player:true}],release:18},
 {name:'piece nudge',roads:bend,agents:[{kind:'hatch',edge:0,s:12,speed:6}],extra:[{x:38,y:0,z:0,r:1.4,vx:0,vy:0,kind:'piece',piece_key:100}]},
 {name:'people trams',roads:bend,agents:[{kind:'hatch',edge:0,s:12,speed:6}],extra:[{x:45,y:0,z:0,r:.4,vx:0,vy:0,kind:'person'},{x:45,y:3,z:0,r:1.25,vx:0,vy:0,kind:'tram'}],release:10},
 {name:'bridge separate circles',roads:bend,agents:[{kind:'hatch',edge:0,s:12,speed:6,gz:8}],parked:[{edge:0,s:50,lat:0,gz:0},{edge:0,s:80,lat:2.5,gz:8}]},
 {name:'siren behind',roads:straight,agents:[{kind:'hatch',edge:0,s:40,speed:8}],emergency:{x:10,y:0,h:0,vx:12,vy:0,gz:0}},
 {name:'siren oncoming',roads:straight.map(e=>({...e,oneway:false})),agents:[{kind:'sedan',edge:0,s:40,speed:8}],emergency:{x:70,y:-2,h:Math.PI,vx:-12,vy:0,gz:0}},
 {name:'siren crossing',roads:straight,agents:[{kind:'suv',edge:0,s:20,speed:8}],emergency:{x:45,y:20,h:-Math.PI/2,vx:0,vy:-10,gz:0}},
 {name:'source red amber signals',roads:junction,agents:[{kind:'hatch',edge:0,s:5,speed:8,plan:[1,2]},{kind:'sedan',edge:0,s:24,speed:5,plan:[1,2]}],signals:true},
 {name:'opposing source lanes',roads:[raw('a','p','q',[[0,0],[300,0]],{oneway:false,width:10}),raw('back','q','p',[[300,0],[0,0]],{oneway:false,width:10})],agents:[{kind:'hatch',edge:0,s:10,speed:7},{kind:'suv',edge:1,s:10,speed:7}],parked:[{edge:0,s:100,lat:0}]},
 {name:'merge ordered',roads:[raw('a','a','j',[[0,0],[80,0]],{width:6}),raw('b','b','j',[[80,80],[80,0]],{width:6}),raw('out','j','end',[[80,0],[250,0]],{width:6})],agents:[{kind:'suv',edge:1,s:58,speed:6,plan:[2]},{kind:'sedan',edge:0,s:48,speed:7,plan:[2]}]},
];
scenarios.push({...scenarios.at(-1),name:'merge reversed live references',agents:[...scenarios.at(-1).agents].reverse()});
const keyOf=(i)=>4294967296+i+3,path=p=>({pts:p.pts,cum:p.cum,angs:p.angs,length:p.length});
const cases=[];
for(const def of scenarios){
 const g=new N.DriveGraph(),edges=g.add(def.roads),random=[];let seed=12345;const rng=()=>{seed=(seed*16807)%2147483647;const x=seed/2147483647;random.push(x);return x;};
 const t=new Traffic(g,new three.Scene(),rng,46),all=[],cars=new Map(),external=[];
 for(const d of def.agents){const route=new N.Route(g,edges[d.edge],d.s,rng);if(d.plan)route.follow(d.plan.map(n=>edges[n]));const p=route.leg.path.at(route.s),c=new C.Car(d.kind,rng,p.x,p.y,p.ang);Object.assign(c,{mode:'traffic',gz:d.gz??0,vx:Math.cos(p.ang)*d.speed,vy:Math.sin(p.ang)*d.speed});const a={car:c,route,speed:d.speed,stuck:0,jam:0,ignore:0,cruise:.95+rng()*.25,off:0};t.agents.push(a);cars.set(c,keyOf(all.length));all.push(a);}
 for(const [i,d]of(def.parked??[]).entries()){const p=edges[d.edge].path.at(d.s),c=new C.Car(d.kind??'sedan',()=>.5,p.x+Math.sin(p.ang)*d.lat,p.y-Math.cos(p.ang)*d.lat,p.ang+(d.turn??0));c.gz=d.gz??0;c.mode=d.player?'player':'loose';const key=d.player?2:keyOf(100+i);cars.set(c,key);external.push({car:c,key});}
 const snap=a=>({key:cars.get(a.car),car:[a.car.x,a.car.y,a.car.h,a.car.vx,a.car.vy,a.car.w],braking:a.car.braking,speed:a.speed,cruise:a.cruise,stuck:a.stuck,jam:a.jam,ignore:a.ignore,off:a.off,off_v:a.offV??null,notice:a.notice??null,heard:a.heard??null,wait:a.wait??null,beep:a.beep??null,honks:a.honks??null,around:a.around??null,for_tram:a.car.forTram??null,road_level:a.car.roadLevel??null,grounded:!!a.car.grounded,route:{s:a.route.s,head:a.route.head.n,dead:a.route.dead,ended:a.route.ended,legs:a.route.legs.map(l=>({edge:l.edge?.n??null,s0:l.s0,s1:l.s1,turn:l.turn??null,speed:l.speed??null,path:path(l.path)}))}});
 // YOU is a module-private sentinel; canonicalize any non-car/non-piece key as foot.
 const serialize=a=>{const value=snap(a);value.pass=[...(a.passSide??[])].map(([k,v])=>[cars.get(k)??k.piece_key??'foot',v]).sort((a,b)=>String(a[0]).localeCompare(String(b[0])));return value;};
 let time=0;const signalCalls=[];
 if(def.signals){const sig=Object.create(Signals.prototype);Object.assign(sig,{time:()=>time,byId:new Map([['a',{stop:5,j:{g0:7,g1:9,offset:11},phase:0,poles:[]}],['b',{stop:7,j:{g0:9,g1:7,offset:4},phase:1,poles:[]}]])});const ahead=Signals.prototype.ahead;t.signals={held:false,ahead(route,front,speed){const distance=ahead.call(sig,route,front,speed);this.held=sig.held;signalCalls.push({front,speed,head:route.head.n,s:route.s,distance,held:this.held});return distance;}};}
 const initial=all.map(serialize),initialDraws=random.length,rows=[],events=[];t.onHonk=(c,long)=>events.push({kind:'honk',key:cars.get(c),long});
 for(let frame=0;frame<1500;frame++){const dt=1/60;time=frame*dt;const active=def.release===undefined||time<def.release;const obstacles=[];
  for(const a of t.agents)for(const[x,y]of a.car.circles())obstacles.push({x,y,z:a.car.gz,r:a.car.r,vx:a.car.vx,vy:a.car.vy,kind:'car',car:a.car});
  if(active){for(const {car:c}of external)for(const[x,y]of c.circles())obstacles.push({x,y,z:c.gz,r:c.r,vx:c.vx,vy:c.vy,kind:c.mode==='player'?'player':'car',car:c});for(const o of def.extra??[])obstacles.push({...o,...(o.piece_key?{key:o}: {})});}
  const emergencies=def.emergency?[{...def.emergency,x:def.emergency.x+def.emergency.vx*time,y:def.emergency.y+def.emergency.vy*time}]:[];t.emergency=emergencies;
  const near=[];signalCalls.length=0;events.length=0;const previous=[...t.agents];t.update(dt,(x,y,r)=>{near.push({point:[x,y],radius:r});return obstacles;});
  for(const a of previous)if(!t.agents.includes(a))events.push({kind:'retired',key:cars.get(a.car)});
  rows.push({near,signals:[...signalCalls],draws:random.length,events:[...events],...(frame%30===0||frame===1499?{state:t.agents.map(serialize)}:{})});
 }
 cases.push({definition:def,random,initial,initialDraws,rows,external:external.map(({car:c,key})=>({key,mode:c.mode==='loose'?'loose':'other',h:c.h,length:c.spec.L,working:!!c.working,bin_round:!!c.binRound,circles:c.circles(),z:c.gz,r:c.r,vx:c.vx,vy:c.vy,kind:c.mode==='player'?'player':'car'}))});
}
const files=['src/traffic.ts','src/network.ts','src/signals.ts','src/car.ts','src/roadLevels.ts','public/cars.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/traffic-controller.json',root),JSON.stringify({source:'actual Traffic.update/Route/Car and Signals.prototype.ahead/light; explicit frozen pre-step circles retain actual live Car references, no actor or signal algorithm mirrors',hashes,cases}));console.log(`Exported ${cases.length} actual multi-actor controller traces /${cases.length*1500} steps`);
