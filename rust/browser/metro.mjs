// Native/Core supplies every row, ticket choice, timetable and Inspector rule.
// This adapter only sends ordinary actions and renders the current modal.
const keys={KeyW:'up',ArrowUp:'up',KeyS:'down',ArrowDown:'down',KeyA:'left',ArrowLeft:'left',KeyD:'right',ArrowRight:'right',KeyE:'confirm',Enter:'confirm',Escape:'back',Digit1:'ticket1',Digit2:'ticket2',Digit3:'ticket3',Digit4:'ticket4',Digit5:'without'};
export class MetroUI{
 constructor(get,{allowed,changed,failure}){
  this.get=get;this.allowed=allowed;this.changed=changed;this.failure=failure;this.last='';this.state={active:false};
  const style=document.createElement('style');style.textContent='#metro-modal[hidden],#inspector-prompt[hidden]{display:none}#metro-modal{position:absolute;inset:8% max(8%,12px);z-index:4;max-width:660px;margin:auto;padding:16px;background:#17222ef5;border:1px solid #aeb8bf;border-radius:10px;display:flex;flex-direction:column;overflow:auto;box-sizing:border-box}#metro-modal h2{margin:0 0 8px}#metro-modal ol{list-style:none;padding:0;margin:0 0 12px;overflow:auto;min-height:0}#metro-modal li{padding:3px 6px;white-space:pre-wrap}#metro-modal li[aria-current=true]{background:#66521a;color:#fff4ce}#metro-modal nav{display:flex;gap:6px;flex-wrap:wrap}#metro-modal button,#inspector-prompt button{min-width:44px;min-height:44px;font:inherit}#inspector-prompt{position:absolute;bottom:15%;left:50%;transform:translateX(-50%);z-index:3;max-width:90%;padding:12px;background:#17222ef0;border:1px solid #e8c25a;border-radius:8px}';document.head.append(style);
  this.box=document.createElement('section');this.box.id='metro-modal';this.box.hidden=true;this.box.setAttribute('role','dialog');this.box.setAttribute('aria-modal','true');this.box.setAttribute('aria-label','Metro');
  const heading=document.createElement('h2');heading.textContent='Metro';this.rows=document.createElement('ol');this.rows.setAttribute('aria-live','polite');
  const nav=document.createElement('nav');nav.setAttribute('aria-label','Metro controls');
  for(const [key,label]of [['up','↑'],['down','↓'],['left','←'],['right','→'],['confirm','E · Enter'],['back','Esc'],['ticket1','1'],['ticket2','2'],['ticket3','3'],['ticket4','4'],['without','5']]){const b=document.createElement('button');b.type='button';b.textContent=label;b.dataset.metro=key;b.addEventListener('click',()=>this.action(key));nav.append(b);}
  this.box.append(heading,this.rows,nav);document.body.append(this.box);
  this.prompt=document.createElement('aside');this.prompt.id='inspector-prompt';this.prompt.hidden=true;this.prompt.setAttribute('role','status');this.note=document.createElement('span');this.pay=document.createElement('button');this.pay.type='button';this.pay.textContent='B · Pay fine';this.pay.addEventListener('click',()=>this.payment());this.prompt.append(this.note,this.pay);document.body.append(this.prompt);
 }
 render(){const game=this.get();if(!game?.metro_state)return;const state=JSON.parse(game.metro_state());this.state=state;const shown=state.active&&this.allowed();
  if(this.box.hidden===shown){this.box.hidden=!shown;if(shown){this.last='';this.changed();queueMicrotask(()=>this.box.querySelector('[data-metro=confirm]').focus());}}
  const rows=JSON.stringify(state.rows||[]);if(rows!==this.last){this.last=rows;this.rows.replaceChildren(...(state.rows||[]).map(text=>{const row=document.createElement('li');row.textContent=text;row.setAttribute('aria-current',String(text.startsWith('>')));return row;}));this.rows.querySelector('[aria-current=true]')?.scrollIntoView({block:'nearest'});}
  const inspector=state.inspector;const paying=!state.active&&inspector?.phase==='decide'&&this.allowed();this.prompt.hidden=!paying;
  if(paying){this.note.textContent=`${state.czech?'Přepravní kontrola':'Ticket inspection'} · ${Math.max(0,Math.ceil(inspector.left))} s · `;this.pay.textContent=`B · ${state.czech?'Zaplatit':'Pay'} ${state.fine} Kč`;}
 }
 action(key,repeat=false){if(!this.allowed())return false;try{const consumed=this.get()?.metro_input(key,repeat);this.render();return!!consumed;}catch(error){this.failure(error);return true;}}
 key(code,repeat=false){if(!this.allowed())return false;if(!this.state.active){if(code==='KeyB'&&!repeat&&this.state.inspector?.phase==='decide'){this.payment();return true;}return false;}const key=keys[code];if(!key)return false;if(repeat&&!['up','down','left','right'].includes(key))return true;return this.action(key,repeat);}
 payment(){if(!this.allowed())return;try{this.get()?.inspector_pay();this.render();}catch(error){this.failure(error);}}
}
