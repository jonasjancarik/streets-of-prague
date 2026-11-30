// Actual spawnAt/knock/update/revive; focused retained rider recovery states.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {Crowd}=await import('../src/people.ts'),{WalkGraph}=await import('../src/network.ts'),{WARDROBE,FIGURE_SIZE}=await import('../src/figures.ts');
const raw=readFileSync(new URL('../public/figures.glb',import.meta.url)),gltf=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const clips=Object.fromEntries(gltf.animations.map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>gltf.accessors[s.input].max[0]))*24);return[a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const edges=[{id:'a',u:'0',v:'1',pts:[[0,0],[20,0]],width:4,hw:'footway'}];
const snap=p=>({edge:p.e.id,station:p.s,forward:p.fwd,side:p.side,lane:p.lane,speed:p.speed,x:p.x,y:p.y,heading:p.h,vx:p.vx,vy:p.vy,state:p.state,time:p.t,pause:p.pause,z:p.z,dodge:p.dodge,dodge_to:p.dodgeTo,pace:p.pace,cap:Number.isFinite(p.cap)?p.cap:null,stuck:p.stuck,serial:p.serial,then:p.then??null,hurt:p.hurt??null,grave:!!p.grave,seed:p.anim.riderSeed??null,animation:Object.fromEntries(['name','t','from','ft','w','fade','blend','phase','gait'].map(k=>[k,p.anim[k]])),look:Object.fromEntries(['shirt','trousers','skin','hair','sleeves'].map(k=>[k,p.look[k]]))});
const cases=[];
for(const def of [{hurt:0,point:[4,1],seed:null},{hurt:1,point:[4,1],seed:104729},{hurt:2,point:[400,400],seed:209458}]){
 let seed=21,random=[];const r=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;const n=seed/4294967296;random.push(n);return n;};
 const walk=new WalkGraph();walk.add(edges);const c=Object.create(Crowd.prototype);
 Object.assign(c,{walk,grid:{at:()=>0},r,kit:{clips},people:[],fig:{capacity:24,look(){},mesh:{count:0}},serial:0,totalLen:walk.edges.reduce((n,e)=>n+e.path.length,0),cell:16,segs:new Map(),footfall:null,road:null,sideCache:new Map(),clock:0,budget:0,tick:0,heads:new Int32Array(4096).fill(-1),links:new Int32Array(24),spans:new Float64Array(192),spanN:0,threatScan:[],lo:0,hi:0,pave:false,sign:1,way:{now:0,ahead:Infinity,lo:0,hi:0,pave:false,sign:1,bx:0,by:0,ux:0,uy:0,nx:0,ny:0}});
 c.index(walk.edges);Object.assign(WARDROBE,{cold:.2,warm:.4});FIGURE_SIZE.value=1;
 const look={shirt:'#d70f64',trousers:'#23272e',skin:'#e3b99a',hair:'#2a1d15',sleeves:true};if(def.seed!==null)look.riderSeed=def.seed;
 const p=c.spawnAt(...def.point,look),initial=snap(p),spawnDraws=random.length;
 c.knock(p,4,2,def.hurt);p.then=[0,5];const knocked=snap(p),knockDraws=random.length,frames=[];
 const n=def.hurt?2420:100;
 for(let step=0;step<n;step++){
  const seen=step%7!==0;c.update(.1,[],()=>[],()=>seen);
  if(step<4||[9,19,29,39,49,59,79,99,2390,2398,2399,2400,2401,2410,2419].includes(step))frames.push({step:step+1,seen,state:snap(p),draws:random.length});
 }
 c.revive(p);const revived=snap(p);
 cases.push({definition:def,initial,spawnDraws,knocked,knockDraws,frames,revived,steps:n,random});
}
const files=['src/people.ts','src/figures.ts','src/network.ts','public/figures.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/crowd-ejection.json',import.meta.url),JSON.stringify({source:'actual Crowd.spawnAt/add/nearest/knock/update/revive with inherited Look seed; actual empty fence registry and clear analytic grid, selected recovery snapshots rather than a population fixture',hashes,edges,cases}));
console.log('Exported3 focused source spawnAt/down/recovery cases, '+cases.reduce((n,c)=>n+c.frames.length,0)+' selected snapshots');
