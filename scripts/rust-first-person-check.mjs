// Installed F11 actions on the route harness's confirmed owned child.
// CPU syntax checks do not qualify the actual camera, input or device path.
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pointer} from './rust-ui-pointer-check.mjs';

const SOURCE_QUALITY=manualQualitySourceRows(readFileSync(new URL('../src/graphics.ts',import.meta.url),'utf8'));
// Auto can genuinely publish Source Medium/Low (samples0). Authenticate the
// accepted intent and CURRENT paid GPU targets, not a hard-coded startup4.
export function acceptedRenderSamples(s){
  const g=s.settings?.graphics,i=g?.source_inputs,a=g?.antialiasing,l=s.shared_lighting,r=g?.resolution;
  assert(i&&a&&l?.active&&l.ready&&!g.source_input_error,'accepted Source lighting/AA intent unavailable');
  assert(i.samples===0||i.samples===4,'unrecognized Source AA intent');
  assert.equal(a.source_samples,i.samples,'AA intent differs from accepted Source inputs');
  const samples=i.samples===0?1:4;
  assert.equal(a.physical_samples,samples,'current AA owner differs from accepted Source intent');
  assert.equal(l.hdr_samples,samples,'current HDR differs from accepted Source AA');
  const choice=g.view?.choice;assert(['auto','custom',...Object.keys(SOURCE_QUALITY)].includes(choice),'actual selected Source quality unavailable');
  if(choice==='auto'){
    assert(g.automatic?.enabled&&g.automatic.accepted===i.tier&&g.view.auto_tier===i.tier,'Auto has another accepted Source tier');
    assert.equal(i.samples,SOURCE_QUALITY[i.tier]?.samples,'Auto AA differs from canonical Source tier');
  }else if(choice!=='custom'){
    assert.equal(i.tier,choice);assert.equal(i.samples,SOURCE_QUALITY[choice].samples,'manual AA differs from canonical Source tier');
  }
  assert(r?.viewport_matches_window&&r.render_extent?.length===2&&r.render_extent.every(v=>Number.isSafeInteger(v)&&v>0),'current paid render extent unavailable');
  assert.deepEqual(l.hdr_extent,r.render_extent,'HDR extent belongs to another current target');
  assert(Number.isSafeInteger(r.target_owned_gpu_bytes)&&r.target_owned_gpu_bytes>0&&r.current_credit?.[0]>0&&r.current_credit[1]===r.target_owned_gpu_bytes,'actual current target credit mismatch');
  assert(Number.isSafeInteger(l.hdr_target_bytes)&&l.hdr_target_bytes>0&&l.hdr_target_bytes<=r.target_owned_gpu_bytes,'current HDR target is not covered by its owner');
  if(l.stone_samples!==undefined)assert.equal(l.stone_samples,samples,'current stone pipeline AA mismatch');
  if(l.post?.renderer?.samples!==undefined)assert.equal(l.post.renderer.samples,samples,'current post pipeline AA mismatch');
  return samples;
}

const key = 'firstPersonOptions';
const keyFile = (profile,name) => join(profile, `kv-${Buffer.from(name).toString('hex')}.json`);
const file = profile => keyFile(profile,key);
// Raw canonical Source preference value (FileStorage stores the exact string).
function readSettings(profile,name) {
  const path=keyFile(profile,name);
  return existsSync(path)?readFileSync(path,'utf8'):null;
}
const freeze = s => ({elapsed:s.game.elapsed,clock:s.progress.clock,
  walker:[s.game.walker.x,s.game.walker.y,s.game.walker.h],car:s.game.car});
function prefs(s) {
  const p=s.first_person_settings;
  assert(p&&Number.isFinite(p.fov)&&Number.isFinite(p.sensitivity),'native camera settings status unavailable');
  return p;
}
export function retainedFirstPerson(s, receipt, profile) {
  const p=prefs(s);
  assert.equal(p.fov,receipt.fov,'camera FOV did not survive scene/context recreation');
  assert.equal(p.sensitivity,receipt.sensitivity,'look sensitivity did not survive scene/context recreation');
  assert.equal(p.profile_mode,'Ready');
  const raw=JSON.parse(readFileSync(file(profile),'utf8'));
  assert.deepEqual(raw,receipt.persisted,'canonical camera preference changed during game save/load');
  assert.equal(p.motion,receipt.persisted.motion,'walking camera did not survive scene/context recreation');
  if(receipt.settings) {
    const r=receipt.settings;
    assert.equal(readSettings(profile,'playerView'),r.view,'camera choice changed during game save/load');
    assert.equal(readSettings(profile,'minimap'),r.minimap,'minimap choice changed during game save/load');
    assert.equal(readSettings(profile,'crashSlowMo'),r.crash_slow_mo,'gated crash value was rewritten');
    assert.equal(readSettings(profile,'motionBlur'),r.motion_blur,'motion blur choice changed during game save/load');
    assert.equal(s.settings.motion_blur_stored,r.motion_blur!=='off','loaded motion blur differs from its Source value');
    if(r.motion_blur_live)assert.equal(s.settings.motion_blur_applied,s.settings.motion_blur_stored&&!(s.shared_lighting.post?.state.blur_asked_off),'reload did not hand motion blur to its owner');
    assert.equal(s.settings.minimap,r.minimap!=='off','loaded minimap differs from its Source value');
    if(r.tunnels){assert.equal(readSettings(profile,'tunnelView'),r.tunnels);assert.equal(s.settings.tunnel_view,r.tunnels);}
    assert.equal(s.minimap.enabled,s.settings.minimap);
    assert.equal(s.settings.handling,'physical');
    if(r.graphics)retainedGraphics(s,r.graphics,profile);
  }
  return p;
}
export async function checkFirstPerson({call,step,shot,mark,profile,deviceLoss=false}) {
  let state=await call({op:'status'});
  assert(!state.game.driving&&!state.game.boarding.play&&!state.game.paused,
    'F11 route check requires completed ordinary car exit');
  assert.equal(prefs(state).profile_mode,'Ready');
  async function view(view) {
    state=await call({op:'view',view});
    state=await step({},30);
    return state.camera.fov;
  }
  const thirdFov=await view('third'),topFov=await view('overhead');
  await view('eye');
  const initial=prefs(state);
  assert.equal(state.camera.fov,initial.fov,'on-foot Eye did not use canonical loaded FOV');
  const before=freeze(state);
  state=await call({op:'first_person_settings',action:'toggle'});
  assert(prefs(state).open&&state.game.paused,'F11 failed to own pause');
  assert(!state.audio_context.running,'camera panel did not hold source audio clock');
  state=await step({throttle:1},30);
  assert.deepEqual(freeze(state),before,'camera-settings pause advanced gameplay or clock');
  async function action(action) {
    state=await call({op:'first_person_settings',action});
    assert(prefs(state).open&&state.game.paused);
    assert.deepEqual(freeze(state),before,'camera control advanced simulation');
    return prefs(state);
  }
  async function select(index) {
    for(let i=0;i<3&&prefs(state).selection!==index;i++)await action('down');
    assert.equal(prefs(state).selection,index);
  }
  async function repeat(actionName,count) {
    assert(count<=41,'bounded range traversal');
    for(let i=0;i<count;i++)await action(actionName);
  }
  await select(0);
  await repeat('left',41);assert.equal(prefs(state).fov,45);
  await action('right');assert.equal(prefs(state).fov,46,'FOV one-degree step unavailable');
  await repeat('right',41);assert.equal(prefs(state).fov,80);
  await repeat('left',20);assert.equal(prefs(state).fov,60);
  assert.equal(state.camera.fov,60,'paused on-foot Eye did not apply actual camera FOV');
  await select(1);
  await repeat('left',41);assert.equal(prefs(state).sensitivity,25);
  await action('right');assert.equal(prefs(state).sensitivity,30,'sensitivity five-percent step unavailable');
  await repeat('right',41);assert.equal(prefs(state).sensitivity,200);
  await repeat('left',15);assert.equal(prefs(state).sensitivity,125);
  assert.equal(prefs(state).last,'Stored','actual camera edit was not persisted');
  // Source "Walking camera" select: device, gentle, steady. The observer is the
  // flag the paused on-foot Eye frame actually consumed, not the stored value.
  await select(2);
  const startMotion=prefs(state).motion;
  async function eyeMotion() {
    state=await step({},2);
    assert.deepEqual(freeze(state),before,'paused walking-camera check advanced play');
    return prefs(state).eye_motion;
  }
  await repeat('left',2);assert.equal(prefs(state).motion,'device');
  const reduced=prefs(state).reduced_motion;
  assert(reduced===null||typeof reduced==='boolean','platform reduce-motion status unavailable');
  assert.equal(await eyeMotion(),reduced!==true,'device walking camera ignored the platform request');
  await action('right');assert.equal(prefs(state).motion,'gentle');
  assert.equal(await eyeMotion(),true,'gentle walking camera did not reach the Eye camera');
  await action('right');assert.equal(prefs(state).motion,'steady');
  assert.equal(await eyeMotion(),false,'steady walking camera still applied gait motion');
  assert.equal(readSettings(profile,'firstPersonOptions')&&JSON.parse(readSettings(profile,'firstPersonOptions')).motion,'steady');
  await action('right');assert.equal(prefs(state).motion,'steady','Walking camera passed its last option');
  await shot('first-person-walking-steady');
  await action('activate');assert.equal(prefs(state).motion,'device','Enter did not cycle Walking camera');
  for(let i=0;i<3&&prefs(state).motion!==startMotion;i++)await action('activate');
  assert.equal(prefs(state).motion,startMotion,'original walking camera not restored');
  await select(1);
  const persisted=JSON.parse(readFileSync(file(profile),'utf8'));
  assert.equal(persisted.fov,60);assert.equal(persisted.sensitivity,125);
  assert(['device','gentle','steady'].includes(persisted.motion));
  assert.equal(typeof persisted.vrShortView,'boolean');
  const receipt={fov:60,sensitivity:125,persisted,third_fov:thirdFov,overhead_fov:topFov,
    os_mouse_injection_checked:false,gpu_recreated:false};
  const panelCapture=await shot('first-person-settings','eye');
  assert.equal(prefs(panelCapture).fov,60);
  assert.equal(panelCapture.camera.fov,60);
  mark('f11-real-controls-persisted',state);
  if(deviceLoss) {
    const generation=state.graphics.generation;
    await call({op:'gpu_destroy'});
    const until=Date.now()+30000;
    do {
      state=await call({op:'status'});
      if(state.graphics?.ready&&!state.graphics.initializing)break;
      await new Promise(resolve=>setTimeout(resolve,30));
    } while(Date.now()<until);
    assert(state.graphics?.ready&&!state.graphics.initializing,'F11 GPU recreation timed out');
    assert.equal(state.graphics.generation,generation+1);
    retainedFirstPerson(state,receipt,profile);
    assert(prefs(state).open&&state.game.paused);
    assert.deepEqual(freeze(state),before,'GPU recreation advanced paused gameplay');
    receipt.gpu_recreated=true;
    mark('f11-gpu-owner-retained',state);
  }
  state=await call({op:'first_person_settings',action:'close'});
  assert(!prefs(state).open&&!state.game.paused,'F11 close did not restore running game');
  const eye=await shot('first-person-eye','eye');
  assert.equal(eye.camera.fov,60);
  assert(!eye.game.driving);
  assert.equal(await view('third'),thirdFov,'on-foot camera preference changed Third lens');
  assert.equal(await view('overhead'),topFov,'on-foot camera preference changed overhead lens');
  await view('third');
  // Open from an already-held ordinary pause, then close only the nested panel.
  state=await call({op:'pause',value:true});
  const held=freeze(state);
  state=await call({op:'first_person_settings',action:'toggle'});
  state=await call({op:'first_person_settings',action:'close'});
  assert(state.game.paused&&!prefs(state).open,'camera panel stole prior pause ownership');
  assert.deepEqual(freeze(state),held);
  state=await call({op:'pause',value:false});
  retainedFirstPerson(state,receipt,profile);
  mark('f11-eye-only-and-prior-pause',state);
  const settings=await checkSettings({call,step,shot,mark,profile,deviceLoss});
  receipt.settings=settings.receipt;
  retainedFirstPerson(settings.state,receipt,profile);
  return {state:settings.state,receipt};
}

