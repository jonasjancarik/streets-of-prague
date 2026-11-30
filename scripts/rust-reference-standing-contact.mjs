// Focused caller oracle: execute the actual main.ts second body-pass block,
// real SpatialHash, Traffic.release, Car/collideBodies/dents. No game/GPU.
import {loadModels,carModule as C,network as N,three,trafficModule as T} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};new C.CarPool(new three.Scene()).prepare([{type:'hatch'}]);
const main=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8');
const start=main.indexOf('    const hits = trafficHits;',main.indexOf('// Cars in traffic against the cars standing still'));
const end=main.indexOf('    // Trams:',start);if(start<0||end<0)throw Error('source standing block absent');
const program=ts.transpileModule(main.slice(start,end),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const execute=new Function('trafficHits','traffic','standingNear','resting','clamp','apart','loose','throwRider','HURTS','collideBodies','smash',program);
const defs=[
 {name:'hard rear',speed:14,b:[3.3,.3,0]},
 {name:'deep slow shove',speed:2,b:[2.8,.3,0]},
 {name:'shallow grazing',speed:2,b:[3.8,1.2,0]},
 {name:'below speed threshold',speed:.299999,b:[3.3,0,0]},
 {name:'equal speed threshold',speed:.3,b:[2.8,0,0]},
 {name:'equal closing threshold',speed:3.5,b:[3.3,0,0]},
 {name:'above closing threshold',speed:3.500000001,b:[3.3,0,0]},
 {name:'different deck',speed:14,b:[3.3,.3,0],bz:4},
 {name:'zero perpendicular distance',speed:2,b:[0,0,0]},
 {name:'two agents live parked reference',speed:14,b:[3.3,.3,0],second:[.2,.7,0,11,0,0]},
];
const {onCrash}=await import('../src/impacts.ts');let events=[];let keys=new Map();
const unlisten=onCrash(e=>events.push({kind:'crash',a:keys.get(e.a),b:keys.get(e.b),speed:e.speed,x:e.x,y:e.y,mass:e.mass}));
const snapshot=c=>({body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.spin,c.damage],damage:{blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken},settled:!!c.settled,mode:c.mode});
const cases=[];
for(const def of defs){
 const graph=new N.DriveGraph(),traffic=new T.Traffic(graph,new three.Scene(),()=>.5,0),loose=[],queries=[],resolves=[];
 const a=new C.Car('hatch',()=>.5,0,0,0),b=new C.Car('hatch',()=>.5,...def.b);b.spec=C.TYPES.hatch;b.variant=null;b.mass=b.spec.mass;
 Object.assign(a,{vx:def.speed,vy:0,w:0,mode:'traffic',gz:0});Object.assign(b,{vx:0,vy:0,w:0,mode:'loose',gz:def.bz??0,settled:true});
 const cars=[a];keys=new Map([[a,0],[b,'foreground']]);traffic.agents.push({car:a});
 if(def.second){const c=new C.Car('hatch',()=>.5,...def.second.slice(0,3));Object.assign(c,{vx:def.second[3],vy:def.second[4],w:def.second[5],mode:'traffic',gz:0});keys.set(c,1);cars.push(c);traffic.agents.push({car:c});}
 const raw=b.circles().map(([x,y])=>({x,y,r:b.r,car:b}));const hash=new N.SpatialHash(10);for(const o of raw)hash.add(o);
 const resting={near(x,y,r,out){hash.near(x,y,r,out);queries.push({center:[x,y],radius:r,circles:out.map(o=>({point:[o.x,o.y],radius:o.r,key:keys.get(o.car)}))});}};
 const initial=cars.map(snapshot),parked=snapshot(b);events=[];
 const release=traffic.release;traffic.release=function(ag){events.push({kind:'detach',key:keys.get(ag.car)});return release.call(this,ag);};
 const collide=(a,ca,ra,ia,b,cb,rb,ib)=>{const hit=C.collideBodies(a,ca,ra,ia,b,cb,rb,ib);resolves.push({a:keys.get(a),b:keys.get(b),ia,ib,hit});return hit;};
 const smash=(a,b,hit)=>{a.knock(C.contact.x,C.contact.y,hit,-C.contact.nx,-C.contact.ny);b.knock(C.contact.x,C.contact.y,hit,C.contact.nx,C.contact.ny);};
 const hits=[];execute(hits,traffic,[],resting,N.clamp,(a,b)=>a.gz!==undefined&&b.gz!==undefined&&Math.abs(a.gz-b.gz)>3,loose,c=>{if(c.rider)throw Error('fixture requires actual absent rider');},9,collide,smash);
 cases.push({definition:def,initial,parked,queries,hits:hits.map(h=>({a:keys.get(h.ag.car),b:keys.get(h.b),pen:h.pen,closing:h.closing})),resolves,events,remaining:traffic.agents.map(a=>keys.get(a.car)),loose:loose.map(c=>keys.get(c)),final:cars.map(snapshot),final_parked:snapshot(b)});
}
unlisten();const paths=['src/main.ts','src/car.ts','src/network.ts','src/traffic.ts','public/cars.glb'];const hashes=Object.fromEntries(paths.map(p=>[p,createHash('sha256').update(readFileSync(new URL('../'+p,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/standing-contact.json',import.meta.url),JSON.stringify({source:'Verbatim actual main.ts standing collision block with real Traffic.release, SpatialHash and Car body methods; ordinary cabin/no-rider fixture, no runtime country/population admission',hashes,cases}));console.log(`Exported ${cases.length} actual standing-pass branches/${cases.reduce((n,c)=>n+c.resolves.length,0)} resolutions`);
