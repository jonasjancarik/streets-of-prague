// Adds only actual installed help/menu actions to an existing owned scenario.
import assert from'node:assert/strict';
const frozen=s=>({game:s.game,progress:s.progress,weather_time:s.weather_fx?.time,scene_steps:s.physics?.scene?.steps,epoch:s.physics?.epoch});
export async function checkControlsHelp({call,step,shot,mark},mode,{languages=false,openCredits=false,openNewsletter=false}={}){
 let s=await call({op:'status'});const original={view:s.game.view,lang:s.pause_menu.state.language,paused:s.game.paused};
 const receipts=[];let browserOpened=false,newsletterOpened=false;
 async function language(lang){
  s=await call({op:'status'});if(s.pause_menu.state.language===lang)return;
  assert(!s.pause_menu.state.open,'help observer must own its menu');await call({op:'pause_menu',action:'toggle'});
  s=await call({op:'pause_menu',action:'language'});assert.equal(s.pause_menu.state.language,lang);
  s=await call({op:'pause_menu',action:'close'});assert.equal(s.game.paused,original.paused);
 }
 for(const lang of languages?['en','cs']:[original.lang]){
  await language(lang);const view=mode==='foot'?'eye':'overhead';await call({op:'view',view});
  s=await call({op:'controls_help',action:'toggle'});assert(s.controls_help.open&&s.game.paused);
  assert.equal(s.controls_help.context.mode,mode);assert.equal(s.controls_help.context.lang,lang);
  const held=frozen(s);s=await step({throttle:1,steer:1,jump:true},60);assert.deepEqual(frozen(s),held,'controls card advanced the paused game or weather');
  await assert.rejects(()=>call({op:'interact'}),/controls help/i);
  await assert.rejects(()=>call({op:'pause',value:false}),/controls help/i);
  const label=`controls-help-${mode}-${lang}`,p=await shot(label,view);
  assert(p.controls_help.open&&p.capture_draw.hud_draws>0&&!p.game_hud.visible);
  assert(p.controls_help.rows[0].includes(lang==='cs'?'OVLÁDÁNÍ':'KEYBOARD'));
  assert(p.controls_help.rows.every(x=>x.length===0||[...x].length<=64));
  assert.deepEqual(frozen(await call({op:'status'})),held);
  s=await call({op:'controls_help',action:'credits'});assert(s.controls_help.credits&&s.game.paused);assert.deepEqual(frozen(s),held);
  const credits=await shot('credits-'+mode+'-'+lang,view);assert(credits.controls_help.rows.some(l=>l.includes('OpenStreetMap')));assert(credits.controls_help.rows.some(l=>l.includes('SOURCE')||l.includes('ZDROJ')));assert.deepEqual(frozen(await call({op:'status'})),held);
  if(openCredits&&!browserOpened){
   s=await call({op:'controls_help',action:'open_credits'});assert(s.source_links.last_opened==='credits'&&!s.source_links.launch_failed,'actual OS browser request failed');
   assert.equal(s.source_links.destination,'https://github.com/jonasjancarik/streets-of-prague#credits');assert.deepEqual(frozen(s),held);browserOpened=true;
  }
  s=await call({op:'controls_help',action:'credits'});assert(!s.controls_help.credits&&s.controls_help.open);assert.deepEqual(frozen(s),held);
  s=await call({op:'controls_help',action:'services'});assert(s.controls_help.services&&s.controls_help.open&&!s.controls_help.credits&&s.game.paused);assert.deepEqual(frozen(s),held);
  assert.equal(s.controls_help.rows[13],'https://play.streetsofprague.com/?menu');
  assert(s.controls_help.rows[2].startsWith('N '));
  const services=await shot('web-services-'+mode+'-'+lang,view);assert(services.capture_draw.hud_draws>0);assert.deepEqual(frozen(await call({op:'status'})),held);
  if(openNewsletter&&!newsletterOpened){
   s=await call({op:'controls_help',action:'open_newsletter'});assert.equal(s.source_links.last_opened,'newsletter');assert(!s.source_links.launch_failed);assert.equal(s.source_links.destination,'https://play.streetsofprague.com/?menu');assert.deepEqual(frozen(s),held);newsletterOpened=true;
  }
  s=await call({op:'controls_help',action:'updates'});assert(s.controls_help.updates&&s.controls_help.open&&s.game.paused);assert.deepEqual(frozen(s),held);
  assert.equal(s.native_build.format,'sop-native-build/1');assert.equal(s.native_build.product,'Streets of Prague Native');
  assert.equal(s.controls_help.rows[13],'https://play.streetsofprague.com/');
  assert(s.controls_help.rows[11].startsWith('R '));assert(s.controls_help.rows[12].startsWith('B '));
  const identity=await shot('build-version-'+mode+'-'+lang,view);assert(identity.capture_draw.hud_draws>0&&identity.controls_help.updates);assert.deepEqual(frozen(await call({op:'status'})),held);
  // This ordinary offline panel check neither requests the version document
  // nor opens a browser. Those remain explicit player R/B actions.
  s=await call({op:'controls_help',action:'services'});assert(s.controls_help.services&&!s.controls_help.updates);assert.deepEqual(frozen(s),held);
  s=await call({op:'controls_help',action:'credits'});assert(s.controls_help.open&&!s.controls_help.services&&!s.controls_help.credits);assert.deepEqual(frozen(s),held);
  receipts.push({label,view,mode,language:lang,paused_game_retained:true,credits_connected:true,newsletter_panel_connected:true,build_identity_panel_connected:true,published_version_request_qualified:false,newsletter_browser_requested:newsletterOpened,external_browser_requested:browserOpened,page_availability_qualified:false,visual_review_required:true});
  s=await call({op:'controls_help',action:'close'});assert(!s.controls_help.open);assert.equal(s.game.paused,original.paused);
  assert.deepEqual({...s.game,paused:true},held.game);mark(label,s);
 }
 await language(original.lang);await call({op:'view',view:original.view});
 // Opening from an already paused menu must preserve that pause on close.
 if(!original.paused){await call({op:'pause_menu',action:'toggle'});s=await call({op:'controls_help',action:'toggle'});assert(s.controls_help.open&&s.game.paused);s=await call({op:'pause_menu',action:'close'});assert(!s.controls_help.open&&s.game.paused&&s.pause_menu.state.open);s=await call({op:'pause_menu',action:'close'});assert(!s.game.paused);}
 return receipts;
}