// Pause menu -> Settings (shared sop_app::settings rows), same ordinary keys.
export async function checkSettings({call,step,shot,mark,profile,deviceLoss=false}) {
  let state=await call({op:'status'});
  assert(!state.game.paused&&!state.pause_menu.state.open&&!state.game.driving,
    'Settings check starts in ordinary on-foot play');
  assert.equal(state.settings.handling,'physical','Physical must be the only handling');
  const startView=state.settings.view,startMinimap=state.settings.minimap;
  assert.equal(startView,'third','Settings check expects the F11 route to end in Third');
  assert.equal(state.minimap.enabled,startMinimap);
  const minimapWasVisible=state.minimap.state.visible;
  const crash=readSettings(profile,'crashSlowMo');
  state=await call({op:'pause_menu',action:'toggle'});
  assert(state.pause_menu.state.open&&state.game.paused);
  const held=freeze(state);
  for(let i=0;i<7&&state.pause_menu.state.selected!==5;i++)state=await call({op:'pause_menu',action:'down'});
  assert.equal(state.pause_menu.state.selected,5,'pause menu has no Settings entry');
  state=await call({op:'pause_menu',action:'activate'});
  assert(state.settings.open&&state.pause_menu.state.open&&state.game.paused,
    'Settings did not open nested in the pause menu');
  assert.equal(state.settings.selected,'CameraView');
  async function act(action) {
    state=await call({op:'settings',action});
    assert(!state.error,state.error);
    assert(state.settings.open&&state.pause_menu.state.open&&state.game.paused);
    assert.deepEqual(freeze(state),held,'Settings advanced gameplay or clock');
    return state.settings;
  }
  async function select(row) {
    for(let i=0;i<9&&state.settings.selected!==row;i++)await act('down');
    assert.equal(state.settings.selected,row);
  }
  // Camera view: Source chip order From above, First person, Third person.
  await act('left');
  assert.equal(state.settings.view,'first');assert.equal(state.game.view,'eye');
  assert.equal(readSettings(profile,'playerView'),'first','Source playerView not written');
  await act('left');
  assert.equal(state.game.view,'overhead');assert.equal(readSettings(profile,'playerView'),'overhead');
  assert.equal((await act('left')).view,'overhead','camera view passed its first option');
  await shot('settings-camera-overhead');
  await act('right');await act('right');
  assert.equal(state.game.view,'third');assert.equal(readSettings(profile,'playerView'),'third');
  assert.equal(state.settings.last,'Stored');
  // First-person controls row opens the same F11 panel (controller-reachable).
  await select('FirstPerson');
  state=await call({op:'settings',action:'activate'});
  assert(state.first_person_settings.open&&state.settings.open&&state.game.paused,
    'Settings did not open the first-person controls');
  state=await call({op:'first_person_settings',action:'close'});
  assert(!state.first_person_settings.open&&state.settings.open&&state.game.paused,
    'closing first-person controls left Settings or the pause');
  assert.deepEqual(freeze(state),held);
  const graphics=await checkGraphics({call,held,shot,profile,state,deviceLoss});
  state=graphics.state;
  // Minimap: Source 'minimap' key, Off hides the actual minimap.
  await select('Minimap');
  await act(startMinimap?'right':'left');
  assert.equal(state.settings.minimap,!startMinimap);
  assert.equal(readSettings(profile,'minimap'),startMinimap?'off':'on');
  if(startMinimap) {
    state=await step({},2);
    assert.equal(state.minimap.state.visible,false,'minimap Off did not hide the minimap');
    assert.equal(state.minimap.frame,null,'hidden minimap still produced a frame');
    await shot('settings-minimap-off');
  }
  // Genuine Source tunnelView normal/wide/full; one published-rect pointer
  // activation joins the same canonical command path, with no gameplay advance.
  const tunnels=state.settings.tunnel_view;
  if(state.settings.tunnel_view_ready){
    const modes=['normal','wide','full'];assert(modes.includes(tunnels));
    await select('Tunnels');
    for(let i=0;i<3;i++){
      const expected=modes[(modes.indexOf(state.settings.tunnel_view)+1)%3];
      if(i===0){state=await pointer(call).item('settings',4);assert.deepEqual(freeze(state),held);}
      else await act('activate');
      assert.equal(state.settings.tunnel_view,expected);assert.equal(readSettings(profile,'tunnelView'),expected);
      assert.equal(state.shared_lighting.cutaway.mode,expected);
    }
    assert.equal(state.settings.tunnel_view,tunnels);
  }
  // Explicit gates: unchanged values, no invented edits.
  await select('CarHandling');
  for(const a of ['left','right','activate'])await act(a);
  assert.equal(state.settings.handling,'physical');
  await select('CrashSlowMo');
  for(const a of ['left','right','activate'])await act(a);
  assert.equal(readSettings(profile,'crashSlowMo'),crash,'crash slow motion gate wrote a preference');
  await shot('settings-gates');
  // Escape/B returns to the menu, which still owns the pause.
  state=await call({op:'settings',action:'back'});
  assert(!state.settings.open&&state.pause_menu.state.open&&state.game.paused,'Back left the pause menu');
  state=await call({op:'pause_menu',action:'activate'});
  assert(state.settings.open,'Settings did not reopen from the same entry');
  await select('Minimap');
  await act(startMinimap?'left':'right');
  assert.equal(state.settings.minimap,startMinimap);
  assert.equal(readSettings(profile,'minimap'),startMinimap?'on':'off');
  state=await call({op:'pause_menu',action:'toggle'}); // Escape inside Settings: back.
  assert(!state.settings.open&&state.pause_menu.state.open);
  state=await call({op:'pause_menu',action:'close'});
  assert(!state.pause_menu.state.open&&!state.game.paused,'menu close did not restore play');
  state=await step({},2);
  if(minimapWasVisible)assert.equal(state.minimap.state.visible,true,'minimap On did not return');
  const receipt={view:readSettings(profile,'playerView'),minimap:readSettings(profile,'minimap'),
    motion_blur:readSettings(profile,'motionBlur'),motion_blur_live:state.settings.motion_blur_applied!==null,
    tunnels:state.settings.tunnel_view_ready?readSettings(profile,'tunnelView'):null,
    crash_slow_mo:crash,eye_motion_checked:true,os_reduce_motion_toggled:false,graphics:graphics.receipt};
  mark('settings-camera-minimap-graphics-gates',state);
  return {state,receipt};
}

