// Source interaction geometry uses real hatch door records and actual Car/GetIn
// helpers. Ownership/theft, timed transitions, flight and fence data are absent.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const {Car,loadCars}=await import('../src/car.ts'),{GetIn}=await import('../src/getin.ts'),{Walker}=await import('../src/people.ts');
const root=new URL('../',import.meta.url),bytes=readFileSync(new URL('public/cars.glb',root));
await loadCars('data:model/gltf-binary;base64,'+bytes.toString('base64'));
const hatch=new Car('hatch',()=>.5),geometry={length:hatch.spec.L,width:hatch.spec.W,doors:hatch.doors};
const main=readFileSync(new URL('src/main.ts',root),'utf8'),ast=ts.createSourceFile('main.ts',main,ts.ScriptTarget.Latest,true);let apart;
function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='apart')apart=n.initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);
if(!apart)throw Error('source apart predicate moved');
const separated=new Function(ts.transpileModule('return ('+apart+');',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)();
const cases=[];
const walls=[[],[[-20,.9,20,20]],[[-20,-20,20,-.9]],[[-20,-20,20,20]],[[1.6,-4,2.2,4]]];
for(const shape of [geometry,{length:12,width:2.5,doors:geometry.doors}])for(const h of [0,.7,Math.PI/2])for(const p of [[0,-2],[0,2],[4,0],[-4,0],[2.5,1],[0,0],[shape.length/2+1.8,0],[shape.length/2+1.8+1e-10,0],[shape.length/2+1.8-1e-10,0],[(shape.doors[0].front+shape.doors[0].back)/2-.25+7,shape.width/2+.55]])for(const obstacles of walls)for(const offset of [0,3,3.00001,null]){
 const c=Object.create(Car.prototype);Object.assign(c,{x:12,y:-8,h,spec:{L:shape.length,W:shape.width},vx:0,vy:0,w:0,type:'hatch',paint:'#888888'});Object.defineProperty(c,'doors',{value:shape.doors});
 const [x,y]=c.local(...p),floor=(x,y)=>4+.03*x+.02*y,w=Object.create(Walker.prototype);
 Object.assign(w,{x,y,z:0,perch:0,level:0,gz:floor(x,y),grid:{at:(x,y)=>obstacles.some(([x0,y0,x1,y1])=>{const q=c.local(0,0);return x-q[0]>=x0&&x-q[0]<=x1&&y-q[1]>=y0&&y-q[1]<=y1;})?255:0}});
 if(offset!==null)c.gz=w.gz+offset;
 const g=new GetIn({walker:w}),door=g.door(c),goal=door?g.goal(c,door):null;
 const doors=shape.doors.map(door=>({door,seat:c.seat(door),beside:c.beside(door),goal:g.goal(c,door)}));
 const exits=[0,1,2.5,2.50001].map(speed=>{c.vx=speed;c.vy=0;g.play=null;const ok=g.exit(c);return {speed:c.speed,door:ok?g.play.door:null};});
 cases.push({geometry:shape,pose:[c.x,c.y,c.h],walker:[w.x,w.y],walker_height:w.gz,vehicle_height:c.gz,obstacles,doors,gap:c.gap(w.x,w.y),apart:separated(w,c),reachable:!separated(w,c)&&c.gap(w.x,w.y)<=1.8,selected:door,goal,exits});
}
const files=['src/car.ts','src/getin.ts','src/main.ts','public/cars.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/interaction.json',root),JSON.stringify({source:'actual loaded hatch doors; Car local/beside/seat/gap; GetIn door/goal/exit; main apart; no flight/fences/timed ownership claims',hashes,hatch:geometry,cases}));
console.log(`Exported ${cases.length} source interaction cases and ${cases.reduce((n,c)=>n+c.exits.length,0)} exit selections`);
