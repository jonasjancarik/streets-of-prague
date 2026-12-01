// Actual generated cache checks only. Launches no game, browser or GPU.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {authenticateFacadeBytes,authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2),option=k=>args.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);
assert(option('cache'),'--cache=DIR with an actual generated cache required');
const directory=resolve(root,option('cache')),data=resolve(root,option('data')??'public/data/praha_now'),point=[-4191.708683118932,2248.0276864637276];
const indexRaw=readFileSync(join(data,'index.json')),bytes=readFileSync(join(directory,'tiles/52_61.facades.bin')),read=path=>readFileSync(join(data,path));
const proof=authenticateInitialFacadeCache({directory,data,indexRaw,point});assert.equal(proof.tile,'52_61');assert(proof.tin&&proof.groups>0);
const wrong=JSON.parse(indexRaw);wrong.area='unrelated';assert.throws(()=>authenticateFacadeBytes(bytes,Buffer.from(JSON.stringify(wrong)),point,read));
assert.throws(()=>authenticateFacadeBytes(bytes,indexRaw,[0,0],read));
const corrupt=Buffer.from(bytes);corrupt[corrupt.length-1]^=1;assert.throws(()=>authenticateFacadeBytes(corrupt,indexRaw,point,read));
assert.throws(()=>authenticateFacadeBytes(bytes.subarray(0,63),indexRaw,point,read));
assert.throws(()=>authenticateFacadeBytes(bytes,indexRaw,point,path=>{const b=read(path);if(path==='tiles/52_61.tin.bin.gz'){const bad=Buffer.from(b);bad[0]^=1;return bad;}return b;}));
// Re-seal the payload after removing the required TIN claim: fail on provenance,
// not merely on the earlier whole-payload integrity guard.
const m=JSON.parse(bytes.subarray(64,64+bytes.readUInt32LE(12))),oldEnd=64+Math.ceil(bytes.readUInt32LE(12)/4)*4;
delete m.input_hashes['tiles/52_61.tin.bin.gz'];
const text=Buffer.from(JSON.stringify(m)),body=Buffer.concat([text,Buffer.alloc((4-text.length%4)%4),bytes.subarray(oldEnd)]),header=Buffer.from(bytes.subarray(0,64));
header.writeUInt32LE(text.length,12);header.writeUInt32LE(body.length,24);createHash('sha256').update(body).digest().copy(header,32);
assert.throws(()=>authenticateFacadeBytes(Buffer.concat([header,body]),indexRaw,point,read),/required facade input hash absent/);
console.log(JSON.stringify({passed:true,proof,game_or_gpu_run:false}));
