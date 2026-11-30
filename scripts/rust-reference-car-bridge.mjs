// Actual Car.overSide branch/query/state oracle. Inputs are explicit Physical
// getter snapshots, not a new physics, streaming or native movement producer.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
function adjacent(x,up){const b=new ArrayBuffer(8),v=new DataView(b);v.setFloat64(0,x);v.setBigUint64(0,v.getBigUint64(0)+(up?1n:-1n));return v.getFloat64(0);}
const state=c=>({overboard:c.overboard?{...c.overboard,down:!!c.overboard.down}:null,fall_peak:c.fallPeak,last_deck:c.lastDeck??null,ashore:c.ashore??null,splashed:c.splashed,dropped:c.dropped});
const base=(z=8,extra={})=>({surface:{level:2,gz:8.123456789},body:[13.125,-7.375,.123,3,-2,.4],ph:{z,planted:true,contacts:[true,true,true,true],speed:3},height:8,rim:{kind:'clear'},water:'dry',...extra});
const airborne=(z,extra={})=>base(z,{ph:{z,planted:false,contacts:[false,false,false,false],speed:3},height:0,rim:{kind:'air'},...extra});
const defs=[
 {name:'dry-fall',frames:[base(),airborne(8.5),airborne(9),airborne(8.123456789-1.2),airborne(adjacent(8.123456789-1.2,false)),airborne(1.1),airborne(.9,{ph:{z:.9,planted:false,contacts:[false,false,false,false],speed:adjacent(1,true)}}),airborne(.9,{ph:{z:.9,planted:false,contacts:[false,false,false,false],speed:1}}),base(0,{surface:{},height:null,rim:null,water:null,consume:true})]},
 {name:'water-return',frames:[base(),airborne(8.5),airborne(5),airborne(.3,{water:0}),airborne(adjacent(.3,false),{water:0}),base(0,{surface:{},height:0,rim:null,water:null,consume:true})]},
 {name:'water-without-shore',frames:[airborne(8,{rim:{kind:'clear'},height:8}),airborne(9),airborne(.2,{water:0})]},
 {name:'level-switch-and-absent-callbacks',frames:[base(),airborne(9,{surface:{level:3,gz:9}}),base(9,{surface:{level:3,gz:9},height:9}),airborne(10,{surface:{level:3,gz:9}}),airborne(.5,{water:null})]},
 {name:'absent-optional-source-callbacks',frames:[base(0,{surface:{},height:null,rim:null,water:null}),base(0,{surface:{level:-1},height:null,rim:{kind:'air'},water:null}),base(2,{surface:{level:10000},height:2,rim:null}),base(2,{surface:{level:10000},height:2,rim:{kind:'clear'}}),airborne(2.5,{surface:{level:10000},water:null}),airborne(.1,{surface:{level:0},water:null})]},
 {name:'wall-is-an-edge-too',frames:[base(),airborne(9,{rim:{kind:'wall',top:9,foot:7,nx:1,ny:0}}),airborne(.5,{ph:{z:.5,planted:false,contacts:[true,false,false,false],speed:20}})]},
];
for(const drop of [adjacent(25/(2*9.81),false),25/(2*9.81),adjacent(25/(2*9.81),true)])defs.push({name:'damage-speed-five',seed:{overboard:{level:2,z:8,down:false},fall_peak:drop},frames:[airborne(0,{ph:{z:0,planted:false,contacts:[true,false,false,false],speed:20}})]});
const runs=[];
for(const kind of classes)for(const def of defs)for(const touch of [false,true]){
 const c=new C.Car(kind,()=>.5,0,0,0);c.spec=C.TYPES[kind];c.variant=null;c.mode='player';c.touchDriving=touch;c.damage=2;c.physics={};
 if(def.seed){c.overboard=def.seed.overboard;c.fallPeak=def.seed.fall_peak;}
 const initial=state(c),frames=[];
 for(const input of def.frames){
  let consumed=null;if(input.consume){consumed={splashed:c.splashed,dropped:c.dropped};c.splashed=false;c.dropped=0;}
  [c.x,c.y,c.h,c.vx,c.vy,c.w]=input.body;
  if(input.surface.level===undefined)delete c.level;else c.level=input.surface.level;
  if(input.surface.gz===undefined)delete c.gz;else c.gz=input.surface.gz;
  const queries=[];const record=(kind,x,y)=>queries.push({kind,x,y,state:state(c)});
  const grid={};if(input.height!==null)grid.height=(x,y)=>{record('height',x,y);return input.height;};
  if(input.rim!==null)grid.rim=(x,y)=>{record('rim',x,y);const r=input.rim;return r.kind==='clear'?null:r.kind==='air'?'air':{top:r.top,foot:r.foot,nx:r.nx,ny:r.ny};};
  if(input.water!==null)grid.water=(x,y)=>{record('water',x,y);return input.water==='dry'?NaN:input.water;};
  const p=input.ph,impact=c.overSide({origin:[c.x,c.y,p.z],planted:p.planted,wheels:p.contacts.map(contact=>({contact})),speed:p.speed},grid);
  frames.push({input,consumed,impact,shore:impact<0&&c.ashore?{...c.ashore}:null,state:state(c),body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage],physical:!!c.physics,surface:{level:c.level??null,gz:c.gz??null},previous:impact<0&&c.ashore?[c._tx,c._ty]:null,queries});
 }runs.push({kind,name:def.name,touch,initial,frames});
}
const files=['src/car.ts','src/physicalHandling.ts','public/cars.glb'],hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/car-bridge.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.overSide; explicitly supplied Physical getter snapshots qualify helper state/query/damage order only, no Physical trajectory/world/native admission',hashes,runs}),{level:9}));
console.log(`Exported ${runs.length} actual Car.overSide traces/${runs.reduce((n,r)=>n+r.frames.length,0)} steps/${runs.reduce((n,r)=>n+r.frames.reduce((n,f)=>n+f.queries.length,0),0)} ordered queries`);
