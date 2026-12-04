import assert from 'node:assert/strict';
export function serviceDents(s, dents) {
 const rows=dents?.rows,blows=s.vehicle_damage?.blows??[];
 assert(rows?.length===8&&blows.length<=8,'actual service body draw rows absent');
 const expected=Array.from({length:8},(_,i)=>{const b=blows[i];return b?[[b.x,b.y,b.z,b.landed?-b.r:b.r],[b.dx,b.dy,b.dz,b.depth]]:[[0,0,0,0],[0,0,0,0]];});
 assert(rows.every((r,i)=>r.length===2&&r.every((v,j)=>v.length===4&&v.every((n,k)=>Number.isFinite(n)&&Math.fround(n)===Math.fround(expected[i][j][k])))),'service picture lost or borrowed another body Source blow rows');
 return {blows:blows.length,rows};
}