// UI policy checks at an admitted finite map edge cannot wait for unavailable
// outside-map casters. Preserve full coverage=false and distinguish that bounded
// scope, while refusing any missing declared tile, owner/epoch/interest mismatch.
export function peopleShadowReadiness(s,view){
  const g=s.sun_shadows?.gpu,c=s.sun_shadows?.coverage;
  const validInterest=i=>!!i&&Array.isArray(i.centre)&&i.centre.length===2&&i.centre.every(Number.isFinite)
    &&Array.isArray(i.bounds)&&i.bounds.length===2&&i.bounds.every(b=>Array.isArray(b)&&b.length===2&&b.every(Number.isFinite))
    &&i.bounds[0].every((v,a)=>v<=i.bounds[1][a]);
  const sameInterest=validInterest(g?.interest)&&validInterest(c?.interest)&&JSON.stringify(g.interest)===JSON.stringify(c.interest);
  const current=!!(g?.active&&Number.isSafeInteger(g.map_passes)&&g.map_passes>0&&c?.requested&&c.current_owner&&c.current_epoch&&c.bounds_valid
    &&Number.isSafeInteger(g.owner_epoch)&&g.owner_epoch===c.epoch&&sameInterest);
  const declared=!!(c&&Number.isSafeInteger(c.tiles)&&c.tiles>0&&c.undeclared_cells===0&&c.resident===c.tiles&&c.ready===c.tiles);
  const full=current&&declared&&c.clipped_map_edges===false&&c.coverage_ready===true&&g.coverage_ready===true;
  const bounded=current&&declared&&c.clipped_map_edges===true&&c.coverage_ready===false&&g.coverage_ready===false;
  const simple=s.settings?.graphics?.source_inputs?.people_simple;
  const policy=typeof simple==='boolean'&&g?.people_simple===(simple&&view==='overhead');
  return {ready:policy&&(full||bounded),policy,coverage_scope:full?'full':bounded?'finite_map_edge':'pending',
    full_coverage:g?.coverage_ready??false,clipped_map_edges:c?.clipped_map_edges??false,
    epoch:c?.epoch??null,tiles:c?.tiles??0,ready_tiles:c?.ready??0,undeclared_cells:c?.undeclared_cells??0,interest:c?.interest??null};
}
const GRAPHICS_KEYS=['graphics','graphicsCustom','reflections','water'];
// Settings > Graphics (Source Display rows) under the same held pause. The
// level remains gated; ready Water edits its independent Source key, while
// Glow and AO are Source setCustom through
// App::set_post_state; Wet streets is setReflections through
// App::set_reflections. Each change must reach its owner, or be refused with
// everything kept and nothing written, while gameplay, clock and body stay
// exactly as held (every key is checked against `held`).
async function checkGraphics({call,held,shot,profile,state,deviceLoss=false}) {
  const stored=()=>Object.fromEntries(GRAPHICS_KEYS.map(k=>[k,readSettings(profile,k)]));
  const g=()=>state.settings.graphics,view=()=>g().view;
  let people=null,probe=null,shadowFilter=null;
  async function act(action) {
    state=await call({op:'settings',action});
    assert(!state.error,state.error);
    assert(state.settings.open&&state.pause_menu.state.open&&state.game.paused,'Graphics left Settings or the pause');
    assert.deepEqual(freeze(state),held,'Settings > Graphics advanced gameplay, clock or body');
    if(g().shadow_resource_ready){assert.deepEqual(g().posed_lamp_resource_extent,view().shadows.lamp_level>=3?[6144,2048,1]:[1,1,1],'actual accepted posed-lamp texture extent');}
  }
  async function select(row) {
    for(let i=0;i<6&&state.settings.selected!==row;i++)await act('down');
    assert.equal(state.settings.selected,row);
  }
  // The post/mirror owners exist on this run's Source atmosphere profile.
  const live=state.settings.motion_blur_applied!==null;
  await select('Graphics');
  await act('activate');
  assert.equal(state.settings.page,'Graphics','Graphics row did not open the Graphics page');
  assert.equal(state.settings.selected,'Quality');
  const before=stored();
  // Graphics level: shown with its Source value, never a dead preset.
  await act('left');await act('right');
  if(state.settings.page==='Materials')await act('back');
  await act('activate');
  assert.deepEqual(stored(),before,'opening shadow controls wrote a preference');
  if(g().shadow_live_map_swap_ready){
    assert.equal(state.settings.page,'Shadows');
    if(g().shadow_live_filter_swap_ready&&[0,1,2].includes(view().shadows.edges)){
      await select('ShadowEdges');const initial=view().shadows.edges;let refused=null;const observed=[];
      for(let i=1;i<=3;i++){
        const before=stored(),quality=structuredClone(g().current_shadow_quality),n=g().refusals;await act('activate');
        if(g().refusals>n){assert.equal(view().refused,'ShadowEdges');assert.deepEqual(stored(),before,'refused Source filter wrote preferences');assert.deepEqual(g().current_shadow_quality,quality,'refused filter changed accepted resources');refused=g().last_error;break;}
        const edge=(initial+i)%3,soft=edge===2,blur=edge===0?1:2;
        assert.equal(view().shadows.edges,edge);assert(g().shadow_resource_ready);assert.equal(g().source_inputs.soft_shadows,soft);assert.equal(g().current_shadow_quality.soft,soft);assert.equal(g().current_shadow_quality.sun_blur,blur);
        const custom=JSON.parse(readSettings(profile,'graphicsCustom'));assert.equal(custom.softShadows,soft);assert.equal(custom.shadowBlur,blur);observed.push({edge,soft,blur});
        if(soft){const originalView=state.game.view;for(const camera of ['eye','third','overhead']){state=await call({op:'view',view:camera});assert.deepEqual(freeze(state),held);await shot('settings-shadow-soft-'+camera);}state=await call({op:'view',view:originalView});assert.deepEqual(freeze(state),held);}else await shot('settings-shadow-edges-'+edge);
      }
      if(!refused)assert.equal(view().shadows.edges,initial,'Source shadow edge cycle did not restore choice');
      shadowFilter={soft:g().source_inputs.soft_shadows,blur:g().source_inputs.shadow_blur,observed,refused};
    }
    if(g().people_shadows?.ready){
      await select('PeopleShadows');const initial=g().source_inputs.people_simple,initialView=state.game.view;let refused=null;const coverage=[];
      for(let i=0;i<2;i++){
        const before=stored(),n=g().refusals;await act('activate');
        if(g().refusals>n){assert.equal(view().refused,'PeopleShadows');assert.deepEqual(stored(),before,'refused people shadows wrote preferences');refused=g().last_error;break;}
        const simple=g().source_inputs.people_simple;assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).people,simple?'simple':'full');
        if(simple){
          for(const camera of ['overhead','eye','third']){
            state=await call({op:'view',view:camera});const until=Date.now()+90000;
            while(!peopleShadowReadiness(state,camera).ready){
              assert(!state.error,state.error);assert.deepEqual(freeze(state),held,'people shadow view advanced the paused game');assert(Date.now()<until,'actual people sun-map policy/declared-caster readiness');await new Promise(r=>setTimeout(r,30));state=await call({op:'status'});
            }
            coverage.push({view:camera,...peopleShadowReadiness(state,camera)});
            assert.equal(g().source_inputs.people_simple,true,'street override rewrote Source preference');await shot('settings-people-simple-'+camera);
          }
          state=await call({op:'view',view:initialView});assert.deepEqual(freeze(state),held);
        }
      }
      people={simple:g().source_inputs.people_simple,refused,coverage};if(!refused)assert.equal(people.simple,initial,'people shadow chips did not restore initial choice');
    }
    if(g().car_probe?.live_ready){
      await select('CarProbe');const initial=g().source_inputs.probe,initialView=state.game.view;let refused=null;
      for(const wanted of [!initial,initial]){
        const before=stored(),n=g().refusals;await act('activate');
        if(g().refusals>n){assert.equal(view().refused,'CarProbe');assert.deepEqual(stored(),before,'refused car probe wrote preferences');refused=g().last_error;break;}
        if(g().car_probe.edit_pending){const until=Date.now()+90000;while(g().car_probe.edit_pending){assert.deepEqual(stored(),before,'probe preference written before donor/pipeline readiness');assert.deepEqual(freeze(state),held,'probe donor preparation advanced paused game');assert(Date.now()<until,'complete probe donor/pipeline admission');await new Promise(r=>setTimeout(r,30));state=await call({op:'status'});}}
        if(g().refusals>n){assert.equal(view().refused,'CarProbe');assert.deepEqual(stored(),before,'refused probe donor wrote preferences');refused=g().last_error;break;}
        assert.equal(g().source_inputs.probe,wanted);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).probe,wanted);
        if(wanted){
          state=await call({op:'view',view:'eye'});const until=Date.now()+90000;
          while(!g().car_probe.content_ready||!g().car_probe.gpu?.active||g().car_probe.gpu.completed<2){assert(!g().car_probe.gpu?.uncertain,'probe has unacknowledged preparation');assert.deepEqual(freeze(state),held,'probe warmup advanced the paused game');assert(Date.now()<until,'actual two-completed-cube Source probe readiness');await new Promise(r=>setTimeout(r,30));state=await call({op:'status'});}
          for(const camera of ['eye','third','overhead']){state=await call({op:'view',view:camera});assert.deepEqual(freeze(state),held);await shot('settings-car-probe-'+camera);}
          state=await call({op:'view',view:initialView});assert.deepEqual(freeze(state),held);
        }else{
          const until=Date.now()+30000;while(g().car_probe.gpu?.active){assert(Date.now()<until,'Source probe Off publication');await new Promise(r=>setTimeout(r,30));state=await call({op:'status'});assert.deepEqual(freeze(state),held);}
        }
      }
      probe={on:g().source_inputs.probe,refused,content_ready:g().car_probe.content_ready,coverage:g().car_probe.coverage};if(!refused)assert.equal(probe.on,initial,'car probe did not restore initial choice');
    }
    await act('back');
  }
  assert.equal(state.settings.page,'Graphics');
  await select('Water');
  const waterBefore=stored();
  const water=view().water,waterOwner=state.mapped_water?.requested&&state.mapped_water.ready&&state.mapped_water.error===null;
  if(waterOwner){
    const refusals=g().refusals;
    await act('activate');
    if(g().refusals>refusals){
      assert.equal(view().refused,'Water');assert.equal(view().water,water);
      assert.deepEqual(stored(),waterBefore,'refused Water edit wrote a preference');
      assert(g().last_error,'Water refusal lacks its owner error');
    }else{
      assert.equal(view().water,!water,'ready Water row did not edit');
      assert.equal(state.mapped_water.water_preference,!water,'Water did not reach its actual preference owner');
      assert.equal(readSettings(profile,'water'),water?'off':'on');
      for(const key of GRAPHICS_KEYS.filter(k=>k!=='water'))assert.equal(stored()[key],waterBefore[key],`Water changed ${key}`);
      await act('activate');
      assert.equal(view().water,water,'Water did not restore its starting value');
      assert.equal(state.mapped_water.water_preference,water);
      assert.equal(readSettings(profile,'water'),water?'on':'off');
    }
  }else{
    for(const a of ['left','right','activate'])await act(a);
    assert.deepEqual(stored(),waterBefore,'unavailable Water owner wrote a preference');
  }
  const afterWater=stored();
  await shot('settings-graphics-page');
  if(!live) {
    for(const row of ['Glow','Ambient','WetStreets','MotionBlur']) {
      await select(row);
      for(const a of ['left','right','activate'])await act(a);
    }
    assert.deepEqual(stored(),afterWater,'gated graphics rows wrote a preference');
    await act('back');
    assert.equal(state.settings.page,'Main');
    return {state,receipt:{...stored(),live:false,drawn:g().stored.drawn}};
  }
  // Glow round bright lights (Custom post): a live switch of the prepared chain.
  await select('Glow');
  if(!view().glow_fixed) {
    const glow=view().glow,refusals=g().refusals;
    await act('activate');
    assert.equal(g().refusals,refusals,`glow refused: ${g().last_error}`);
    assert.equal(view().glow,!glow);assert.equal(view().choice,'custom','Glow did not choose Custom');
    assert.equal(state.shared_lighting.post.state.tier_glow,!glow,'Glow did not reach the post owner');
    assert.equal(state.shared_lighting.post.settings.glow,!glow);
    assert.equal(readSettings(profile,'graphics'),'custom','Source graphics not written');
    assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).post,!glow,'Source graphicsCustom.post not written');
    await shot('settings-graphics-glow-'+(glow?'off':'on'));
    await act('activate');
    assert.equal(view().glow,glow);assert.equal(state.shared_lighting.post.state.tier_glow,glow);
  }
  // AO: one step prepares the GTAO owner/target once through set_post_state.
  await select('Ambient');
  if(!view().ambient_fixed) {
    const ao=view().ambient,next=ao<3?ao+1:ao-1,custom=readSettings(profile,'graphicsCustom');
    const refusals=g().refusals;
    await act(ao<3?'right':'left');
    if(g().refusals>refusals) {
      // Refused: previous kept, nothing written, the row says so.
      assert.equal(view().ambient,ao);assert.equal(view().refused,'Ambient');
      assert.equal(state.shared_lighting.post.state.ao_level,ao,'refused AO left the owner changed');
      assert.equal(readSettings(profile,'graphicsCustom'),custom,'refused AO was written');
      assert(g().last_error,'refusal without its error');
      await shot('settings-graphics-ao-refused');
    } else {
      assert.equal(view().ambient,next);assert.equal(view().choice,'custom');
      assert.equal(state.shared_lighting.post.state.ao_level,next,'AO did not reach the post owner');
      assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).ao,next,'Source graphicsCustom.ao not written');
      if(next>0)assert(view().ambient_ready&&state.shared_lighting.post.ambient.renderer_ready&&state.shared_lighting.post.ambient.target_ready&&state.shared_lighting.post.ambient.drawn,
        'AO owner/target not prepared or not drawn');
      await shot('settings-graphics-ao-'+next);
      await act(ao<3?'left':'right');
      assert.equal(view().ambient,ao,'AO did not return');assert.equal(state.shared_lighting.post.state.ao_level,ao);
    }
  }
  // Wet streets: Full mirror prepares the mirror owner and target, No
  // reflections releases it (and the river's), then the starting choice.
  await select('WetStreets');
  const order=['none','lights','mirror'],r0=view().reflections;
  async function reflect(to) {
    const refusals=g().refusals;
    for(let i=0;i<3&&view().reflections!==to&&g().refusals===refusals;i++)
      await act(order.indexOf(to)>order.indexOf(view().reflections)?'right':'left');
    if(g().refusals>refusals) {
      assert.equal(view().refused,'WetStreets');
      assert.equal(state.shared_lighting.mirror.reflections,view().reflections,'refused reflections left the owner changed');
      assert.equal(readSettings(profile,'reflections'),stored().reflections);
      return false;
    }
    assert.equal(view().reflections,to);assert.equal(state.shared_lighting.mirror.reflections,to,'reflections did not reach the mirror owner');
    assert.equal(readSettings(profile,'reflections'),to,'Source reflections not written');
    assert.equal(state.shared_lighting.mirror.renderer_ready,to==='mirror','mirror owner not prepared/released with the choice');
    if(to==='mirror')assert(state.shared_lighting.mirror.target_ready&&view().reflections_ready,'mirror target not prepared');
    return true;
  }
  if(await reflect('mirror'))await shot('settings-graphics-mirror');
  if(await reflect('none'))await shot('settings-graphics-no-reflections');
  await reflect(r0);
  // Genuine Source image filtering, same Settings commands and existing pause.
  // Five accepted chips, or an honest busy/credit refusal with no key write.
  let filtering=null,sharpness=null,textures=null,antialiasing=null;
  if(g().texture_filtering&&g().material_controls?.ready!==false){
    const source=structuredClone(g().source_inputs),initial=g().texture_filtering.scale;
    await select('Quality');await act('right');
    if(state.settings.page==='Materials'){
      await select('RoofControls');await act('activate');await select('TextureFiltering');
      const chips=[0,.5,1,2,16],start=chips.indexOf(initial);
      if(start>=0){
        const until=Date.now()+90000;
        while(!g().filtering_live_ready){state=await call({op:'status'});assert.deepEqual(freeze(state),held);assert(Date.now()<until,'bounded image-owner filtering readiness');await new Promise(r=>setTimeout(r,30));}
        let changed=0,refused=null;
        for(let i=1;i<=5;i++){
          while(!g().filtering_live_ready){state=await call({op:'status'});assert.deepEqual(freeze(state),held);assert(Date.now()<until,'bounded image-owner filtering readiness');await new Promise(r=>setTimeout(r,30));}
          const before=stored(),old={...g().texture_filtering},n=g().refusals;
          await act('activate');
          if(g().refusals===n&&g().texture_filtering.revision===old.revision&&!g().filtering_live_ready){assert.deepEqual(stored(),before,'busy image owner wrote Source keys');assert(Date.now()<until,'bounded image-owner filtering readiness');i--;continue;}
          if(g().refusals>n){assert.equal(view().refused,'TextureFiltering');assert.deepEqual(stored(),before,'refused filtering wrote Source keys');assert.deepEqual(g().texture_filtering,old,'refused filtering changed accepted bindings');refused=g().last_error;break;}
          const scale=chips[(start+i)%chips.length],actual=g().texture_filtering;
          assert.equal(actual.scale,scale,'chip did not reach actual material owner');assert.equal(actual.revision,old.revision+1);
          assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).aniso,scale,'Source aniso not persisted');
          assert.equal(actual.authored4,scale===0?1:Math.min(16,Math.max(1,Math.round(4*scale))));
          assert.equal(actual.authored8,scale===0?1:Math.min(16,Math.max(1,Math.round(8*scale))));
          const next=structuredClone(g().source_inputs);next.tier=source.tier;next.aniso=source.aniso;assert.deepEqual(next,source,'filtering changed another Source consumer');changed++;
          if(scale===16)await shot('settings-texture-filtering-most');
        }
        // A refusal after an accepted chip retains that actual accepted state;
        // no observer preference injection or unprepared rollback is allowed.
        filtering={scale:g().texture_filtering.scale,changed,refused};
        if(!refused)assert.equal(filtering.scale,initial,'five Source chips did not restore their starting value');
      }else filtering={scale:initial,changed:0,unlisted_source_scale_preserved:true};
      // Source maxRatio changes the world canvas, never the physical UI.
      await select('Sharpness');
      const resolution=()=>g().resolution,ratios=[.75,1,1.5,2,3],first=resolution()?.max_ratio,startRatio=ratios.indexOf(first);
      if(resolution()&&startRatio>=0){
        let changed=0,refused=null;
        if(view().sharpness_fixed){
          const before=stored();await act('activate');assert.deepEqual(stored(),before,'fixed dpr wrote Source Sharpness');assert.equal(resolution().max_ratio,first);
        }else{
          for(let i=1;i<=5;i++){
            const old=structuredClone(resolution()),before=stored(),n=g().refusals;
            await act('activate');assert.deepEqual(freeze(state),held);
            if(g().refusals>n){assert.equal(view().refused,'Sharpness');assert.deepEqual(stored(),before,'refused Sharpness wrote Source keys');assert.equal(resolution().max_ratio,old.max_ratio);assert.deepEqual(resolution().render_extent,old.render_extent);assert.deepEqual(resolution().current_credit,old.current_credit);refused=g().last_error;break;}
            if(!resolution().live_ready){assert.deepEqual(stored(),before,'unavailable Sharpness wrote Source keys');refused='target owner unavailable';break;}
            const ratio=ratios[(startRatio+i)%ratios.length],r=resolution(),effective=Math.min(r.device_ratio,ratio);
            assert.equal(r.max_ratio,ratio);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).maxRatio,ratio,'canonical Source maxRatio not saved');
            assert.deepEqual(r.render_extent,r.display_extent.map(n=>Math.max(1,Math.floor(n/r.device_ratio*effective))),'actual funded target ignores Source ratio');
            assert.equal(r.current_credit[1],r.target_owned_gpu_bytes,'accepted target credit differs from owned resources');
            if(state.pointer_ui?.layout){assert.equal(state.pointer_ui.layout.width,r.display_extent[0]);assert.equal(state.pointer_ui.layout.height,r.display_extent[1]);}
            changed++;if(ratio===.75)await shot('settings-sharpness-075');
          }
        }
        sharpness={max_ratio:resolution().max_ratio,changed,refused};
        if(!refused)assert.equal(sharpness.max_ratio,first,'five Source Sharpness chips failed to restore starting value');
      }
      if(g().texture_resolution){
        await select('TextureResolution');
        const initial=structuredClone(g().texture_resolution),before=stored(),n=g().refusals;
        if(initial.live_ready&&initial.requested_half!==null){
        await act('activate');assert.deepEqual(freeze(state),held);
        if(g().refusals>n){assert.equal(view().refused,'TextureResolution');assert.deepEqual(stored(),before,'refused texture choice wrote Source keys');}
        else{
          assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).textures,initial.requested_half?'full':'half');
          assert.equal(g().texture_resolution.active,initial.active,'next-start choice changed this process');
          assert.deepEqual(g().texture_resolution.images,initial.images,'next-start choice rebuilt current images');
          await shot('settings-textures-next-start');await act('activate');
          assert.equal(g().texture_resolution.requested_half,initial.requested_half);assert.equal(g().texture_resolution.active,initial.active);
        }
        }
        textures=structuredClone(g().texture_resolution);
        if(textures.images?.cloud_size)assert.deepEqual(textures.images.cloud_size,textures.active==='Half'?[1380,805]:[2760,1610],'actual cloud image ignored captured Source texture policy');
      }
      if(g().antialiasing){
        await select('Antialiasing');
        const initial=structuredClone(g().antialiasing);let changed=0,refused=null,recoveredOff=false;
        for(let i=0;i<2;i++){
          const before=stored(),old=structuredClone(g().antialiasing),target=structuredClone(g().resolution),n=g().refusals;
          await act('activate');assert.deepEqual(freeze(state),held);
          if(g().refusals>n){assert.equal(view().refused,'Antialiasing');assert.deepEqual(stored(),before,'refused AA wrote Source preferences');assert.equal(g().antialiasing.physical_samples,old.physical_samples);assert.deepEqual(g().resolution.render_extent,target.render_extent);refused=g().last_error;break;}
          if(!old.live_ready){assert.deepEqual(stored(),before,'unavailable AA wrote Source preferences');refused='actual AA owners unavailable';break;}
          const physical=old.physical_samples===4?1:4,source=physical===1?0:4;
          assert.equal(g().antialiasing.physical_samples,physical,'AA did not reach actual installed scene');assert.equal(g().antialiasing.source_samples,source);
          assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).samples,source,'canonical Source samples not persisted');
          assert.equal(g().resolution.current_credit[1],g().resolution.target_owned_gpu_bytes,'AA actual target credit mismatch');
          assert.deepEqual(g().resolution.display_extent,target.display_extent,'AA changed physical HUD extent');assert.deepEqual(g().resolution.render_extent,target.render_extent,'AA changed world canvas size');
          changed++;await shot(physical===1?'settings-msaa-off':'settings-msaa-four');
          if(deviceLoss&&physical===1){
            const generation=state.graphics.generation,epoch=state.physics.epoch,accepted=stored();
            await call({op:'gpu_destroy'});const until=Date.now()+30000;
            do{
              state=await call({op:'status'});assert.deepEqual(freeze(state),held,'AA Off recovery advanced paused authority');assert.equal(state.physics.epoch,epoch,'AA Off recovery replaced collider Scene');
              if(state.graphics?.ready&&!state.graphics.initializing&&g().antialiasing?.live_ready)break;
              await new Promise(resolve=>setTimeout(resolve,30));
            }while(Date.now()<until);
            assert(state.graphics?.ready&&!state.graphics.initializing&&g().antialiasing?.live_ready,'AA Off GPU recreation timed out');
            assert.equal(state.graphics.generation,generation+1);assert.deepEqual(stored(),accepted,'AA Off recovery changed Source preferences');
            assert.equal(g().antialiasing.physical_samples,1,'accepted Off recovery must create a real one-sample Source scene');assert.equal(g().antialiasing.source_samples,0);
            assert.equal(g().resolution.current_credit[1],g().resolution.target_owned_gpu_bytes,'AA Off recovered target credit mismatch');
            assert.deepEqual(g().resolution.display_extent,target.display_extent);assert.deepEqual(g().resolution.render_extent,target.render_extent);assert.equal(state.settings.selected,'Antialiasing');
            recoveredOff=true;await shot('settings-msaa-off-recovered');
          }
        }
        assert(!refused?.includes('installed Source family sample mismatch'),'AA installed-family invariant failed; a retained previous picture is not a successful AA edit');
        antialiasing={source_samples:g().antialiasing.source_samples,physical_samples:g().antialiasing.physical_samples,changed,refused,recovered_off:recoveredOff};
        if(!refused)assert.equal(antialiasing.physical_samples,initial.physical_samples,'two Source AA chips did not restore the accepted initial samples');
      }
      await act('back');await act('back');assert.equal(state.settings.page,'Graphics');
    }
  }
  // Genuine population scalars: ordinary chips/Other, with the current
  // Source roster retained while paused. Natural life/retirement runs later.
  let population=null;
  if(g().population){
    const start=structuredClone(g().population),chips=[.25,.5,.75,1,1.5,2],observed=[];
    await select('Quality');await act('right');assert.equal(state.settings.page,'Materials');
    await select('PopulationControls');await act('activate');assert.equal(state.settings.page,'Population');
    const witness=()=>({draws:g().population.random_draws,room:g().population.constructor_room,capacity:g().population.logical_capacity,
      crowd:state.crowd?.state&&{active:state.crowd.state.active,steps:state.crowd.state.steps,poses:state.crowd.state.poses,wanted:state.crowd.state.source?.wanted,constructed:state.crowd.state.source?.constructed,namespace:state.crowd.state.source?.namespace_capacity},
      traffic:state.traffic?.state&&{active:state.traffic.state.active,steps:state.traffic.state.steps,wanted:state.traffic.state.wanted},trafficPoses:state.traffic?.poses});
    for(const [row,key,ready,kind] of [['CrowdDensity','crowd_factor','crowd_ready','crowd'],['TrafficDensity','traffic_factor','traffic_ready','traffic']]){
      await select(row);const initial=start[key],beforeWitness=structuredClone(witness());
      if(!g().population[ready]||!chips.includes(initial)){const before=stored();await act('activate');assert.deepEqual(stored(),before,'held population wrote Source keys');observed.push({kind,held:true});continue;}
      async function choose(to){for(let i=0;i<7&&g().population[key]!==to;i++){const value=g().population[key],at=chips.indexOf(value),target=chips.indexOf(to),n=g().refusals,before=stored();await act(at<0||target<at?'left':'right');if(g().refusals>n){assert.deepEqual(stored(),before,'refused population wrote keys');return false;}}assert.equal(g().population[key],to);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom'))[kind],to);assert.equal(g().source_inputs[kind],to);assert.deepEqual(witness(),beforeWitness,'paused scalar edit changed Source roster/room/RNG');return true;}
      let refused=false;for(const value of [.25,1,2]){if(!await choose(value)){refused=true;break;}}
      if(!refused){
        await act('right'); // Double -> genuine Other input, without a write.
        const before=stored();await act({digit:0});assert.deepEqual(stored(),before,'typing Other committed before Enter');await act('activate');assert.equal(g().population[key],0);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom'))[kind],0);assert.deepEqual(witness(),beforeWitness);
        await act('activate');await act({digit:1});await act({digit:0});await act('activate');assert.equal(g().population[key],10);assert.equal(g().population.constructor_room,start.constructor_room,'Other resized immutable process room');assert.deepEqual(witness(),beforeWitness);
        await shot('settings-population-'+kind+'-other');await choose(initial);
      }
      observed.push({kind,factor:g().population[key],refused});
    }
    population={room:g().population.constructor_room,capacity:g().population.logical_capacity,simple_gpu_credit:g().population.simple_gpu_credit,observed};
    await act('back');await act('back');assert.equal(state.settings.page,'Graphics');
  }
  // Motion blur when driving: Source 'motionBlur', same post owner.
  const blurStored=readSettings(profile,'motionBlur');
  await select('MotionBlur');
  if(!state.shared_lighting.post?.state.blur_asked_off) { // (--motion-blur off shows Off for the run)
    await act('right');
    assert.equal(state.settings.motion_blur_stored,false);
    assert.equal(state.settings.motion_blur_applied,false,'Off did not reach the motion-blur owner');
    assert.equal(readSettings(profile,'motionBlur'),'off','Source motionBlur not written');
    assert.equal(state.shared_lighting.post.state.motion_blur_preference,false);
    await shot('settings-motion-blur-off');
    await act('left');
    assert.equal(state.settings.motion_blur_stored,true);
    assert.equal(readSettings(profile,'motionBlur'),'on');
    assert.equal(state.shared_lighting.post.state.motion_blur_preference,true);
  } else assert.equal(readSettings(profile,'motionBlur'),blurStored);
  // Escape/B: Graphics -> Settings, still paused, focus on its row.
  await act('back');
  assert.equal(state.settings.page,'Main');assert.equal(state.settings.selected,'Graphics');
  return {state,receipt:{...stored(),live:true,drawn:g().stored.drawn,filtering,sharpness,textures,antialiasing,people,probe,shadowFilter,population}};
}
// After a game save/load, a fresh process or GPU recovery: the same Source
// graphics keys, read back into the same owner state and prepared again.
function retainedGraphics(s,r,profile) {
  for(const k of GRAPHICS_KEYS)assert.equal(readSettings(profile,k),r[k],`${k} changed during save/load`);
  const g=s.settings.graphics;
  groundSpacingRestoreTarget(s);
  assert.equal(g.stored.choice,r.graphics??'auto','stored graphics choice not reloaded');
  assert.equal(g.stored.reflections,r.reflections??'lights','stored reflections not reloaded');
  assert.deepEqual(g.stored.drawn,r.drawn,'graphics choice reloaded differently');
  if(!r.live)return;
  if(r.shadowFilter){assert.equal(g.source_inputs.soft_shadows,r.shadowFilter.soft);assert.equal(g.current_shadow_quality.soft,r.shadowFilter.soft);assert.equal(g.current_shadow_quality.sun_blur,r.shadowFilter.blur);assert(g.shadow_resource_ready,"recovery omitted accepted Source filter");}
  if(r.probe){assert.equal(g.source_inputs.probe,r.probe.on,"recovery changed Source car reflection choice");if(r.probe.on)assert(g.car_probe?.gpu?.prepared,"recovery omitted requested Source probe kit");}
  if(r.people){assert.equal(g.source_inputs.people_simple,r.people.simple,'recovery changed Source people shadows');assert(g.people_shadows,'recovery omitted people shadow owner status');}
  if(r.antialiasing){assert.equal(g.antialiasing?.physical_samples,r.antialiasing.physical_samples,'GPU recovery changed accepted Source AA');assert.equal(g.antialiasing.source_samples,r.antialiasing.source_samples);}
  if(r.sharpness){assert.equal(g.resolution?.max_ratio,r.sharpness.max_ratio,'accepted Source Sharpness was not restored');assert.equal(g.resolution.current_credit?.[1],g.resolution.target_owned_gpu_bytes,'recovered target credit mismatch');}
  if(r.textures){assert.equal(g.texture_resolution?.active,r.textures.active,'same-process recovery changed captured texture policy');assert.equal(g.texture_resolution?.requested_half,r.textures.requested_half);assert.deepEqual(g.texture_resolution?.images?.cloud_size,r.textures.images?.cloud_size,'recovery changed actual cloud texture dimensions');}
  if(r.filtering)assert.equal(g.texture_filtering?.scale,r.filtering.scale,'GPU/scene recovery did not prepare accepted Source filtering');
  if(s.shared_lighting.post.state.asked===null)assert.equal(s.shared_lighting.post.state.tier_glow,r.drawn.glow,'reload did not hand the glow to its owner');
  assert.equal(s.shared_lighting.post.state.ao_level,r.drawn.ao,'reload did not hand the AO to its owner');
  if(s.shared_lighting.post.state.ao_asked===null&&r.drawn.ao>0)assert(s.shared_lighting.post.ambient.renderer_ready&&s.shared_lighting.post.ambient.target_ready,'reload/recovery did not prepare the chosen AO');
  if(s.shared_lighting.mirror.state.asked===null) {
    assert.equal(s.shared_lighting.mirror.reflections,r.reflections??'lights','reload did not hand the reflections to their owner');
    assert.equal(s.shared_lighting.mirror.renderer_ready,s.shared_lighting.mirror.reflections==='mirror','reload/recovery did not prepare the chosen mirror');
  }
}

