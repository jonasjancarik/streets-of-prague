// Source settings.ts Sound > Radio settings. The Rust owner returns the
// actual policy; this view owns only disclosure/focus, never station rules,
// storage or random draws. Pointer, keyboard and controller share edit().
const text={
 en:['Radio settings','Stations in new cars','Equal chance','By listener numbers',
  'Each selected station has an equal chance. Cars you have already used keep their station.',
  'Stations with more daily listeners appear more often, using audience figures published in May 2026. Stations without comparable figures get the same small chance. Cars you have already used keep their station.',
  'Choose the stations you want to hear. Unchecked stations are skipped in every car.',
  'No stations selected. Select a station to hear the radio again.',
  'Could not save this preference. It still applies this session.'],
 cs:['Nastavení rádia','Stanice v nových autech','Stejná pravděpodobnost','Podle poslechovosti',
  'Každá vybraná stanice má stejnou šanci. Auta, ve kterých jste už jeli, si svou stanici ponechají.',
  'Stanice s vyšší denní poslechovostí se objevují častěji, podle údajů zveřejněných v květnu 2026. Stanice bez srovnatelných údajů dostávají stejnou malou šanci. Auta, ve kterých jste už jeli, si svou stanici ponechají.',
  'Vyberte stanice, které chcete poslouchat. Nezaškrtnuté stanice se v žádném autě nehrají.',
  'Není vybraná žádná stanice. Vyberte alespoň jednu, aby rádio mohlo znovu hrát.',
  'Nastavení se nepodařilo uložit. Pro tuto hru stále platí.'],
};
export class RadioSettings{
 constructor(edit){this.edit=edit;this.open=false;this.selected=0;this.model=null;this.root=null;this.error='';}
 toggle(){if(!this.open){if(!this.edit('prepare',0,0))return false;}this.open=!this.open;this.sync();return this.open;}
 close(){this.open=false;this.sync();}
 change(kind,index,value){this.edit(kind,index,value);}
 // This is disclosure focus only. The policy transaction stays in Rust.
 key(name){if(!this.open)return false;
  if(name==='up'||name==='down'){this.selected=Math.max(0,Math.min(10,this.selected+(name==='down'?1:-1)));this.sync();return true;}
  if(!['left','right','activate'].includes(name)||!this.model?.ready)return true;
  if(this.selected===0){const audience=this.model.distribution==='audience';this.change('distribution',0,name==='left'?0:name==='right'?1:Number(!audience));}
  else{const at=this.selected-1;this.change('allowed',at,name==='left'?0:name==='right'?1:Number(!this.model.allowed[at]));}
  return true;
 }
 render(root,model,lang){this.model=model;this.lang=lang;this.root=root;
  if(!root.querySelector('[data-radio-policy]')){
   const detail=document.createElement('details'),summary=document.createElement('summary');detail.dataset.radioPolicy='';detail.append(summary);
   summary.addEventListener('click',e=>{e.preventDefault();this.toggle();});
   const label=document.createElement('label'),name=document.createElement('span'),select=document.createElement('select');
   for(const id of ['random','audience'])select.add(new Option('',id));label.append(name,select);detail.append(label);
   select.addEventListener('change',()=>this.change('distribution',0,Number(select.value==='audience')));
   select.addEventListener('focus',()=>{this.selected=0;this.sync();});
   const distribution=document.createElement('p'),note=document.createElement('p');detail.append(distribution,note);
   for(let i=0;i<10;i++){const row=document.createElement('label'),check=document.createElement('input'),title=document.createElement('span');check.type='checkbox';
    check.addEventListener('change',()=>this.change('allowed',i,Number(check.checked)));
    check.addEventListener('focus',()=>{this.selected=i+1;this.sync();});row.append(check,title);detail.append(row);}
   const empty=document.createElement('p'),status=document.createElement('p');status.setAttribute('role','status');detail.append(empty,status);
   root.querySelector('[data-row="radio"]')?.append(detail);
   this.nodes={detail,summary,label,name,select,distribution,note,empty,status,rows:[...detail.querySelectorAll('input')]};
  }this.sync();
 }
 sync(){const n=this.nodes;if(!n||!this.root?.contains(n.detail))return;const m=this.model,t=text[this.lang]??text.en;
  n.detail.open=this.open;n.summary.textContent=t[0]+' · R';n.name.textContent=t[1];n.select.options[0].textContent=t[2];n.select.options[1].textContent=t[3];
  n.select.value=m?.distribution??'random';n.select.disabled=!m?.ready;n.distribution.textContent=t[m?.distribution==='audience'?5:4];n.note.textContent=t[6];
  n.label.classList.toggle('selected',this.open&&this.selected===0);
  for(let i=0;i<10;i++){const check=n.rows[i];check.checked=!!m?.allowed?.[i];check.disabled=!m?.ready;check.nextSibling.textContent=m?.stations?.[i]?.name??'';check.parentElement.classList.toggle('selected',this.open&&this.selected===i+1);}
  n.empty.textContent=t[7];n.empty.hidden=!m?.ready||m.allowed.some(Boolean);
  n.status.textContent=this.error||(m?.persistence==='Failed'?t[8]:'');n.status.hidden=!n.status.textContent;
 }
}
