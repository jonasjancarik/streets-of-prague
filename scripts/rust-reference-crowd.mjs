// Actual Crowd.add/follow/avoid/sides/turn/update, real graph + Anim. No GPU or
// synthetic Walker. Figure instance writes alone are omitted; fences registry
// is certified empty. These are controller traces, not native-world proof.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {Crowd}=await import('../src/people.ts');
const {FIGURE_SIZE,WARDROBE}=await import('../src/figures.ts');
const {WalkGraph}=await import('../src/network.ts');
const root=new URL('../',import.meta.url),raw=readFileSync(new URL('public/figures.glb',root)),json=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const clips=Object.fromEntries(json.animations.map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>json.accessors[s.input].max[0]))*24);return[a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const edge=(id,u,v,pts,hw='footway',width=4)=>({id,u,v,pts,hw,width});
const simple=[edge('a','0','1',[[0,0],[8,0],[13,4]]),edge('b','1','2',[[13,4],[13,12]]),edge('c','1','3',[[13,4],[22,3]])];
const defs=[
 {name:'curved-walk-junction',edges:simple,spots:[['a',1]],steps:480},
 {name:'parked-and-live-moving-car',edges:simple,spots:[['a',1]],steps:300,obstacles:[{x:5,y:-.5,r:.85,z:0,kind:'car',vx:0,vy:0}]},
 {name:'wall-corner-thin-and-stuck',edges:simple,spots:[['a',1]],steps:240,wall:true},
 {name:'two-source-people-meet',edges:simple,spots:[['a',2],['a',5]],steps:240},
 {name:'player-threat-jump-flee-rejoin',edges:simple,spots:[['a',3]],steps:240,threat:true},
 {name:'residential-road-lane',edges:[edge('r','0','1',[[0,0],[15,0]],'residential',10)],spots:[['r',5]],steps:180,road:true},
];
const real=JSON.parse(readFileSync(new URL('public/data/ujezd_now/tiles/2_1.json',root),'utf8')).walk;
defs.push({name:'actual-Zborovska-walk-graph',edges:real,nearest:[-7,0],steps:180});
const snap=p=>({edge:p.e.id,station:p.s,forward:p.fwd,side:p.side,lane:p.lane,speed:p.speed,x:p.x,y:p.y,heading:p.h,vx:p.vx,vy:p.vy,state:p.state,time:p.t,pause:p.pause,z:p.z,dodge:p.dodge,dodge_to:p.dodgeTo,pace:p.pace,cap:Number.isFinite(p.cap)?p.cap:null,stuck:p.stuck,serial:p.serial,animation:Object.fromEntries(['name','t','from','ft','w','fade','blend','phase','gait'].map(k=>[k,p.anim[k]])),look:p.look});
const cases=[];
for(const def of defs){let seed=17,random=[];const r=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;const v=seed/4294967296;random.push(v);return v;};
 const walk=new WalkGraph();walk.add(def.edges);const c=Object.create(Crowd.prototype);
 const grid={at:(x,y)=>def.wall&&x>6&&x<7&&y>-.8?255:0};
 Object.assign(c,{walk,grid,r,kit:{clips},people:[],fig:{capacity:24,look(){},mesh:{count:0}},serial:0,totalLen:walk.edges.reduce((n,e)=>n+e.path.length,0),cell:16,segs:new Map(),footfall:null,road:def.road?((x,y)=>Math.abs(y)<3):null,sideCache:new Map(),clock:0,budget:0,tick:0,heads:new Int32Array(4096).fill(-1),links:new Int32Array(24),spans:new Float64Array(192),spanN:0,threatScan:[],lo:0,hi:0,pave:false,sign:1,way:{now:0,ahead:Infinity,lo:0,hi:0,pave:false,sign:1,bx:0,by:0,ux:0,uy:0,nx:0,ny:0}});
 c.index(walk.edges);Object.assign(WARDROBE,{cold:.2,warm:.4});FIGURE_SIZE.value=1;
 const spots=def.nearest?[c.nearest(...def.nearest)]:def.spots.map(([id,s])=>({e:walk.edges.find(e=>e.id===id),s}));
 for(const spot of spots){const p=c.add(spot);p.gz=0;}
 const initial=c.people.map(snap),frames=[];
 for(let step=0;step<def.steps;step++){
  const obstacles=(def.obstacles??[]).map(o=>({...o,car:{vx:step<150?o.vx:2,vy:o.vy}}));
  const near=()=>obstacles;
  const threats=def.threat&&step===12?[{x:c.people[0].x-1,y:c.people[0].y,vx:8,vy:0}]:[];
  c.update(1/60,threats,near,()=>true);
  frames.push({threats,obstacles:obstacles.map(o=>({...o,vx:o.car.vx,vy:o.car.vy,car:undefined})),people:c.people.map(snap),draws:random.length});
 }
 cases.push({definition:def,spots:spots.map(s=>({edge:s.e.id,station:s.s})),initial,frames,random});
}
const files=['src/people.ts','src/figures.ts','src/network.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(p=>[p,createHash('sha256').update(readFileSync(new URL(p,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/crowd.json',root),JSON.stringify({source:'actual Crowd + Anim + WalkGraph; only figure writes omitted, actual empty fence registry; no footfall, no native readiness claim',hashes,cases}));
console.log(`Exported ${cases.length} focused Crowd traces/${cases.reduce((n,c)=>n+c.frames.length,0)} steps`);