// Inspect the actual cached request and the same Source-epoch restore target.
// This neither edits a preference nor treats an unaccepted page as ready.
export function groundSpacingRestoreTarget(s) {
  const g=s.settings?.graphics,c=g?.material_controls;
  assert(g&&c,'actual Native ground controls unavailable');
  if(g.source_input_error!==null)return null; // previous accepted input remains held
  const spacing={fine:c.ground_fine,flat:c.ground_flat};
  assert.deepEqual(spacing,{fine:g.source_inputs.ground_fine,flat:g.source_inputs.ground_flat},'ground restore bypassed cached Effective');
  const expected=g.stored.choice==='custom'||spacing.fine!==2||spacing.flat!==8?spacing:null;
  assert.deepEqual(c.ground_restore_target,expected,'canonical tier/Custom ground restore target differs');
  // A live default2/8 page can precede an unrelated UI edit making the stored
  // choice Custom. Its explicit descriptor is restored on a new Source epoch;
  // the existing one-pass default remains exactly the same spacing meanwhile.
  if(c.ground_replacement&&!c.ground_edit_pending)assert.deepEqual(c.ground_replacement.target??{fine:2,flat:8},expected??{fine:2,flat:8},'actual Source-epoch ground target was not synchronized');
  return expected;
}

// Optional checkpoint on the existing genuine Praha saved-Foot/TIN route.
// Publication stays page-atomic. This observes the required current cohort;
// it never calls a render/preference injection or changes support/clock.
export async function checkGroundSpacing({call,shot,profile,expectTin=true}) {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms)),ui=pointer(call);
  let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
  const held=freeze(s),physicsEpoch=s.physics.epoch;
  const custom=()=>readSettings(profile,'graphicsCustom');
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();
  s=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
  const controls=()=>s.settings.graphics.material_controls;
  assert(controls().spacing_replacement_ready,'real ground replacement owner unavailable');
  const initialRestoreTarget=groundSpacingRestoreTarget(s);
  const hasTin=controls().ground_replacement.pages.some(p=>p.required&&p.tin);
  assert.equal(hasTin,expectTin,expectTin?'actual required TIN source absent':'expected the genuine no-TIN lattice route');
  const start=controls().ground_fine,original=structuredClone(s.settings.graphics.source_inputs);
  assert([4,2,1].includes(start));
  const physical=new Map(controls().ground_replacement.pages.filter(p=>p.physical).map(p=>[p.ticket.tile.join('_'),p.physical]));
  async function settled(fine){
    const until=Date.now()+90000;
    for(;;){s=await call({op:'status'});const c=controls();
      assert.deepEqual(freeze(s),held,'ground render request changed paused body or Source clock');assert.equal(s.physics.epoch,physicsEpoch);
      assert.equal(c.ground_replacement.error,null,s.settings.graphics.last_error??'real Source ground refusal');
      assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);
      if(!c.ground_edit_pending&&c.ground_replacement.required_ready){
        assert.equal(c.ground_replacement.target.fine,fine);assert.equal(c.ground_replacement.target.flat,8);
        assert(c.ground_replacement.pages.filter(p=>p.required).every(p=>p.target_ready&&p.current.fine===fine&&p.current.flat===8&&p.render_fine_m===(p.tin?fine:8)));
        for(const p of c.ground_replacement.pages.filter(p=>p.required&&physical.has(p.ticket.tile.join('_'))))assert.deepEqual(p.physical,physical.get(p.ticket.tile.join('_')),'render request changed physical recipe');
        groundSpacingRestoreTarget(s);
        assert.equal(JSON.parse(custom()).ground,fine);
        const changed=structuredClone(s.settings.graphics.source_inputs);changed.tier=original.tier;changed.ground_fine=original.ground_fine;assert.deepEqual(changed,original,'ground chip changed another quality consumer');
        return;
      }
      assert(Date.now()<until,'bounded required Source ground render publication');await sleep(30);
    }
  }
  async function chooseFine(wanted){
    const order=[4,2,1];
    for(let n=0;controls().ground_fine!==wanted;n++){
      assert(n<2,'bounded Source ground chip order');
      const at=order.indexOf(controls().ground_fine),target=order.indexOf(wanted),next=order[at+(target>at?1:-1)];
      const before=custom();
      if(order[(at+1)%order.length]===next){await ui.item('settings',3);}
      else{
        const live=await ui.ready('settings',(_,s)=>s.settings.page==='Materials'),rect=live.pointer_ui.rows.find(r=>r.item===3)?.rect;
        assert(rect,'actual ground row layout');await ui.raw({kind:'move',x:(rect[0]+rect[2])/2,y:(rect[1]+rect[3])/2});
        await call({op:'settings',action:target>at?'right':'left'});
      }
      s=await call({op:'status'});
      if(controls().ground_edit_pending)assert.equal(custom(),before,'ground preference written before required publication');
      await settled(next);
    }
  }
  // The missing Source1m choice, in the authored4/2/1 chip order. Flat/lattice
  // ground stays8m; no assertion pretends that this changes a no-TIN picture.
  const changed=start===1?2:1;await chooseFine(changed);
  // One paused same-state recovery keeps the actually accepted descriptor and
  // Source preference. Previously accepted owners may reload; no fake tag.
  const generation=s.graphics.generation;await call({op:'gpu_destroy'});const until=Date.now()+90000;
  for(;;){s=await call({op:'status'});if(s.graphics.ready&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready)break;assert(Date.now()<until,'ground same-state recovery');await sleep(30);}
  await settled(changed);
  for(const view of ['eye','third','overhead'])await shot('ground-spacing-'+changed+'-'+view,view);
  await ui.ready('settings',(_,s)=>s.settings.page==='Materials');await chooseFine(start);
  await shot('ground-spacing-restored-eye','eye');
  const receipt={fine:start,checked_fine:changed,initial_restore_target:initialRestoreTarget,source_chip_order:[4,2,1],flat:8,tin:hasTin,lattice_fine:8,required_pages:controls().ground_replacement.pages.filter(p=>p.required),same_physical_recipe:true,page_atomic:true,global_atomic:false,whole_presets_qualified:false};
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  return receipt;
}

