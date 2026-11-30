// Actual source readClips/inPlace and LifeSize.load kind fitting, CPU only.
import{registerHooks}from'node:module';import{readFileSync,writeFileSync}from'node:fs';import{createHash}from'node:crypto';import{gzipSync}from'node:zlib';import ts from'typescript';import*as THREE from'three';import{glbSkeleton}from'../assets/rocketbox/format.mjs';
import{fileURLToPath}from'node:url';import path from'node:path';
registerHooks({load(url,context,next){if(!url.endsWith('.ts'))return next(url,context);let s=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');if(url.endsWith('/rocketbox.ts'))s+='\nexport {GAITS,STANDING,UMBRELLA,LEFT_ARM,TURN,PHONE,PHONE_LOOK};';if(url.endsWith('/avatarDyes.ts'))s+='\nexport {wardrobe};';return{format:'module',shortCircuit:true,source:ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
globalThis.location??={search:''};globalThis.self??=globalThis;
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/rocketbox.ts',root),'utf8');
const{GAITS,STANDING,UMBRELLA,LEFT_ARM,TURN,PHONE,PHONE_LOOK}=await import('../src/rocketbox.ts');const{readClips,inPlace,CLIPS}=await import('../src/rocketboxClips.ts');
const buffer=p=>{const b=readFileSync(new URL(p,root));return b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);};const byName=readClips(buffer('public/rocketbox/clips.bin')),figureActions=readClips(buffer('public/rocketbox/actions.bin'));
const start=source.indexOf('const hips = g.scene.getObjectByName(\'Bip01\')?.position.y'),end=source.indexOf('this.baseKinds[avatar]',start);if(start<0||end<0)throw Error('source kind fitting moved');
const body=ts.transpileModule(source.slice(start,end)+'\nreturn kind;',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const make=new Function('g','byName','sex','name','GAITS','STANDING','UMBRELLA','LEFT_ARM','inPlace','THREE','CLIPS',body);
export function sourceKind(name,sex){const{root:scene}=glbSkeleton(new URL(`public/rocketbox/${name}.glb`,root));const kind=make.call({figureActions},{scene},byName,sex,name,GAITS,STANDING,UMBRELLA,LEFT_ARM,inPlace,THREE,CLIPS);return{scene,kind};}
export const sourceAction=key=>!!figureActions[key];
export const sourceTurn=TURN;
export const sourcePhone={geometry:PHONE,material:PHONE_LOOK};
if(process.argv[1]&&path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
const cases=[];
const packed=values=>{const bytes=Buffer.alloc(values.length*4);values.forEach((v,i)=>bytes.writeFloatLE(v,i*4));let h=0xcbf29ce484222325n;for(const v of bytes)h=BigInt.asUintN(64,(h^BigInt(v))*0x100000001b3n);return{count:values.length,fnv64:h.toString(16).padStart(16,'0'),head:[...values.slice(0,8)],tail:[...values.slice(-8)]};};
for(const[name,sex]of[['female-adult-01','f'],['male-adult-13','m']]){
 const{scene,kind}=sourceKind(name,sex);
 cases.push({identity:name,hips:scene.getObjectByName('Bip01').position.y,standing:kind.standing,contact_phase:kind.contactPhase,stride:kind.stride,seated_hips:kind.seatedHips.toArray(),clips:Object.entries(kind.clips).map(([key,c])=>({key,name:c.name,duration:c.duration,tracks:c.tracks.map(t=>({name:t.name,times:packed(t.times),values:packed(t.values)}))}))});
}
const hash=b=>createHash('sha256').update(b).digest('hex');writeFileSync(new URL('rust/tests/fixtures/avatar-clips.json.gz',root),gzipSync(JSON.stringify({source_hash:hash(Buffer.from(source)),reader_hash:hash(readFileSync(new URL('src/rocketboxClips.ts',root))),clips_hash:hash(readFileSync(new URL('public/rocketbox/clips.bin',root))),actions_hash:hash(readFileSync(new URL('public/rocketbox/actions.bin',root))),cases,qualification:'Actual source packed clip reader, inPlace and LifeSize.load kind fitting; CPU Three objects, no game/browser/GPU execution'})));
console.log(`Exported ${cases.map(c=>`${c.identity}:${c.clips.length}`).join(', ')} actual fitted source clips`);
}
