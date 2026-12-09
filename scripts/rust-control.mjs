// One typed native command (or an ordered command array) from JSON on stdin.
import {connect} from 'node:net';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
async function send(value,port,signal,onTiming){signal?.throwIfAborted();return new Promise((resolve,reject)=>{
 const began=onTiming?performance.now():0;let connected=null,firstByte=null,decodeParse=0;const request=JSON.stringify(value)+'\n';
 let settled=false;const finish=(error,result)=>{if(settled)return;settled=true;signal?.removeEventListener('abort',abort);if(onTiming){try{onTiming({op:value.op,request_bytes:Buffer.byteLength(request),response_bytes:bytes+(received?1:0),connect_wall_ms:connected===null?null:connected-began,first_byte_wall_ms:firstByte===null?null:firstByte-began,decode_parse_wall_ms:decodeParse,client_wall_ms:performance.now()-began,failed:!!error});}catch(timingError){error??=timingError;}}if(error)reject(error);else resolve(result);};
 const abort=()=>{finish(signal.reason);socket.destroy();};
 const chunks=[];let bytes=0,received=false;const socket=connect(port,'127.0.0.1',()=>{if(onTiming)connected=performance.now();socket.write(request);});
 signal?.addEventListener('abort',abort,{once:true});
 socket.setTimeout(20000,()=>{finish(Error('native command timeout'));socket.destroy();});socket.on('error',e=>finish(e));
 socket.on('close',()=>{if(!received)finish(Error('native command connection closed without a response'));});
 // Search only the new bytes. Full Source replies contain complete actor
 // rosters; rescanning/decoding every growing prefix makes framing quadratic.
 // Decode once after framing, including UTF-8 characters split across packets.
 socket.on('data',b=>{if(received||settled)return;if(onTiming&&firstByte===null)firstByte=performance.now();const end=b.indexOf(10),part=end<0?b:b.subarray(0,end);chunks.push(part);bytes+=part.length;if(end>=0){received=true;socket.end();try{const at=onTiming?performance.now():0;const result=JSON.parse(Buffer.concat(chunks,bytes).toString('utf8'));if(onTiming)decodeParse=performance.now()-at;if(result.error){const error=Error(result.error);Object.defineProperty(error,'native_reply',{value:result});finish(error);}else finish(null,result);}catch(e){finish(e);}}});
});}
// Capture is read-only until its frame is ready. IO/device recovery can publish
// the graphics owner before retained packets share the final camera. Yield only
// this exact readiness response; gameplay commands are never replayed.
export async function command(value,port=5787,{signal,onTiming}={}){
 if(onTiming!==undefined&&typeof onTiming!=='function')throw TypeError('optional command timing callback');
 const until=Date.now()+20000;
 for(;;){
  try{return await send(value,port,signal,onTiming);}catch(error){
   signal?.throwIfAborted();
   if(value?.op!=='capture'||error.native_reply?.scripted_first_producer_error||error.message!=='native presentation is preparing; retained packets do not yet share the current camera'||Date.now()>=until)throw error;
   await delay(30,undefined,{signal});
  }
 }
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
 const value=JSON.parse(readFileSync(0,'utf8'));let result;for(const item of Array.isArray(value)?value:[value])result=await command(item,Number(process.argv[2]||5787));console.log(JSON.stringify(result));
}