// Same ordinary saved-Foot/Settings route. All actions hit actual published HUD
// rectangles; no preferences, clock, source picture or camera are injected.
export async function checkGlobalLook({call,shot,profile,residentStopOnly=false}) {
  if(residentStopOnly)return checkResidentStopLook({call,shot,profile});
  const sleep=ms=>new Promise(r=>setTimeout(r,ms)),ui=pointer(call);
  let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
  const held=freeze(s),physicsEpoch=s.physics.epoch;
  const stored=()=>readSettings(profile,'graphicsCustom');
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();
  s=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
  const controls=()=>s.settings.graphics.material_controls;
  assert(controls().global_look_consumers_ready&&controls().global_look_edit_ready,'actual complete Source Look owner unavailable');
  const original=structuredClone(s.settings.graphics.source_inputs),start=controls().look;
  const shade=structuredClone(controls().car_shade),water=s.settings.graphics.view.water;
  assert(shade.renderer?.ready&&!shade.ground_pending&&shade.accepted_rows>0,'actual accepted under-car Source picture absent');
  assert.equal(shade.credit,shade.renderer.gpu_allowance,'under-car region not prepaid exactly');
  assert(shade.accepted_rows<=1500);assert.equal(shade.source_mover,false);
  async function settled(on){
    const until=Date.now()+90000;
    for(;;){s=await call({op:'status'});const c=controls();
      assert.deepEqual(freeze(s),held,'Look advanced paused body or Source clock');assert.equal(s.physics.epoch,physicsEpoch);
      assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);
      if(s.graphics.ready&&s.ground_ready&&s.physics.ready&&c.global_look_consumers_ready){
        assert.equal(c.look,on);assert.equal(s.settings.graphics.view.water,water,'Look overwrote independent Water choice');
        assert.equal(JSON.parse(stored()).look,on);
        const changed=structuredClone(s.settings.graphics.source_inputs);changed.tier=original.tier;changed.look=original.look;
        assert.deepEqual(changed,original,'Look changed another quality consumer');
        assert.deepEqual(c.car_shade.accepted_keys,shade.accepted_keys,'Look/recovery changed accepted Source car owners');
        assert.equal(c.car_shade.accepted_rows,shade.accepted_rows);return;
      }
      assert(Date.now()<until,'bounded same-state Source Look readiness');await sleep(30);
    }
  }
  // The actual Materials first row uses its existing Enter cycle.
  async function picture(label,view,on){const c=await shot(label,view);assert.equal(c.settings.graphics.material_controls.look,on);assert.equal(c.capture_draw.car_shade_instances,on?controls().car_shade.accepted_rows:0,'actual Source under-car draw flag differs');assert.equal(c.capture_draw.car_shade_draws,on?1:0);return c;}
  await ui.item('settings',0);await settled(!start);
  for(const view of ['eye','third','overhead'])await picture('source-look-'+(!start?'on':'off')+'-'+view,view,!start);
  const generation=s.graphics.generation;await call({op:'gpu_destroy'});await settled(!start);
  assert(s.graphics.generation>generation,'actual Look GPU recreation absent');
  await picture('source-look-recovered-eye','eye',!start);
  await ui.ready('settings',(_,s)=>s.settings.page==='Materials');await ui.item('settings',0);await settled(start);
  for(const view of ['eye','third','overhead'])await picture('source-look-restored-'+view,view,start);
  const receipt={look:start,accepted_shade_rows:shade.accepted_rows,source_keys:shade.accepted_keys,
    same_body_clock:true,same_source_picture:true,gpu_recreated:true,whole_presets_qualified:false,browser_qualified:false};
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  return receipt;
}

