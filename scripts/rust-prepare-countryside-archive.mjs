// Authenticate the actual PMTiles file once with bounded offline reads. Runtime
// verifies only requested chunks; this is derived metadata, never a map rewrite.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import zlib from 'node:zlib';
const root=path.resolve(import.meta.dirname,'..'),args=process.argv.slice(2),opt=(k,d)=>args.find(a=>a.startsWith(k+'='))?.slice(k.length+1)??d;
const file=path.resolve(opt('--archive',path.join(root,'public/data/countryside/central-bohemia.pmtiles'))),out=path.resolve(opt('--out',path.join(root,'rust/assets/countryside-archive-v1.json')));
const sha=b=>crypto.createHash('sha256').update(b).digest('hex'),fd=fs.openSync(file,'r'),stat=fs.fstatSync(fd),chunk=1024*1024;
try {
 const header=Buffer.alloc(127);if(fs.readSync(fd,header,0,127,0)!==127||header.subarray(0,8).toString('hex')!=='504d54696c657303'||header[97]!==2||header[98]!==2||header[99]!==1)throw Error('Actual Source PMTiles3 gzip/MVT absent');
 const offset=Number(header.readBigUInt64LE(24)),length=Number(header.readBigUInt64LE(32));if(length>4*chunk||offset+length>stat.size)throw Error('Actual metadata bounds');const metadata=Buffer.alloc(length);if(fs.readSync(fd,metadata,0,length,offset)!==length)throw Error('Short actual metadata');const raw=zlib.gunzipSync(metadata,{maxOutputLength:16*chunk}),identity=JSON.parse(raw);
 const chunks=[],all=crypto.createHash('sha256'),buffer=Buffer.alloc(chunk);
 for(let at=0;at<stat.size;at+=chunk){const n=Math.min(chunk,stat.size-at);if(fs.readSync(fd,buffer,0,n,at)!==n)throw Error('Short actual archive');const b=buffer.subarray(0,n);all.update(b);chunks.push(sha(b));}
 const next=fs.fstatSync(fd);if(next.size!==stat.size||next.mtimeMs!==stat.mtimeMs)throw Error('Archive changed during authentication');
 const result={version:1,bytes:stat.size,chunk_bytes:chunk,sha256:all.digest('hex'),header_sha256:sha(header),metadata_sha256:sha(raw),metadata:identity,chunks};fs.writeFileSync(out,JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify({bytes:result.bytes,sha256:result.sha256,chunks:chunks.length,descriptor_bytes:fs.statSync(out).size,descriptor_sha256:sha(fs.readFileSync(out))}));
} finally {fs.closeSync(fd);}
