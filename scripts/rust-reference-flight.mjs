// Exercise actual Walker.update/leaveLedge/fly/sync/endFlight and actual
// TileWorld level/landing/track/view methods with explicit query input worlds.
import './offline-city.mjs';
import {Group,Matrix4,Object3D} from 'three';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const {Walker}=await import('../src/people.ts'),{Anim,jumpHeight,FIGURE_SIZE}=await import('../src/figures.ts');
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/tiles.ts',root),'utf8'),ast=ts.createSourceFile('tiles.ts',source,ts.ScriptTarget.Latest,true),klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld');
const names=['levelAt','lowestBridge','surfaceAt','guess','below','landingAt','track','cellAt','view'];
function constant(file,name){const text=readFileSync(new URL(file,root),'utf8'),node=ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);for(const s of node.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(node)===name)return d.initializer.getText(node);throw Error('missing '+name);}
const constants=[['src/tiles.ts','CLIMB'],['src/tiles.ts','RES'],['src/ground.ts','FASCIA'],['src/roofSurface.ts','ROOFTOP']].map(([f,n])=>`const ${n}=${constant(f,n)};`).join('\n');
const printed=names.map(name=>{const m=klass.members.find(n=>n.name?.getText(ast)===name);if(!m)throw Error('missing method '+name);return m.getText(ast);});
const compiled=ts.transpileModule(`${constants}\nexport const methods={${printed.join(',\n')}};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {methods}=await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const raw=readFileSync(new URL('public/figures.glb',root)),json=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const clips=Object.fromEntries(json.animations.filter(a=>['idle','walk','jog','run','jump','fall','getup'].includes(a.name)).map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>json.accessors[s.input].max[0]))*24);return [a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const on=(b,x,y)=>x>=b[0]&&y>=b[1]&&x<b[2]&&y<b[3],cases=[];
function add(name,{fps=60,height=10,deck=0,wet=false,roofs=[],walls=[],levels=[],initial={},flight=null,frames=300,input={move:1,turn:0},changes={},walk=false,fresh_jump=false}={}){
 FIGURE_SIZE.value=1;
 const data={height,deck,wet,roofs,walls,levels};
 if(deck!==0)data.levels=[{level:deck,box:[-100,-100,0,100],height},...levels];
 if(deck===10000){data.levels=levels;data.roofs=[{box:[-100,-100,0,100],height},...roofs];}
 const floor=(x,y,onWater=false)=>deck===0&&x<0?height:(onWater&&wet&&x>=0?-1:0);
 const cell=(x,y)=>walls.some(b=>on(b,x,y))||(wet&&x>=0)?255:0;
 const world={...methods,terrainRevision:1,facades:{stepAt:()=>false},terrainAt:floor,waterAt:(x)=>wet&&x>=0,rooftopAt:(x,y)=>Math.max(-Infinity,...data.roofs.filter(r=>on(r.box,x,y)).map(r=>r.height)),tileAt:()=>({grid:{at:cell},levels:data.levels.map(l=>({level:l.level,grid:{at:(x,y)=>on(l.box,x,y)?255:0},sample:()=>l.height}))})};
 const outcomes=[];const w=Object.create(Walker.prototype);Object.assign(w,{x:-1.5,y:0,h:0,z:0,speed:3.6,down:0,vx:3.6,vy:0,side:0,perch:0,level:deck,gz:height,flight,anim:new Anim({clips}),mesh:new Group(),body:new Group(),ring:new Object3D(),base:new Matrix4().makeScale(1.35,1.35,1.35),grid:world,world,splash:(helicopter)=>outcomes.push({splash:helicopter}),hurt:(points)=>outcomes.push({hurt_points:points}),...initial});
 if(!walk){w.anim.play('jump',true,.06);if(!flight&&!fresh_jump){w.anim.t=.4;w.z=jumpHeight(.4,1.1);}}
 if(flight)w.flight={...flight};
 w.sync();
 const start={x:w.x,y:w.y,h:w.h,z:w.z,speed:w.speed,vx:w.vx,vy:w.vy,side:w.side,down:w.down,perch:w.perch,level:w.level,gz:w.gz,flight:w.flight?{...w.flight}:null,animation:{name:w.anim.name,t:w.anim.t,from:w.anim.from,ft:w.anim.ft,w:w.anim.w,fade:w.anim.fade,blend:w.anim.blend,phase:w.anim.phase,gait:w.anim.gait}},states=[];
 for(let i=0;i<frames;i++){
  const change=changes[i]??{},ctl={move:0,turn:0,run:false,jump:false,strafe:false,aim:null,...input,...change.input};outcomes.length=0;
  if(change.knock)w.knock(...change.knock);
  const wasFlight=!!w.flight;
  w.update(1/fps,ctl);
  const a=w.anim,f=w.flight,canopy=w.body.children[0];
  states.push({input:{throttle:ctl.move,steer:ctl.turn,run:ctl.run,jump:ctl.jump,strafe:ctl.strafe,aim:ctl.aim},knock:change.knock??null,flight:f?{height:f.height,peak:f.peak,vz:f.vz,inflation:f.inflation,open:f.open,from_x:f.fromX,from_y:f.fromY,deck:f.deck}:null,pose:{body_rotation:w.body.rotation.toArray().slice(0,3),body_position:w.body.position.toArray(),canopy_scale:canopy?.scale.toArray()??[1,1,1],canopy_visible:canopy?.visible??false},walker:{x:w.x,y:w.y,h:w.h,z:w.z,speed:w.speed,vx:w.vx,vy:w.vy,side:w.side,down:w.down,perch:w.perch,level:w.level,gz:w.gz,phase:a.phase,animation:{name:a.name,t:a.t,from:a.from,ft:a.ft,w:a.w,fade:a.fade,blend:a.blend,phase:a.phase,gait:a.gait}},outcomes:{landed:wasFlight&&!w.flight&&!change.knock,splash:outcomes.some(o=>'splash'in o),hurt_points:outcomes.find(o=>'hurt_points'in o)?.hurt_points??0},draw_height:w.mesh.position.y});
 }
 cases.push({name,fps,data,initial:start,states});
}
for(const fps of [30,60,120])for(const deck of [0,1,10000])add(`ledge-${deck}-${fps}`,{fps,deck,frames:fps*2});
add('complete-captured-jump-to-flight',{fresh_jump:true,initial:{x:-2},height:10,frames:150});
add('held-jump-deploys-source-wing',{fresh_jump:true,initial:{x:-2},height:20,input:{move:.8,jump:true},frames:300});
add('ordinary-walk-does-not-start-flight',{walk:true,frames:50});
add('short-drop-no-flight',{height:1.5,frames:60});
add('negative-deck-no-flight',{deck:-1,height:-5,frames:60});
add('too-slow-no-flight',{initial:{speed:.5,vx:.5},input:{move:.1},frames:40});
add('blocked-landing-probes',{walls:[[0,-100,10,100]],frames:50});
add('roof-above-probes',{roofs:[{box:[0,-100,10,100],height:12}],frames:50});
add('water-splash-return',{wet:true,deck:1,height:12,frames:180});
add('bank-water-side-not-quay',{wet:true,height:8,frames:160});
add('intermediate-harm',{height:18,frames:200});
add('fatal-drop',{height:26,frames:200});
add('bridge-landing',{height:15,levels:[{level:2,box:[0,-100,100,100],height:4}],frames:180});
add('roof-landing',{height:15,roofs:[{box:[0,-100,100,100],height:4}],frames:180});
add('deploy-flare-turn',{height:26,frames:500,changes:{5:{input:{jump:true}},80:{input:{move:-1,turn:.7}},81:{input:{move:-1,turn:.7}}},input:{move:-.5,turn:.2}});
add('flight-aim',{height:18,frames:250,input:{move:0,aim:{h:.4,mag:.6}},changes:{20:{input:{jump:true}}}});
add('knock-cancels-flight',{height:18,frames:30,changes:{12:{knock:[2,-1]}}});
const files=['src/people.ts','src/tiles.ts','src/figures.ts','src/ground.ts','src/roofSurface.ts','src/parachute.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/flight.json',root),JSON.stringify({source:'actual Walker update/leaveLedge/fly/sync/knock, actual Anim/parachute, AST-extracted TileWorld queries; deterministic input surfaces; no helicopter producer, fences empty',hashes,cases}));
console.log(`Exported ${cases.length} flight traces /${cases.reduce((n,c)=>n+c.states.length,0)} steps`);
