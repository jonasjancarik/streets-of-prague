// Extract the actual host composition statements, not a second controller model.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import * as THREE from 'three';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/main.ts',root),'utf8'),ast=ts.createSourceFile('main.ts',source,ts.ScriptTarget.Latest,true);
let aim,yaw,update;
function visit(n){
 if(ts.isIfStatement(n)){
  const text=n.getText(ast);
  if(text.startsWith('if (eyes && ctl.aim && !inCar && !inHeli'))aim=text;
  if(text.startsWith('if (eyes && eyes.yaw && walker.down <= 0)'))yaw=text;
 }
 if(ts.isExpressionStatement(n)&&n.getText(ast)==='walker.update(dt, eyes ? { ...ctl, strafe: true } : ctl);')update=n.getText(ast);
 ts.forEachChild(n,visit);
}visit(ast);
if(!aim||!yaw||!update)throw Error('source controller statements moved');
const wrapped=`return function reference(ctl,walker,eyes){const inCar=null,inHeli=null,ride={on:false},passenger=()=>false,boats={me:null},funicular={me:null},ferries={me:null},dt=1/60;let result;walker.update=(dt,c)=>result=c;${aim}\n${yaw}\n${update}\nreturn {controls:result,h:walker.h,yaw:eyes?.yaw??0};}`;
const run=new Function('THREE',ts.transpileModule(wrapped,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)(THREE),cases=[];
for(const view of ['overhead','third','eye'])for(const flight of [false,true])for(const down of [0,.1,-.01])for(const yaw of [0,-35,172])for(const input of [
 {move:1,turn:.4,run:false,jump:false,brake:false},
 {move:0,turn:0,run:false,jump:true,brake:false,aim:{h:Math.PI/2,mag:.9}},
 {move:0,turn:0,run:false,jump:false,brake:false,aim:{h:-.8,mag:.900001}},
 {move:0,turn:0,run:true,jump:false,brake:false,aim:{h:2.2,mag:.4}},
]){
 const ctl=structuredClone(input),walker={h:.7,down,flight:flight?{}:null},eyes=view==='overhead'?null:{yaw,pitch:0,third:view==='third'},result=run(ctl,walker,eyes);
 const fields=c=>({throttle:c.move,steer:c.turn,run:c.run,jump:c.jump,handbrake:c.brake,aim:c.aim??null,strafe:!!c.strafe});
 cases.push({view,flight,down,yaw:yaw*Math.PI/180,input:fields(input),controls:fields(result.controls),h:result.h,remaining_yaw:result.yaw*Math.PI/180});
}
writeFileSync(new URL('rust/tests/fixtures/player-controls.json',root),JSON.stringify({source:'actual main.ts aim conversion, look consumption and Walker.update call; ground/flight composition, VR/boarding disabled',hash:createHash('sha256').update(source).digest('hex'),cases}));
console.log(`Exported ${cases.length} source view/controller compositions`);
