// One typed native command (or an ordered command array) from JSON on stdin.
import {connect} from 'node:net';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
async function send(value,port,signal){signal?.throwIfAborted();return new Promise((resolve,reject)=>{
 let settled=false;const finish=(error,result)=>{if(settled)return;settled=true;signal?.removeEventListener('abort',abort);if(error)reject(error);else resolve(result);};
 const abort=()=>{finish(signal.reason);socket.destroy();};
 const chunks=[];let bytes=0,received=false;const socket=connect(port,'127.0.0.1',()=>socket.write(JSON.stringify(value)+'\n'));
 signal?.addEventListener('abort',abort,{once:true});
 socket.setTimeout(20000,()=>{finish(Error('native command timeout'));socket.destroy();});socket.on('error',e=>finish(e));
 socket.on('close',()=>{if(!received)finish(Error('native command connection closed without a response'));});
 // Search only the new bytes. Full Source replies contain complete actor
 // rosters; rescanning/decoding every growing prefix makes framing quadratic.
 // Decode once after framing, including UTF-8 characters split across packets.
 socket.on('data',b=>{if(received||settled)return;const end=b.indexOf(10),part=end<0?b:b.subarray(0,end);chunks.push(part);bytes+=part.length;if(end>=0){received=true;socket.end();try{const result=JSON.parse(Buffer.concat(chunks,bytes).toString('utf8'));if(result.error)finish(Error(result.error));else finish(null,result);}catch(e){finish(e);}}});
});}
// Capture is read-only until its frame is ready. IO/device recovery can publish
// the graphics owner before retained packets share the final camera. Yield only
// this exact readiness response; gameplay commands are never replayed.
export async function command(value,port=5787,{signal}={}){
 const until=Date.now()+20000;
 for(;;){
  try{return await send(value,port,signal);}catch(error){
   signal?.throwIfAborted();
   if(value?.op!=='capture'||error.message!=='native presentation is preparing; retained packets do not yet share the current camera'||Date.now()>=until)throw error;
   await delay(30,undefined,{signal});
  }
 }
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
 const value=JSON.parse(readFileSync(0,'utf8'));let result;for(const item of Array.isArray(value)?value:[value])result=await command(item,Number(process.argv[2]||5787));console.log(JSON.stringify(result));
}