// Small affected-material slice of the same real Materials UI. It never walks
// to an authored stop or recreates the device, and cannot qualify an absent one.
async function checkResidentStopLook({call,shot,profile}) {
  const ui=pointer(call);let s=await call({op:'status'});
  assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
  assert.equal(s.settings.graphics.stored.choice,'auto','resident stop feature check restores canonical Auto through one UI action');
  const view=s.game.view,orbit=[s.game.orbit_yaw,s.game.orbit_pitch],w=s.game.walker;
  const candidates=(s.departures?.bank?.runtime?.placements??[]).map(p=>({...p,distance:Math.hypot(p.point[0]-w.x,p.point[1]-w.y)})).filter(p=>p.distance>0&&p.distance<=80).sort((a,b)=>a.distance-b.distance);
  const scope='Current resident stop mapPole wear only, overhead/Eye MaterialLook off/on; Source frame/print unchanged. No moved actor, new data, GPU recovery, inspector notice or physical-device qualification.';
  if(!candidates.length)return{qualified:false,scope,reason:'No actual resident stop within80m of the unchanged Foot position',placements:s.departures?.bank?.runtime?.placements??null};
  const stop=candidates[0],held={...freeze(s),epoch:s.physics.epoch,sequence:s.physics.scene.steps,body:s.detailed_avatar.body,money:s.progress.money,health:s.progress.health};
  const stable=v=>({...freeze(v),epoch:v.physics.epoch,sequence:v.physics.scene.steps,body:v.detailed_avatar.body,money:v.progress.money,health:v.progress.health});
  let original=structuredClone(s.settings.graphics.source_inputs),start=original.look;
  const receipt={qualified:true,qualification:'Software owner/draw checks only; visual review required',scope,stop,captures:[]};
  const controls=()=>s.settings.graphics.material_controls;
  const yaw=Math.atan2(Math.sin(Math.atan2(stop.point[1]-w.y,stop.point[0]-w.x)-w.h),Math.cos(Math.atan2(stop.point[1]-w.y,stop.point[0]-w.x)-w.h));
  async function settled(on){const until=Date.now()+90000;for(;;){s=await call({op:'status'});assert.deepEqual(stable(s),held,'stop Look changed paused Scene/body/clock/money/health');assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);if(s.graphics.ready&&s.ground_ready&&s.physics.ready&&controls().global_look_consumers_ready){assert.equal(controls().look,on);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).look,on);const changed=structuredClone(s.settings.graphics.source_inputs);changed.tier=original.tier;changed.look=original.look;assert.deepEqual(changed,original,'Look changed another Source consumer');return;}assert(Date.now()<until,'bounded current-stop Look readiness');await new Promise(r=>setTimeout(r,30));}}
  async function picture(on,camera){
    const label='product-stop-look-'+(on?'on':'off')+'-'+camera;
    const c=await shot(label,camera,{aim:{yaw:camera==='eye'?yaw:0,pitch:0}});
    assert.deepEqual(stable(c),held);assert.equal(c.settings.graphics.material_controls.look,on);
    const render=c.departures.sign_render,bank=c.departures.bank.runtime;
    const visible=!!(render?.visible>0&&render.keys.slice(0,Math.min(render.visible,8)).includes(stop.key)&&bank?.visible_keys.includes(stop.key)&&c.capture_draw.stop_sign_instances>0);
    if(!visible){receipt.qualified=false;receipt.reason='Selected actual resident stop not visible in every affected capture';}
    receipt.captures.push({label,view:camera,look:on,visible,stop_key:stop.key,source_inputs:c.settings.graphics.source_inputs,capture_samples:c.capture_samples,sign_source_ready:c.departures.sign_source_ready,sign_cpu_bytes:c.departures.sign_cpu_bytes,sign_render:render,placements:bank?.placements,map_signs:c.departures.bank.map_signs,metadata_bytes:c.departures.bank.metadata_bytes,draw:Object.fromEntries(['stop_sign_draws','stop_sign_transparent_draws','stop_sign_instances','stop_sign_printed_instances'].map(k=>[k,c.capture_draw[k]]))});
  }
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();s=await ui.ready('settings',(_,v)=>v.settings.page==='Materials');
  assert(controls().global_look_consumers_ready&&controls().global_look_edit_ready,'actual Source Look owner unavailable');
  // Auto may legitimately accept another tier while its UI opens. Freeze the
  // actual coherent recipe at this edit boundary, not a stale earlier snapshot.
  acceptedRenderSamples(s);original=structuredClone(s.settings.graphics.source_inputs);start=original.look;receipt.source_inputs=original;
  let failure;
  try{
    for(const on of [false,true]){if(controls().look!==on){await ui.item('settings',0);await settled(on);}for(const camera of ['overhead','eye'])await picture(on,camera);}
    for(const camera of ['overhead','eye']){const pair=receipt.captures.filter(p=>p.view===camera);assert.equal(pair.length,2);const immutable=p=>({sign_source_ready:p.sign_source_ready,sign_cpu_bytes:p.sign_cpu_bytes,sign_render:p.sign_render,placements:p.placements,map_signs:p.map_signs,metadata_bytes:p.metadata_bytes,draw:p.draw});assert.deepEqual(immutable(pair[0]),immutable(pair[1]),'Look changed Source stop frame/print/placement or draw roster');}
    return receipt;
  }catch(error){failure=error;throw error;
  }finally{
    try{
      s=await call({op:'status'});if(controls().look!==start){await ui.item('settings',0);await settled(start);}
      // Source Look creates Custom. Restore exact Look first, then the original
      // Auto via its single existing Custom→Auto Activate, never a preset tour.
      assert.equal(s.settings.graphics.stored.choice,'custom');
      await ui.shortcut('settings','Escape');await call({op:'settings',action:'left'});s=await ui.ready('settings',(_,v)=>v.settings.page==='Quality');
      assert.deepEqual(manualQualityAdvance('custom',true),{action:'activate',choice:'auto'});
      let before={choice:'custom',raw:readSettings(profile,'graphics')};const custom=readSettings(profile,'graphicsCustom');
      await call({op:'settings',action:'activate'});const until=Date.now()+90000;
      for(;;){
        const rawBeforeStatus=readSettings(profile,'graphics');s=await call({op:'status'});const g=s.settings.graphics;
        assert.deepEqual(stable(s),held,'Auto restoration changed paused Scene/body/clock/money/health');assert.equal(g.last_error,null,g.last_error);assert.equal(readSettings(profile,'graphicsCustom'),custom,'Auto restoration rewrote Source Custom');
        const phase=manualQualityPreferencePhase(g,'auto',before,readSettings(profile,'graphics'),rawBeforeStatus);if(phase==='accepted')before={choice:'auto',raw:'auto'};
        if(phase==='accepted'&&manualQualityProgress(g,'auto')==='ready'){
          acceptedRenderSamples(s);assert.equal(g.automatic.accepted,g.source_inputs.tier);assert.equal(g.view.auto_tier,g.source_inputs.tier);
          assert(g.material_controls.ground_replacement.required_ready&&g.material_controls.ground_replacement.pages.filter(p=>p.required).every(p=>p.target_ready));
          const q=SOURCE_QUALITY[g.source_inputs.tier];assert(q,'restored Auto Source tier');
          for(const [a,b]of Object.entries({look:'look',maxRatio:'max_ratio',samples:'samples',shadowSize:'shadow_size',shadowBlur:'shadow_blur',sunEveryFrame:'sun_every_frame',roofs:'roofs',clutter:'clutter',crowd:'crowd',traffic:'traffic',cars:'cars',lights:'lights',lampMap:'lamp_map',view:'view',aniso:'aniso'}))assert.equal(g.source_inputs[b],q[a],'restored accepted Auto '+a);
          assert.equal(g.source_inputs.people_simple,q.people==='simple');assert.equal(g.source_inputs.half_textures,q.textures==='half');assert.equal(g.source_inputs.soft_shadows,g.source_inputs.tier==='ultra');assert.equal(g.source_inputs.probe,g.source_inputs.tier==='ultra');assert.equal(g.texture_filtering.scale,g.source_inputs.aniso);assert.equal(g.current_shadow_quality.sun_size,g.source_inputs.shadow_size);assert.equal(g.current_shadow_quality.soft,g.source_inputs.soft_shadows);if(g.source_inputs.probe)assert(g.car_probe.content_ready);
          receipt.restored={choice:g.stored.choice,look_before_auto:start,source_inputs:g.source_inputs,automatic:g.automatic,view:g.view};break;
        }
        assert(Date.now()<until,'bounded current-stop Auto restoration');await new Promise(r=>setTimeout(r,30));
      }
      await call({op:'view',view});await call({op:'orbit',yaw:orbit[0],pitch:orbit[1]});
      await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
    }catch(error){receipt.restore_error=error.stack;if(!failure)throw error;}
  }
}

export async function checkRoofQuality({call,shot,profile}) {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms)),ui=pointer(call);
  let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
  const held=freeze(s),epoch=s.physics.epoch,original=structuredClone(s.settings.graphics.source_inputs);
  const controls=()=>s.settings.graphics.material_controls,stored=()=>readSettings(profile,'graphicsCustom');
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();await ui.item('settings',4);
  s=await ui.ready('settings',(_,s)=>s.settings.page==='Roofs');assert(controls().roof_quality_ready,'actual core roof/optional clutter owners unavailable');
  const physical=new Map(controls().ground_replacement.pages.filter(p=>p.required&&p.physical).map(p=>[p.ticket.tile.join('_'),p.physical]));
  async function settled(detail,clutter){const until=Date.now()+90000;for(;;){s=await call({op:'status'});assert.deepEqual(freeze(s),held);assert.equal(s.physics.epoch,epoch);const c=controls();assert.equal(c.ground_replacement.error,null,s.settings.graphics.last_error??'real roof candidate refusal');assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);if(!c.ground_edit_pending&&c.roof_quality_ready){assert.equal(c.roof_detail,detail);assert.equal(c.roof_clutter,clutter);assert(c.ground_replacement.roof_clutter_ready);assert(c.ground_replacement.pages.filter(p=>p.required).every(p=>p.roof_clutter===clutter));for(const p of c.ground_replacement.pages.filter(p=>p.required&&physical.has(p.ticket.tile.join('_'))))assert.deepEqual(p.physical,physical.get(p.ticket.tile.join('_')),'roof controls changed physical recipe');return;}assert(Date.now()<until,'bounded required roof publication');await sleep(30);}}
  const start=[original.roofs,original.clutter];
  await ui.item('settings',0);await settled(!start[0],start[1]);assert.equal(JSON.parse(stored()).roofs,!start[0]);
  await shot('roof-detail-toggled-eye','eye');await shot('roof-detail-toggled-top','overhead');
  await ui.item('settings',1);await settled(!start[0],!start[1]);assert.equal(JSON.parse(stored()).clutter,!start[1]);
  await shot('roof-clutter-toggled-third','third');await shot('roof-clutter-toggled-eye','eye');const c=await shot('roof-clutter-toggled-top','overhead');assert(c.capture_draw.roof_surface_draws>0,'core roof partition missing');
  const generation=s.graphics.generation;await call({op:'gpu_destroy'});const until=Date.now()+90000;
  for(;;){s=await call({op:'status'});assert.deepEqual(freeze(s),held);if(s.graphics.generation===generation+1&&s.graphics.ready&&controls().roof_quality_ready)break;assert(Date.now()<until,'roof same-owner GPU recovery');await sleep(30);}
  await settled(!start[0],!start[1]);await shot('roof-recovered-eye','eye');
  await ui.item('settings',1);await settled(!start[0],start[1]);await ui.item('settings',0);await settled(...start);
  const source=structuredClone(s.settings.graphics.source_inputs);source.tier=original.tier;assert.deepEqual(source,original,'roof edit changed another Source consumer');
  const receipt={core_roofs_preserved:true,clutter_prepared:true,physical_unchanged:true,page_atomic:true,global_atomic:false,recovery:true,source_inputs:s.settings.graphics.source_inputs};
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);return receipt;
}

// Same real saved-Foot/Source settings route; no camera/particle injection.
export async function checkCanopyQuality({call,shot,profile}) {
 const ui=pointer(call),sleep=ms=>new Promise(r=>setTimeout(r,ms));
 let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
 const original=structuredClone(s.settings.graphics.source_inputs),start=original.canopy;
 await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();await ui.item('settings',4);
 const held=freeze(await call({op:'status'})),epoch=s.physics.epoch;
 const render=()=>s.standing_trees.render;
 async function ready(on,afterGeneration=null){const end=Date.now()+90000;for(;;){s=await call({op:'status'});assert.deepEqual(freeze(s),held);assert.equal(s.physics.epoch,epoch);assert.equal(s.standing_trees.view_error,null);assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);if(s.graphics.ready&&(afterGeneration===null||s.graphics.generation===afterGeneration+1)&&s.standing_trees.canopy_edit_ready&&render()?.canopy===on)return;assert(Date.now()<end,'bounded current Source canopy readiness');await sleep(30);}}
 await ready(start);assert(render().trees>0&&render().kinds[0]+render().kinds[1]>0,'ordinary route requires genuine broadleaf crowns');
 const counts=()=>({trees:render().trees,kinds:render().kinds});const overhead=[];
 for(const wanted of [!start,start]){
  await ui.item('settings',2);await ready(wanted);assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).canopy,wanted);
  for(const view of ['overhead','eye','third']){
   const captured=await shot('canopy-'+(wanted?'on':'off')+'-'+view,view);s=await call({op:'status'});assert.deepEqual(freeze(s),held);
   const r=captured.standing_trees.render;assert.equal(r.canopy,wanted);assert.equal(r.canopy_shown,wanted&&!r.detail);
   if(view==='overhead'){overhead.push({canopy:wanted,...counts()});assert.equal(r.packed,r.trees*(wanted?2:1));assert.equal(r.parts[6]+r.parts[7],wanted?r.kinds[0]+r.kinds[1]:0);}
   else{assert.equal(r.parts[6]+r.parts[7],0);assert.equal(r.parts[8],r.kinds[2]);assert.equal(r.parts[9],r.kinds[3]);}
  }
 }
 const generation=s.graphics.generation;await call({op:'gpu_destroy'});await ready(start,generation);assert.equal(s.graphics.generation,generation+1);assert(s.game.paused);
 await shot('canopy-recovered-eye','eye');await shot('canopy-recovered-top','overhead');s=await call({op:'status'});
 const inputs=structuredClone(s.settings.graphics.source_inputs);inputs.tier=original.tier;assert.deepEqual(inputs,original,'canopy changed an unrelated Source consumer');
 const receipt={source_counts:overhead,source_sprays_preserved:true,paused_recovery:true,source_inputs:s.settings.graphics.source_inputs};
 for(let i=0;i<4;i++)await ui.shortcut('settings','Escape');await ui.item('pause',0);return receipt;
}

// Same night lamp route after real E entry. Inputs are ordinary UI/camera only.
export async function checkLightFx({call,shot,profile}) {
 const ui=pointer(call),sleep=ms=>new Promise(r=>setTimeout(r,ms));
 let s=await call({op:'status'});assert(s.game.driving&&!s.game.boarding.play&&!s.game.paused);
 const original=structuredClone(s.settings.graphics.source_inputs),start=original.lights;
 assert(s.street_lamps.render.on>.5,'LightFx needs the genuine night input');
 await call({op:'pause_menu',action:'toggle'});const held=freeze(await call({op:'status'})),epoch=s.physics.epoch;
 await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();await ui.item('settings',4);
 const fx=()=>s.street_lamps.light_fx;
 async function ready(on,oldGeneration=null){const end=Date.now()+90000;for(;;){
  s=await call({op:'status'});assert.deepEqual(freeze(s),held);assert.equal(s.physics.epoch,epoch);
  assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);
  if(s.graphics.ready&&fx()?.ready&&fx().enabled===on&&fx().renderer?.epoch===epoch
   &&(oldGeneration===null||s.graphics.generation===oldGeneration+1))return;
  assert(Date.now()<end,'bounded same-source LightFx readiness');await sleep(30);
 }}
 await ready(start);assert(fx().state.lamps>0&&fx().state.roofs>0,'actual Source lamps/car roofs absent');
 async function toggle(wanted){if(fx().enabled!==wanted)await ui.item('settings',3);await ready(wanted);
  assert.equal(JSON.parse(readSettings(profile,'graphicsCustom')).lights,wanted,'Source lights key not persisted');}
 // First change always writes a real Source preference, including starts-on.
 await toggle(!start);await toggle(true);
 const counts=[];
 for(const view of ['third','eye','overhead']){
  const raw=await shot('lightfx-on-'+view,view),f=raw.street_lamps.light_fx;
  assert(f.ready&&f.renderer.beams>0&&raw.capture_draw.light_fx_beams>0,'actual controlled car beams missing');
  assert.equal(raw.capture_draw.light_fx_glints,f.renderer.glints);
  counts.push({view,beams:f.renderer.beams,searchlights:f.renderer.searchlights,glints:f.renderer.glints});
 }
 await toggle(false);const off=await shot('lightfx-off-eye','eye');
 assert.equal(off.capture_draw.light_fx_beams+off.capture_draw.light_fx_searchlights+off.capture_draw.light_fx_glints,0);
 await toggle(true);const baseline=await shot('lightfx-before-loss-eye','eye');
 const inputs=baseline.street_lamps.light_fx.state,generation=baseline.graphics.generation;
 await call({op:'gpu_destroy'});await ready(true,generation);
 const restored=await shot('lightfx-restored-eye','eye'),actual=restored.street_lamps.light_fx;
 assert.deepEqual({lamps:actual.state.lamps,roofs:actual.state.roofs},{lamps:inputs.lamps,roofs:inputs.roofs});
 assert.equal(restored.capture_draw.light_fx_beams,baseline.capture_draw.light_fx_beams);
 assert.equal(restored.capture_draw.light_fx_glints,baseline.capture_draw.light_fx_glints);
 assert.deepEqual(freeze(restored),held,'LightFx recovery advanced authoritative play');
 await toggle(start);const source=structuredClone(s.settings.graphics.source_inputs);source.tier=original.tier;
 assert.deepEqual(source,original,'lights changed another Source consumer');
 for(let i=0;i<4;i++)await ui.shortcut('settings','Escape');await ui.item('pause',0);
 return {counts,same_authority:true,paused_recovery:true,source_lights:start,
  glint_positive:counts.some(c=>c.glints>0),audio:'Source has no LightFx audio',whole_quality_qualified:false};
}

