// Actual source cycle body/loose/render helpers; no renderer or game instance.
import {loadModels,carModule as C,three} from './offline-city.mjs';
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const main=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('main.ts',main,ts.ScriptTarget.Latest,true);
function expr(name){let found;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)===name)found=n.initializer?.getText(ast);ts.forEachChild(n,visit);}visit(ast);if(!found)throw Error('missing source '+name);return ts.transpileModule('('+found+')',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;}
const tip=new Function('return '+expr('tipBike'))();
const make=(kind,p,role)=>{const c=new C.Car(kind,()=>.5,...p.slice(0,3));c.spec=C.TYPES[kind];c.variant=null;c.mass=c.spec.mass;c.mode=role;[c.vx,c.vy,c.w,c.spin]=p.slice(3);return c;};
const body=c=>({p:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.spin,c.damage,c.skidFront,c.skidBack,c.lean],tipped:c.tipped??null,physical:!!c.physics,roll:!!c.roll,blows:c.blows.map(b=>({...b})),broken:c.broken});
const pairs=[];
for(const kind of ['bike','moto'])for(const [name,roleA,roleB,pa,pb] of [
 ['shunt','player','loose',[0,0,0,18,0,.2,0],[2.5,.2,.05,0,0,.1,0]],
 ['low','player','traffic',[0,0,0,1.2,0,0,0],[2.5,.2,.05,0,0,.1,0]],
 ['side','loose','loose',[0,0,.3,14,2,.1,0],[1.2,1.1,1.2,0,0,-.2,0]],
 ['cycle-a','loose','loose',[0,0,0,16,2,0,0],[1.4,.15,.1,0,0,.1,0]],
]){
 const ka=name==='cycle-a'?kind:'hatch',a=make(ka,pa,roleA),b=make(kind,pb,roleB),ca=a.circles(),cb=b.circles();
 const hit=C.collideBodies(a,ca,a.r,1/a.mass,b,cb,b.r,roleB==='traffic'?0:1/b.mass),contact={...C.contact},resolved=[body(a),body(b)];
 const smash=new Function('contact','tipBike','return '+expr('smash'))(contact,tip);
 if(hit){smash(a,b,hit);if(roleB!=='traffic'&&hit>8){a.takeImpactDamage(hit-8);b.takeImpactDamage(hit-8);}}
 pairs.push({name,kindA:ka,kindB:kind,roleA,roleB,pa,pb,ca,cb,hit,contact,resolved,final:[body(a),body(b)]});
}
const coast=[];
for(const kind of ['bike','moto'])for(const slope of [0,.11,-.17]){
 const p=[2,-3,.4,12,5,.7,.3],c=make(kind,p,'loose'),frames=[];
 for(let i=0;i<24;i++){const dt=[1/60,.025,1/120][i%3];c.arcadeVelocity(c.spec,dt,{throttle:0,steer:0,handbrake:false},0,Math.cos(c.h),Math.sin(c.h),slope,1);frames.push({dt,state:body(c)});}
 coast.push({kind,p,slope,frames});
}
const pool=new C.CarPool(new three.Scene());pool.prepare(['bike','moto'].map(type=>({type})));const render=[];
for(const kind of ['bike','moto'])for(const rider of [false,true]){
 const c=make(kind,[1,3,3.1,5,1,0,0],'loose');if(rider)c.rider={shirt:'#3b4a63',trousers:'#23272e',skin:'#e3b99a',hair:'#2a1d15',sleeves:true};
 const frames=[];
 for(let i=0;i<8;i++){
  const dt=[0,1/60,.033,.016][i%4];c.h+=i<5?.09:-.04;if(i===5)tip(c,-1,.000001);
  pool.lean(c,dt);const queries=[],height=(x,y)=>{const z=9+.04*x-.07*y;queries.push([x,y,z]);return z;};
  // Render dt0 preserves the already-advanced spring, matching matrix extraction.
  pool.render([c],height,0,0,false);const matrix=new three.Matrix4();if(!pool.matrixOf(c,matrix))throw Error('matrix absent');
  frames.push({dt,h:c.h,tip:i===5?[-1,.000001]:null,state:body(c),lastH:c.lastH,queries,matrix:[...matrix.elements]});
 }
 render.push({kind,rider,frames});
}
const riding=[];
for(const kind of ['bike','moto'])for(const driven of [false,true])for(const pedaling of [false,true]){
 const c=make(kind,[1,3,.4,0,0,0,0],driven?'player':'traffic');c.rider={shirt:'#3b4a63',trousers:'#23272e',skin:'#e3b99a',hair:'#2a1d15',sleeves:true};c.pedaling=pedaling;const frames=[];
 for(const speed of [0,.15,.4,1.6,6,9,-2,0]){c.vx=Math.cos(c.h)*speed;c.vy=Math.sin(c.h)*speed;pool.ride(c,0,new three.Matrix4(),.033,false);frames.push({speed,t:c.anim.t,footDown:c.anim.footDown,duration:c.anim.duration,phase:c.anim.t/c.anim.duration});}
 riding.push({kind,driven,pedaling,frames});
}
const {CycleCranks}=await import('../src/cycleCranks.ts');const crankFrames=[];
for(const phase of [.25,0,.123,7.89]){const scene=new three.Scene(),cranks=new CycleCranks(scene),frame=new three.Matrix4().makeRotationY(.4).setPosition(1,2,-3);cranks.begin();cranks.add(frame,phase,1);cranks.end();const mesh=scene.children[0];crankFrames.push({phase,frame:[...frame.elements],matrices:Array.from({length:4},(_,i)=>[...mesh.instanceMatrix.array.slice(i*16,i*16+16)])});}
const tipCases=[];
for(const [dx,dy,lean] of [[0,0,0],[0,.01,-.2],[0,.010000001,-.2],[0,-.01,.2],[0,-.010000001,.2]]){
 const c=make('bike',[0,0,0,0,0,0,0],'loose');c.lean=lean;tip(c,dx,dy);const first=c.tipped;tip(c,-dx,-dy);tipCases.push({dx,dy,lean,first,second:c.tipped});
}
const files=['src/main.ts','src/car.ts','src/figures.ts','src/twoWheelerStreet.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/cycle-contact.json',import.meta.url),JSON.stringify({source:'actual collideBodies/jolted/upset/knock/takeImpactDamage, AST main smash/tipBike, null-control arcadeVelocity, CarPool lean/plain matrix; reference-only pure provider, no native activation',hashes,pairs,coast,render,riding,crankFrames,tipCases}));
console.log('Exported8 cycle pairs/144 coaststeps/32 renderframes/5 exacttip boundaries');
