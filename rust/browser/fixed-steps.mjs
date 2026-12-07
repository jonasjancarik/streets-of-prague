// Nominal/control frames are exactly1/60s; Source keeps its real up-to12x
// world scale. Preserve the existing <=8-frame picture/IO batch boundary.
const DT=1/60;
const check=(okay,message)=>{if(!okay)throw Error(message);};
export async function stepControlFrames(game,count,input,{ready,advance,advanceBatch,pollPad,stopped,message,now=()=>performance.now(),sleep=ms=>new Promise(r=>setTimeout(r,ms))}){
 check(Number.isInteger(count)&&count>=1&&count<=600,'bounded fixed-step count');
 const started=now(),beforeWorld=game.completed_steps();let calls=0;
 const read=()=>JSON.parse(game.frame_receipt());
 const run=async(frames,expectedSerial=null)=>{
  check(now()-started<=90000,'fixed frames await actual Source readiness');
  await ready();
  const nominal=game.completed_control_frames(),world=game.completed_steps();
  const controls=[input.throttle||0,input.steer||0,!!input.brake,!!input.run,!!input.strafe];
  if(frames)advanceBatch(frames,...controls);else advance(0,...controls);calls++;
  const completed=Number(game.completed_control_frames()-nominal),accepted=Number(game.completed_steps()-world),r=read();
  check(expectedSerial===null||r.serial===expectedSerial,'retained control frame cancelled or replaced');
  check(Number.isInteger(completed)&&completed>=0&&completed<=(frames||1),'invalid accepted nominal frame receipt');
  check(Number.isInteger(accepted)&&accepted>=0&&accepted<=96,'invalid accepted Source world count');
  check(Number.isSafeInteger(r.completed)&&BigInt(r.completed)===game.completed_control_frames(),'nominal frame counter/receipt mismatch');
  check(Number.isSafeInteger(r.world_accepted)&&r.world_accepted>=0&&r.world_accepted<=r.world_due
    &&r.world_remaining===r.world_due-r.world_accepted-(r.world_discarded||0),'invalid retained Source world receipt');
  check(BigInt(r.world_before)+BigInt(r.world_accepted)===game.completed_steps(),'Source world counter/receipt mismatch');
  check(!r.complete||completed>0,'nominal completion must acknowledge its actual whole frame');
  check(!r.complete||!game.control_frame_pending(),'completed nominal frame still retains input');
  if(!completed||game.control_frame_pending()){check(!stopped(),message()||'Source host stopped');await sleep(2);}
  return {completed,accepted,receipt:r};
 };
 // A real RAF frame may already own input and a partial Source tail. Finish it
 // separately before offering any newly requested nominal/control frames.
 let warmFrames=0;const warmBefore=game.completed_steps();
 while(game.control_frame_pending()){const r=await run(0,read().serial);warmFrames+=r.completed;}
 const warmWorld=Number(game.completed_steps()-warmBefore);let completed=0,world=0,last=null,heldSerial=null;
 while(completed<count){
  const pending=game.control_frame_pending();
  check(heldSerial===null||pending,'retained control frame cancelled or replaced');
  const requested=pending?0:Math.min(8,count-completed);
  if(requested)pollPad(requested*DT);
  const r=await run(requested,heldSerial);world+=r.accepted;completed+=r.completed;
  check(r.receipt.mode==='paused'||r.receipt.mode==='preparing'||Math.abs(r.receipt.real_dt-DT)<1e-12,'scripted nominal frame is not1/60s');
  check(r.receipt.world_due<=12,'scripted Source scale exceeded12x');
  heldSerial=game.control_frame_pending()?r.receipt.serial:null;last=r.receipt;
 }
 await ready();
 const accepted=Number(game.completed_steps()-beforeWorld);
 check(accepted===warmWorld+world,'scripted/warm world receipt lost accepted ticks');
 return {requested_frames:count,completed_frames:completed,accepted_world_steps:accepted,warm_frames:warmFrames,warm_world_steps:warmWorld,commanded_world_steps:world,calls,last};
}
