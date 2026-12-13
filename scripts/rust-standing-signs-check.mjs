// Existing ordinary Home route: real Source sign/parking placement and three views.
import assert from'node:assert/strict';import{readFileSync,writeFileSync}from'node:fs';import{join}from'node:path';import{createHash}from'node:crypto';import{walkSourceRoute}from'./rust-courier-walk.mjs';
const hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function auditRoadSigns(root){const path='public/data/ujezd_now/tiles/2_1.json',raw=readFileSync(join(root,path)),tile=JSON.parse(raw),signRaw=readFileSync(join(root,'public/data/ujezd_now/traffic-signs.json')),asset=JSON.parse(signRaw),ordinal=891,point=asset.points[ordinal];assert.deepEqual(point,[-12,-99,1,274]);assert.equal(asset.signs[point[2]],'crossing');const edge=tile.walk.find(e=>e.id==='3735951445>3974477229>0');assert(edge&&!edge.bridge&&!edge.tunnel&&!(edge.level??0));const a=edge.pts[0],b=edge.pts.at(-1),dx=b[0]-a[0],dy=b[1]-a[1],angle=point[3]*Math.PI/180,front=[Math.sin(angle),-Math.cos(angle)],view=point.slice(0,2).map((v,i)=>v+front[i]*4),t=Math.max(0,Math.min(1,((view[0]-a[0])*dx+(view[1]-a[1])*dy)/(dx*dx+dy*dy))),goal=[a[0]+t*dx,a[1]+t*dy];assert(Math.hypot(goal[0]-point[0],goal[1]-point[1])<5);assert((goal[0]-point[0])*front[0]+(goal[1]-point[1])*front[1]>1.5,'ordinary footway must see the actual Source front face');return{tile:[2,1],point:point.slice(0,2),goal,edge:edge.id,ordinal,kind:'crossing',metadata_sha256:hash(raw),raw_sign_sha256:hash(signRaw),source_sha256:hash(readFileSync(join(root,'src/signs.ts'))),scope:'Authentic Home signs/paid-parking art, ordinary public footway, eye/third view and Source-hidden overhead. No global-post-union, OSM extrusion or performance qualification.'};}
export function roadSignStatus(s){const family=s.traffic_signs;assert(family&&!family.error&&!family.waiting&&family.renderer?.ready,'actual current standing-sign family readiness');const page=family.tiles.find(p=>p.ticket.tile.join('_')==='2_1');assert(page?.requested&&page.ready&&!page.error&&page.source.points>=24&&page.source.groups>0&&page.source.vertices>0);assert.equal(page.source.directions,0,'original Ujezd direction domain');assert(family.gpu_bytes>0&&family.cpu_bytes>0&&family.renderer.gpu_bytes<=family.gpu_bytes);return page;}
export function roadSignCapture(s,{street=true}={}){roadSignStatus(s);assert.equal(s.traffic_signs.renderer.visible,street);if(street)assert(s.capture_draw.road_sign_draws>0&&s.capture_draw.road_sign_triangles>0,'actual sign triangles were not drawn');else assert.equal(s.capture_draw.road_sign_draws,0,'Source signs are hidden in overhead');}
// An approach to a tight crossing can stall against the inside corner.
// Turn once along the outgoing footway with ordinary controls, then let
// walkSourceRoute query a fresh path from the actual resulting position.
function crossingTurn(out) {
  let tried = false;
  return async ({call, advance, status, check, way, index}) => {
    const p = status().game.walker, corner = way.points[index];
    if (tried || index === 0 || Math.hypot(p.x - corner[0], p.y - corner[1]) > 1.5) return false;
    const next = way.points.slice(index + 1).find(([x,y]) => Math.hypot(x - corner[0], y - corner[1]) >= 1);
    if (!next || Math.hypot(next[0] - p.x, next[1] - p.y) > 4) return false;
    tried = true;
    await call({op:'capture', path:join(out,'return-corner.png')});
    // Make room before turning across the footway.
    for (let i = 0; i < 4; i++) {
      await advance({throttle:-0.8}, 6);
      check();
    }
    const here = status().game.walker;
    const yaw = wrap(Math.atan2(next[1] - corner[1], next[0] - corner[0]) - here.h);
    await call({op:'orbit', yaw, pitch:0});
    for (let i = 0; i < 10; i++) {
      await advance({throttle:0.8}, 6);
      check();
    }
    return true;
  };
}
export async function checkRoadSigns({call,step,shot,mark,out,source}){let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play);const origin=[s.game.walker.x,s.game.walker.y],heading=s.game.walker.h,paths=[],pictures=[];let serial=0,total=0;const guard=s=>assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.follow_camera.error===null);const recordWalkRoute=r=>{const bytes=Buffer.from(JSON.stringify(r));assert(bytes.length<=2*1024*1024&&(total+=bytes.length)<=8*1024*1024);const path='standing-sign-walk-'+serial+++'.json';writeFileSync(join(out,path),bytes);return{path,bytes:bytes.length,sha256:hash(bytes)};};async function walk(goal,label){paths.push(await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'standing-sign-'+label,endpointGap:.25,onObstruction:crossingTurn(out),arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.2,guard}));s=await step({},18);guard(s);}await walk(source.goal,'real-crossing');roadSignStatus(s);await call({op:'view',view:'eye'});s=await step({},12);for(let n=0;n<2;n++){const w=s.game.walker,e=s.camera.eye;s=await call({op:'orbit',yaw:wrap(Math.atan2(source.point[1]-w.y,source.point[0]-w.x)-w.h),pitch:Math.atan2(s.ground+2.35-e[1],Math.hypot(source.point[0]-e[0],source.point[1]+e[2]))});s=await step({},12);}for(const view of['eye','third','overhead']){const picture=await shot('source-standing-sign-'+view,view);roadSignCapture(picture,{street:view!=='overhead'});pictures.push({view,camera:picture.camera,draw:picture.capture_draw,source:picture.traffic_signs});}mark('source-standing-sign-three-views',s);await walk(origin,'returned');await call({op:'view',view:'eye'});s=await call({op:'status'});await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await call({op:'view',view:'third'});s=await step({},18);guard(s);return{source,paths,pictures,visual_review_required:true,precision_parity_claim:false,performance_qualified:false};}
