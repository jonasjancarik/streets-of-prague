// One typed native command (or an ordered command array) from JSON on stdin.
import {connect} from 'node:net';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
export async function command(value,port=5787){return new Promise((resolve,reject)=>{
 let text='';const socket=connect(port,'127.0.0.1',()=>socket.write(JSON.stringify(value)+'\n'));
 socket.setTimeout(20000,()=>{socket.destroy();reject(Error('native command timeout'));});socket.on('error',reject);
 socket.on('close',()=>{if(!text.includes('\n'))reject(Error('native command connection closed without a response'));});
 socket.on('data',b=>{text+=b;if(text.includes('\n')){socket.end();try{const result=JSON.parse(text.split('\n')[0]);if(result.error)reject(Error(result.error));else resolve(result);}catch(e){reject(e);}}});
});}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
 const value=JSON.parse(readFileSync(0,'utf8'));let result;for(const item of Array.isArray(value)?value:[value])result=await command(item,Number(process.argv[2]||5787));console.log(JSON.stringify(result));
}
