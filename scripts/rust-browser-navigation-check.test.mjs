import assert from 'node:assert/strict';
import {test} from 'node:test';
import {mapPicturePublished,assertMapClockHeld} from './rust-browser-navigation-check.mjs';

test('published paused map is ready without any additional world frame',()=>{
 const previous=globalThis.__rust;
 let frames=50,revision=25,count=756,segments=new Float32Array(4*count),width=800,shown=true,paused=true;
 globalThis.__rust={status:()=>({frames}),map:{shown:()=>shown,paused:()=>paused,view:()=>({picture:{revision,segments:count}}),segments:()=>segments,canvas:()=>({width,height:600,backing:[1600,1200]})}};
 try{
  assert.equal(mapPicturePublished(),true);assert.equal(frames,50);
  assert.equal(globalThis.__rust.status().frames>50+2,false,'old frame wait cannot pass with the loop stopped');
  revision=null;assert.equal(mapPicturePublished(),false);revision=0;assert.equal(mapPicturePublished(),true,'first revision is valid');
  segments=null;assert.equal(mapPicturePublished(),false);segments=new Float32Array(4*count-1);assert.equal(mapPicturePublished(),false);
  segments=new Float32Array(4*count);width=0;assert.equal(mapPicturePublished(),false);width=800;
  shown=false;assert.equal(mapPicturePublished(),false);shown=true;paused=false;assert.equal(mapPicturePublished(),false);
 }finally{if(previous===undefined)delete globalThis.__rust;else globalThis.__rust=previous;}
});
test('presentation can advance while every paused simulation clock must hold',()=>{
 const before={frames:50,fixed_steps:1200,game:{paused:true,elapsed:20},progress:{clock:40000}};
 const after=structuredClone(before);after.frames+=4;assertMapClockHeld(before,after);
 after.fixed_steps++;assert.throws(()=>assertMapClockHeld(before,after),/fixed steps/);after.fixed_steps--;
 after.game.elapsed+=1/60;assert.throws(()=>assertMapClockHeld(before,after),/Game time/);after.game.elapsed=before.game.elapsed;
 after.progress.clock++;assert.throws(()=>assertMapClockHeld(before,after),/Source time/);after.progress.clock--;
 after.game.paused=false;assert.throws(()=>assertMapClockHeld(before,after),/actual Game paused/);
});
