import test from 'node:test';
import assert from 'node:assert/strict';
import {lookout} from './rust-tram-lookout.mjs';

const car={id:{slot:69,generation:2},class:'hatch',x:20,y:1.55,h:Math.PI,vx:-10,vy:0};
const straight=lookout([[0,0],[12,0],[38,0],[60,0]]);

test('driver slows for a standing oncoming car and releases after it steers clear',()=>{
  const moving=straight(0,8,[car]);
  const stopped=straight(0,8,[{...car,vx:0}]);
  assert(moving.limit < stopped.limit && stopped.limit<8);
  assert(stopped.cars[0].conflicting);
  assert.equal(straight(0,8,[{...car,y:2.8}]).limit,Infinity);
  assert.equal(straight(0,8,[{...car,x:3.7,vx:0}]).limit,0);
  assert.equal(straight(25,4,[car]).limit,Infinity);
});

test('a braking estate starts to turn across the track at Arbesovo náměstí',()=>{
  const estate={...car,class:'estate',x:35.48,y:3.1,vx:-4.59,vy:.032,braking:true};
  const careful=straight(0,3.8,[estate]);
  assert.equal(careful.limit,4.35);
  assert(!careful.cars[0].conflicting);
  const crossing={...estate,x:16.12,vy:-.275,angular_velocity:.22};
  const turning=straight(0,6.29,[crossing]);
  assert(turning.cars[0].sweep);
  assert(turning.limit<careful.limit);
  for(const clear of [{vx:0,vy:0},{vy:.5},{y:-3.1},{braking:false}]){
    assert.equal(straight(0,5,[{...estate,...clear}]).limit,Infinity);
  }
});

test('check both directions of crossing traffic and a departing lane',()=>{
  for(const sign of [-1,1]){
    const cut={...car,x:14,y:4*sign,h:-sign*Math.PI/2,vx:0,vy:-3.5*sign};
    assert(straight(0,7,[cut]).limit < 7);
    assert.equal(straight(0,7,[{...cut,vy:3.5*sign}]).limit,Infinity);
  }
  assert.equal(straight(0,7,[{...car,h:0,vx:9}]).limit>7,true);
});

test('follow the rails round a corner and ignore cars on their tangent',()=>{
  const turn=lookout([[0,0],[10,0],[10,0],[10,65]]);
  const cutting={...car,x:10,y:14,h:Math.PI/2,vx:0,vy:0};
  const result=turn(7,7,[cutting,car]);
  assert.equal(result.cars.length,1);
  assert.equal(result.cars[0].ahead,17);
  assert(result.limit < 7);
  assert.equal(turn(7,7,[]).limit,Infinity);
});