// Same saved-Foot Settings route and published pointer rectangles. The new
// render choice does not inject a camera, Source preference or gameplay state.
export async function checkStreetDistance({call,shot,profile}) {
 const sleep=ms=>new Promise(r=>setTimeout(r,ms)),ui=pointer(call),chips=[250,300,400,500,700,1000];
 let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
 const held=freeze(s),epoch=s.physics.epoch,original=structuredClone(s.settings.graphics.source_inputs);
 const start=original.view;assert(chips.includes(start));
 const status=()=>s.settings.graphics.street_distance,custom=()=>readSettings(profile,'graphicsCustom');
 await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();
 s=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
 assert(s.settings.graphics.view.street_distance_ready&&s.settings.graphics.view.street_distance!==null,'real Source street camera unavailable');
 const checked=[];
 async function settled(distance){const until=Date.now()+90000;for(;;){s=await call({op:'status'});assert.deepEqual(freeze(s),held,'distance changed paused body or Source clock');assert.equal(s.physics.epoch,epoch);assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error??'real complete view refusal');const v=status();
  if(!v.pending&&v.ready&&v.draw_ready){assert(v.renderer_pages[1]>=v.stream.declared_cone&&v.renderer_pages[1]<=v.renderer_pages[0],'actual uploaded/render-eligible page cohort');assert.equal(v.accepted,distance);assert.equal(v.stream.current.distance,distance);assert(v.stream.declared_cone>0&&v.stream.declared_cone<=v.stream.owner_slots);assert.equal(v.stream.error,null);assert.equal(s.shared_lighting.atmosphere.eye_reach,distance);assert.equal(s.settings.graphics.source_inputs.view,distance);assert.equal(JSON.parse(custom()).view,distance);const changed=structuredClone(s.settings.graphics.source_inputs);changed.tier=original.tier;changed.view=original.view;assert.deepEqual(changed,original,'view chip changed unrelated quality consumers');checked.push({distance,cone:v.stream.declared_cone,circle:v.stream.declared_circle,lazy_deferred:v.stream.optional_intents_deferred});return;}
  assert(Date.now()<until,'complete same-camera Source cone did not become ready');await sleep(30);
 }}
 // Cover all genuine six choices using the existing Enter cycle in Source order.
 for(let n=0;n<6;n++){const next=chips[(chips.indexOf(status().accepted)+1)%chips.length],before=custom();await ui.item('settings',5);s=await call({op:'status'});if(status().pending)assert.equal(custom(),before,'distance saved before cone upload acknowledgement');await settled(next);}
 assert.equal(status().accepted,start);const chosen=start===1000?700:1000;
 for(let n=0;status().accepted!==chosen;n++){assert(n<6);const next=chips[(chips.indexOf(status().accepted)+1)%6];await ui.item('settings',5);await settled(next);}
 // Reuse the same paused recovery, with the accepted preference and CPU owners.
 const generation=s.graphics.generation;await call({op:'gpu_destroy'});const until=Date.now()+90000;
 for(;;){s=await call({op:'status'});if(s.graphics.ready&&s.graphics.generation>generation&&status().ready&&s.ground_ready&&s.physics.ready)break;assert(Date.now()<until,'accepted street distance recovery');await sleep(30);}
 await settled(chosen);
 for(const view of ['eye','third','overhead'])await shot('street-distance-'+chosen+'-'+view,view);
 // Pictures finish overhead; return through the ordinary view control before
 // requesting another street cone, rather than treating an empty view as ready.
 await call({op:'view',view:'eye'});s=await call({op:'status'});
 await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
 for(let n=0;status().accepted!==start;n++){assert(n<6);const next=chips[(chips.indexOf(status().accepted)+1)%6];await ui.item('settings',5);await settled(next);}
 await shot('street-distance-restored-eye','eye');
 await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
 return {start,checked,selected:chosen,source_chip_order:chips,full_cone_required:true,off_cone_lazy_adaptation:true,physical_recipe_unchanged:true,global_atomic:false,whole_presets_qualified:false};
}

import {adaptiveMemory} from './rust-rapier-r2-local.mjs';
export function sourceGpuProfile(a){
 const bytes=a?.source_gpu_profile_bytes,tag=a?.source_gpu_profile;
 if(tag==='native_full_city_adaptive_v1')return {tag,bytes:adaptiveMemory(a).gpu};
 const historical=bytes===1073741824&&(tag===undefined||tag==='native_1024mib');
 const fullCity=bytes===1342177280&&tag==='native_full_city_1280mib';
 assert(historical||fullCity,'unknown actual Native GPU memory profile');
 return{tag:tag??'historical_native_1024mib',bytes};
}
// Same real saved-Foot F11 observer, explicitly selected by the route harness.
// This changes only ordinary Settings actions; it never edits a game/save actor.
export async function checkManualQuality({call,shot,profile,mark,sourceGraphics,sourceIndex}) {
 const ui=pointer(call),sleep=ms=>new Promise(r=>setTimeout(r,ms));
 let s=await call({op:'status'});assert(!s.game.paused&&!s.game.driving&&!s.game.boarding.play);
 const memoryProfile=sourceGpuProfile(s.physics?.io?.cpu_admission);
 const held=freeze(s),epoch=s.physics.epoch,draws=s.settings.graphics.population.random_draws;
 const custom=readSettings(profile,'graphicsCustom'),original=s.settings.graphics.stored.choice;
 const probeStation=sourceIndex?manualQualityProbeStation(sourceIndex,s.street_lamps?.view?.point):null;
 const order=['ultra','high','medium','low','lowest','custom'],checked=[],autoExitActivations=[];
 const rows=manualQualitySourceRows(sourceGraphics);
 await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);
 s=await ui.ready('settings',(_,s)=>s.settings.page==='Graphics'&&s.settings.graphics.whole_preset_ready);
 assert(s.settings.graphics.whole_preset_ready,'complete Native manual owners unavailable at this ordinary station');
 await call({op:'settings',action:'left'});s=await ui.ready('settings',(_,s)=>s.settings.page==='Quality');
 const g=()=>s.settings.graphics;
 async function settled(choice,before){
  const until=Date.now()+90000;
  for(;;){
   const rawBeforeStatus=readSettings(profile,'graphics');
   s=await call({op:'status'});assert.deepEqual(freeze(s),held,'manual level changed the paused body/clock');
   assert.equal(s.physics.epoch,epoch);assert.equal(g().population.random_draws,draws,'manual level consumed Source life RNG');
   assert.equal(g().last_error,null,g().last_error??'manual Quality refused');
   assert.equal(readSettings(profile,'graphicsCustom'),custom,'manual choice rewrote opaque Custom');
   const phase=manualQualityPreferencePhase(g(),choice,before,readSettings(profile,'graphics'),rawBeforeStatus);
   if(phase==='accepted')before={choice,raw:choice};
   if(phase!=='accepted'){/* Resample the pending owner or a publication crossed by this external read. */}
   else if(g().manual_preset.accepted_ready===false){
    assert.equal(g().stored.choice,choice);assert.equal(readSettings(profile,'graphics'),choice);
   }else {
    assert.equal(g().stored.choice,choice);assert.equal(readSettings(profile,'graphics'),choice);
    // Publication proves the accepted recipe. Availability for the NEXT edit
    // can still wait for an optional off-cone Source page job to finish.

    const e=g().source_inputs;
    if(choice!=='custom'&&choice!=='auto'){
     const q=rows[choice],fields={look:'look',maxRatio:'max_ratio',samples:'samples',shadowSize:'shadow_size',shadowBlur:'shadow_blur',sunEveryFrame:'sun_every_frame',roofs:'roofs',clutter:'clutter',crowd:'crowd',traffic:'traffic',cars:'cars',lights:'lights',lampMap:'lamp_map',view:'view',aniso:'aniso'};
     for(const [a,b]of Object.entries(fields))assert.equal(e[b],q[a],choice+' Source '+a);
     assert.equal(e.people_simple,q.people==='simple');assert.equal(e.half_textures,q.textures==='half');assert.equal(e.soft_shadows,choice==='ultra');assert.equal(e.probe,choice==='ultra');
    }
    if(choice==='auto'){assert(g().automatic.enabled,'ordinary Auto selection has no admitted live owner');assert.equal(g().automatic.accepted,e.tier);assert.equal(g().view.auto_tier,e.tier);}
    assert.equal(g().antialiasing.physical_samples,e.samples===0?1:4);assert.equal(g().texture_filtering.scale,e.aniso);
    assert.equal(g().current_shadow_quality.sun_size,e.shadow_size);assert.equal(g().current_shadow_quality.soft,e.soft_shadows);
    assert(g().material_controls.ground_replacement.required_ready);assert(g().material_controls.ground_replacement.pages.filter(p=>p.required).every(p=>p.target_ready));
    assert(g().resolution.viewport_matches_window);assert.equal(g().resolution.current_credit[1],g().resolution.target_owned_gpu_bytes);
    if(e.probe)assert(g().car_probe.content_ready,'Ultra needs genuine complete150m six-direction donors');
    if(manualQualityProgress(g(),choice)==='ready'){
     checked.push({choice,inputs:e,targets:g().resolution,shadows:g().current_shadow_quality,probe:g().car_probe.content_ready,next_start_textures:g().texture_resolution.next_start});return;
    }
   }
   assert(Date.now()<until,`complete manual Quality preparation/rollback did not settle: ${phase==='reading_publication'?'status/profile publication':g().manual_preset.next_edit_wait??'unready'} (${g().stored.choice})`);await sleep(30);
  }
 }
 async function press(action,wanted){const before={choice:g().stored.choice,raw:readSettings(profile,'graphics')};await call({op:'settings',action});await settled(wanted,before);}
 async function advance(){const next=manualQualityAdvance(g().stored.choice,(g().auto_selection_ready??g().auto_policy_ready)===true);await press(next.action,next.choice);}
 async function activateDrawnAuto(){
  const until=Date.now()+90000,attempt={commands:0,unpublished:0,readiness_waits:0,last:null};
  const before={choice:'auto',raw:'auto'};
  function authenticate(){
   assert.deepEqual(freeze(s),held);assert.equal(s.physics.epoch,epoch);
   assert.equal(g().population.random_draws,draws);assert.equal(readSettings(profile,'graphicsCustom'),custom);
   return manualQualityActivationChoice(s,readSettings(profile,'graphics'));
  }
  for(;;){
   s=await call({op:'status'});let wanted=authenticate();
   if(wanted!==null){assert(attempt.commands>0,'manual choice changed before ordinary Auto activation');await settled(wanted,before);autoExitActivations.push({...attempt,accepted:wanted});return;}
   if(g().whole_preset_ready){
    const readyBefore=g().whole_preset_ready;
    s=await call({op:'settings',action:'activate'});attempt.commands++;
    wanted=authenticate();
    if(wanted!==null){await settled(wanted,before);autoExitActivations.push({...attempt,accepted:wanted});return;}
    // The command's own editable Snapshot can be consumed before its Queue
    // fence completes. The later response recomputes readiness; it is not an
    // input-time receipt. Retain the same Auto owner and retry ordinary Enter.
    attempt.unpublished++;
    attempt.last={before_rpc_ready:readyBefore,reply_ready:g().whole_preset_ready,reply_auto_pending:g().automatic?.pending,reply_retiring:g().automatic?.retiring_old_frames,frames:s.frames};
   }else attempt.readiness_waits++;
   assert(Date.now()<until,'actual Auto owners did not accept the ordinary manual activation: '+JSON.stringify(attempt));await sleep(30);
  }
 }

 // Enter selects the tier drawn AT that actual command, including after a
 // legitimate Auto change during capture; never guess from an older response.
 if(original==='auto')await activateDrawnAuto();
 let coldAutoSelection=null;
 if(['high','low'].includes(original)&&(g().auto_selection_ready??g().auto_policy_ready)===true&&g().car_probe.gpu?.prepared===false){
  // Ordinary forward chip actions reach Auto without first selecting Ultra.
  // This catches a saved manual start whose probe producer has never run.
  let probeBeforeAuto=null;const choices=[];
  for(let n=0;g().stored.choice!=='auto';n++){
   assert(n<8);choices.push(g().stored.choice);
   if(g().stored.choice==='custom')probeBeforeAuto=g().car_probe.gpu?.prepared;
   await advance();
  }
  assert(!choices.includes('ultra'),'cold Auto setup unnecessarily prewarmed Ultra');
  coldAutoSelection={initial:original,probe_prepared_at_start:false,probe_prepared_before_auto:probeBeforeAuto,probe_prepared_after_auto:g().car_probe.gpu?.prepared,ordinary_choices:choices};
  await shot('manual-quality-cold-auto-eye','eye');await activateDrawnAuto();
  for(let n=0;g().stored.choice!==original;n++){assert(n<8);await advance();}
 }
 const restore=g().stored.choice;
 for(const wanted of ['lowest','low','medium','high','ultra','custom']){
  for(let n=0;g().stored.choice!==wanted;n++){assert(n<8);await advance();}
  await shot('manual-quality-'+wanted+'-eye','eye');await shot('manual-quality-'+wanted+'-top','overhead');
 }
 for(let n=0;g().stored.choice!==restore;n++){assert(n<8);await advance();}
 const autoSelection=(g().auto_selection_ready??g().auto_policy_ready)===true;
 if(autoSelection){
  for(let n=0;g().stored.choice!=='ultra';n++){assert(n<8);await advance();}
  await press('left','auto');await shot('manual-quality-auto-eye','eye');
  await activateDrawnAuto();
  for(let n=0;g().stored.choice!==restore;n++){assert(n<8);await advance();}
 }
 await shot('manual-quality-restored-eye','eye');
 if(mark)mark('manual-quality-complete',s);
 await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
 return{original,accepted:restore,checked,source_gpu_profile:memoryProfile,source_manual_order:order,custom_preserved:true,source_probe_station:probeStation,cold_auto_selection:coldAutoSelection,auto_exit_activations:autoExitActivations,auto_selection_checked:autoSelection,auto_live_performance_qualified:false,auto_qualified:false,device_qualified:true,performance_qualified:false};
}

