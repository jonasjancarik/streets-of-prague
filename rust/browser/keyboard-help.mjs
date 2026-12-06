// Context/commands/translation come from shared Rust. This adapter owns DOM,
// browser focus and the genuine prior pause state; it creates no game inputs.
export function keyboardHelp({canOpen,card,release,pause,isPaused,save,canvas,onError}) {
 const dialog=document.createElement('dialog');dialog.id='keyboard-help';dialog.setAttribute('aria-labelledby','keyboard-help-title');
 const style=document.createElement('style');style.textContent=`#keyboard-help{box-sizing:border-box;width:min(760px,96vw);max-height:92dvh;overflow:auto;background:#17222e;color:#f5f2e9;border:1px solid #aeb8bf;border-radius:12px;padding:20px;font:16px/1.45 system-ui}#keyboard-help::backdrop{background:#0009}#keyboard-help header{display:flex;align-items:start;gap:12px;justify-content:space-between}#keyboard-help h2{margin:0;font-size:22px}#keyboard-help button{font:inherit;min-height:44px;padding:6px 12px;color:inherit;background:#344351;border:1px solid #85939f;border-radius:6px}#keyboard-help button:focus-visible,#keyboard-help :focus-visible{outline:3px solid #e8c25a;outline-offset:3px}#keyboard-help .key-row{display:flex;gap:6px;margin:6px 0}#keyboard-help .key{flex:1;min-width:0;min-height:68px;padding:5px 2px;background:#283744;border:1px solid #556575;border-radius:6px;text-align:center;box-sizing:border-box}#keyboard-help .key.on{background:#574724;border-color:#d6b559}#keyboard-help kbd{font:bold 15px monospace}#keyboard-help .key span{display:block;font-size:12px;line-height:1.2;overflow-wrap:anywhere}#keyboard-help dl{display:grid;grid-template-columns:auto 1fr;gap:7px 16px}#keyboard-help dt{font-weight:bold}#keyboard-help dd{margin:0}#keyboard-help .extra{flex-wrap:wrap}#keyboard-help .extra .key{flex:1 0 60px}#keyboard-help p{margin:12px 0}#keyboard-help summary{cursor:pointer;min-height:44px;display:flex;align-items:center}@media(max-width:440px){#keyboard-help{padding:12px}.key-row{gap:3px!important}#keyboard-help .key span{font-size:10px}#keyboard-help .key{min-height:60px}#keyboard-help h2{font-size:19px}}`;
 document.head.append(style);document.body.append(dialog);if(!canvas.hasAttribute('tabindex'))canvas.tabIndex=0;
 const button=document.createElement('button');button.id='help-open';button.type='button';button.textContent='Help · F1';document.querySelector('#toolbar').append(button);
 let shown=false,priorPause=false,blurred=false,focus=null,view=null;
 const element=(tag,text)=>{const e=document.createElement(tag);if(text)e.textContent=text;return e;};
 function close({restore=true}={}){
  if(!shown)return false;shown=false;dialog.close();dialog.replaceChildren();view=null;
  // DOM/text references go first, then the Rust card's exact retained loan.
  release();if(restore)pause(priorPause||blurred);
  if(restore)(focus?.isConnected&&focus.tabIndex>=0?focus:canvas).focus?.();focus=null;return true;
 }
 function open(){
  if(shown)return true;if(!canOpen())return false;
  priorPause=isPaused();
  try{
   const next=card();if(!Array.isArray(next.keys)||next.keys.length!==24)throw Error('Bounded shared control card unavailable');
   const uses=next.keys.filter(Boolean),byKey=new Map(uses.map(k=>[k.key,k]));view=next;
   const head=element('header'),title=element('h2',next.title);title.id='keyboard-help-title';const exit=element('button',next.close);exit.type='button';exit.addEventListener('click',()=>close());head.append(title,exit);dialog.append(head);
   const keyboard=element('div');keyboard.setAttribute('aria-hidden','true');
   const rows=[['Q','W','E','R','T','Y','U'],['A','S','D','F','G','H','J'],['Z','X','C','V','B','N','M']];
   const keycap=(name)=>{const use=byKey.get(name),key=element('div');key.className='key'+(use?' on':'');key.append(element('kbd',name));if(use){key.append(element('span',use.label));key.title=use.description;}return key;};
   const drawn=new Set();for(const names of rows){const row=element('div');row.className='key-row';for(const key of names){row.append(keycap(key));drawn.add(key);}keyboard.append(row);}
   const extra=element('div');extra.className='key-row extra';for(const use of uses)if(!drawn.has(use.key))extra.append(keycap(use.key));keyboard.append(extra);dialog.append(keyboard,element('p',next.note));
   const details=element('details'),summary=element('summary',next.language==='cs'?'Úplné popisy kláves':'Full key descriptions'),list=element('dl');details.open=true;for(const use of uses)list.append(element('dt',use.key),element('dd',use.description));details.append(summary,list);dialog.append(details);
   dialog.lang=next.language;button.textContent=(next.language==='cs'?'Pomoc':'Help')+' · F1';focus=document.activeElement;priorPause=isPaused();blurred=false;pause(true);dialog.showModal();shown=true;exit.focus();return true;
  }catch(error){dialog.replaceChildren();view=null;release();if(dialog.open)dialog.close();pause(priorPause);onError(error);return false;}
 }
 button.addEventListener('click',open);
 dialog.addEventListener('cancel',e=>{e.preventDefault();close();});
 dialog.addEventListener('keydown',e=>{e.stopPropagation();if(e.code==='F1'||e.code==='Escape'){e.preventDefault();if(!e.repeat)close();}else if(e.code==='F5'){e.preventDefault();if(!e.repeat)save();}});
 addEventListener('blur',()=>{if(shown)blurred=true;});document.addEventListener('visibilitychange',()=>{if(shown&&document.hidden)blurred=true;});
 return {open,close,toggle:()=>shown?close():open(),shown:()=>shown,status:()=>({open:shown,mode:view?.mode??null,language:view?.language??null,title:view?.title??null,keys:view?.keys.filter(Boolean)??[],focused:shown&&dialog.contains(document.activeElement)})};
}