// Existing ordinary chip protocol. Enter on Auto keeps its actually drawn
// tier; Right deliberately selects Ultra when the fixed-tier cycle needs it.
export function manualQualityAdvance(choice,automatic){
 const order=['ultra','high','medium','low','lowest','custom'];
 if(choice==='auto')return{action:'right',choice:'ultra'};
 const at=order.indexOf(choice);assert(at>=0,'actual canonical quality choice');
 return{action:'activate',choice:choice==='custom'&&automatic?'auto':order[(at+1)%order.length]};
}

// Auto selection publishes its preference at the acknowledged recipe boundary.
// A later live request or old-frame retirement must retain that published Auto
// preference, rather than resurrecting the choice from before the UI action.
export function manualQualityPreferencePhase(graphics,choice,before,raw,rawBeforeStatus=raw){
 let phase;
 if(graphics.manual_preset.pending){
  assert.equal(graphics.stored.choice,before.choice);
  assert(graphics.manual_preset.accepted_canvas_current,'pending tier lost its accepted canvas');
  phase='preparing';
 }else if(graphics.stored.choice===choice){
  if(choice==='auto'){
   assert(graphics.automatic?.enabled,'published Auto has no admitted live owner');
   assert.equal(graphics.automatic.accepted,graphics.source_inputs.tier);
   assert.equal(graphics.view.auto_tier,graphics.source_inputs.tier);
  }
  phase='accepted';
 }else{
  assert(graphics.automatic?.pending,'actual requested choice was not published');
  assert.equal(graphics.stored.choice,before.choice);phase='preparing';
 }
 // The RPC snapshot and FileStorage are separate observations. Publication
 // can occur while that snapshot is in transit; neither mixed observation
 // proves acceptance. Require a coherent bracket on a later existing poll.
 for(const value of [rawBeforeStatus,raw])assert(value===before.raw||value===choice,'unexpected graphics preference write');
 if(rawBeforeStatus!==raw||raw!==graphics.stored.choice)return 'reading_publication';
 return phase;
}

// Readiness only; the caller retains ALL actual recipe, preference, body,
// epoch, RNG and resource checks before accepting this ordinary UI boundary.
export function manualQualityProgress(graphics,choice){
 if(graphics.manual_preset.pending)return 'preparing';
 assert.equal(graphics.stored.choice,choice,'actual manual choice was not published');
 if(choice==='auto'&&graphics.automatic?.pending)return 'accepted_auto_preparing';
 if(choice==='auto'&&graphics.automatic?.retiring_old_frames)return 'accepted_auto_retiring';
 if(graphics.manual_preset.accepted_ready===false)return 'accepted_preparing';
 return graphics.whole_preset_ready?'ready':'accepted_waiting_for_next_edit';
}

// Existing CPU-only observer checks: publication, a subsequent live request,
// and retirement are different phases, with one monotonically accepted choice.
export function selfTestManualQualityPublication(){
 const prior={choice:'custom',raw:'custom'};
 const g={stored:{choice:'custom'},manual_preset:{pending:false,accepted_ready:true},automatic:{enabled:false,pending:true,retiring_old_frames:false,accepted:'lowest'},source_inputs:{tier:'lowest'},view:{auto_tier:'lowest'},whole_preset_ready:true};
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'custom'),'preparing');
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'auto','custom'),'reading_publication');
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'auto','auto'),'reading_publication');
 assert.throws(()=>manualQualityPreferencePhase(g,'auto',prior,'high'));
 g.stored.choice='auto';g.automatic.enabled=true;g.automatic.accepted=g.source_inputs.tier=g.view.auto_tier='ultra';
 const accepted={choice:'auto',raw:'auto'};
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'custom','custom'),'reading_publication');
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'auto','custom'),'reading_publication');
 assert.equal(manualQualityPreferencePhase(g,'auto',prior,'auto'),'accepted');
 assert.equal(manualQualityProgress(g,'auto'),'accepted_auto_preparing');
 assert.equal(manualQualityPreferencePhase(g,'auto',accepted,'auto'),'accepted');
 g.automatic.pending=false;g.automatic.retiring_old_frames=true;
 assert.equal(manualQualityPreferencePhase(g,'auto',accepted,'auto'),'accepted');
 assert.equal(manualQualityProgress(g,'auto'),'accepted_auto_retiring');
 g.automatic.retiring_old_frames=false;assert.equal(manualQualityProgress(g,'auto'),'ready');
 for(const change of [x=>x.automatic.enabled=false,x=>x.automatic.accepted='high',x=>x.view.auto_tier='high']){
  const bad=structuredClone(g);change(bad);assert.throws(()=>manualQualityPreferencePhase(bad,'auto',accepted,'auto'));
 }
 assert.throws(()=>manualQualityPreferencePhase(g,'auto',accepted,'custom'));
 const regressed=structuredClone(g);regressed.stored.choice='custom';regressed.automatic.pending=true;
 assert.throws(()=>manualQualityPreferencePhase(regressed,'auto',accepted,'custom'));
 const manual=structuredClone(g);manual.stored.choice='high';manual.manual_preset.pending=true;manual.manual_preset.accepted_canvas_current=true;
 assert.equal(manualQualityPreferencePhase(manual,'medium',{choice:'high',raw:'high'},'high'),'preparing');
 assert.equal(manualQualityPreferencePhase(manual,'medium',{choice:'high',raw:'high'},'medium','high'),'reading_publication');
 assert.throws(()=>manualQualityPreferencePhase(manual,'medium',{choice:'high',raw:'high'},'low'));
 manual.manual_preset.accepted_canvas_current=false;
 assert.throws(()=>manualQualityPreferencePhase(manual,'medium',{choice:'high',raw:'high'},'high'));
 const row={settings:{page:'Quality',selected:'ManualQuality',graphics:{...structuredClone(g),last_error:null}}};
 // A consumed command can return ready=true after the input-time Queue fence.
 assert.equal(manualQualityActivationChoice(row,'auto'),null);
 const requested=structuredClone(row);requested.settings.graphics.manual_preset={pending:true,requested:'ultra',accepted_canvas_current:true};
 assert.equal(manualQualityActivationChoice(requested,'auto'),'ultra');
 assert.equal(manualQualityActivationChoice(requested,'ultra'),'ultra');
 const published=structuredClone(row);published.settings.graphics.stored.choice='ultra';published.settings.graphics.automatic.enabled=false;
 assert.equal(manualQualityActivationChoice(published,'ultra'),'ultra');
 for(const field of ['page','selected']){const foreign=structuredClone(row);foreign.settings[field]='Graphics';assert.throws(()=>manualQualityActivationChoice(foreign,'auto'));}
 assert.throws(()=>manualQualityActivationChoice(row,'high'));
 const refused=structuredClone(row);refused.settings.graphics.last_error='actual refusal';assert.throws(()=>manualQualityActivationChoice(refused,'auto'));

}

export function manualQualitySourceRows(sourceGraphics){
 assert(Buffer.byteLength(sourceGraphics)<=128*1024,"bounded actual Source graphics table");
 return Object.fromEntries(['ultra','high','medium','low','lowest'].map(t=>{
  const row=sourceGraphics.match(new RegExp('^  '+t+': (\\{[^\\n]+\\}),?$', 'm'));
  assert(row,'actual Source manual tier '+t);
  return [t,JSON.parse(row[1].replace(/([a-zA-Z][a-zA-Z0-9]*):/g,'"$1":').replace(/'/g,'"'))];
 }));
}

// The real Settings response owns the selected tier. Pending Auto preparation
// can consume a disabled-row action without selecting a manual candidate.
export function manualQualityDrawnChoice(graphics){
 const choice=graphics.manual_preset.pending?graphics.manual_preset.requested:graphics.stored.choice;
 if(choice==='auto')return null;
 assert(['ultra','high','medium','low','lowest'].includes(choice),'actual drawn Auto tier');
 assert.equal(choice,graphics.view.auto_tier,'Enter on Auto did not select its actual drawn tier');
 return choice;
}

// Authenticate both ordinary row ownership and its ACTUAL accepted/requested
// recipe. A nonpublished action never counts as selecting a manual tier.
export function manualQualityActivationChoice(state,raw){
 assert.equal(state.settings.page,'Quality');assert.equal(state.settings.selected,'ManualQuality','ordinary manual row lost selection');
 const g=state.settings.graphics;assert.equal(g.last_error,null,g.last_error??'Auto exit refused');
 const wanted=manualQualityDrawnChoice(g);
 const phase=manualQualityPreferencePhase(g,wanted??'auto',{choice:'auto',raw:'auto'},raw);
 if(wanted===null)assert.equal(phase,'accepted','actual unchanged Auto owner is not coherent');
 // A known manual request can publish while its response is in transit;
 // settled() authenticates the next coherent status/profile before success.
 return wanted;
}

// Qualification setup only: the Native consumer independently validates this
// same full150m cube and prepared/current/Queue owners before any acceptance.
export function manualQualityProbeStation(index,point){
 assert(!index.countryside,'observer-setup: use an authenticated city station for this existing F11 check');
 assert(Array.isArray(point)&&point.length===2&&point.every(Number.isFinite),'observer-setup: actual Source probe anchor unavailable');
 assert(index.origin?.length===2&&index.size?.length===2&&index.tile>0&&Number.isInteger(index.cols)&&Number.isInteger(index.rows),'observer-setup: actual Source map extent unavailable');
 const bounds=[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]],lo=point.map(v=>v-150),hi=point.map(v=>v+150);
 assert([0,1].every(a=>lo[a]>=bounds[a]&&hi[a]<=bounds[a+2]),'observer-setup: full150m probe cube crosses authenticated Source extent; use a genuine interior saved-Foot station');
 const a=lo.map((v,k)=>Math.floor((v+index.origin[k])/index.tile)),b=hi.map((v,k)=>Math.floor((v+index.origin[k])/index.tile));
 assert((b[0]-a[0]+1)*(b[1]-a[1]+1)<=9,'observer-setup: actual Source probe grid bound');
 const declared=new Set(index.tiles.map(t=>t[0]+'_'+t[1])),tiles=[];
 for(let i=Math.max(0,a[0]);i<=Math.min(index.cols-1,b[0]);i++)for(let j=Math.max(0,a[1]);j<=Math.min(index.rows-1,b[1]);j++){assert(declared.has(i+'_'+j),'observer-setup: actual Source probe donor is undeclared');tiles.push([i,j]);}
 return{point:[...point],bounds,lo,hi,tiles,horizontal_half_extent:150,scope:'authenticated declared city donors only; actual preparation/fit remains Native admission'};
}
