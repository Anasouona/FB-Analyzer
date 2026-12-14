// صفحة الإحصائيات: رسوم SVG مرسومة هون (بدون مكتبات ولا نت)
import {$, esc, icon} from './view.js';
import {t, label} from './i18n.js';

const n=x=>x.toLocaleString('en-US');
const KINDS=[['post','منشور','--s1'],['comment','كومنت','--s2'],['message','رسالة','--s3'],['reaction','تفاعل','--s4']];
const EMOJI={like:'👍',love:'❤️',haha:'😆',wow:'😮',sorry:'😢',sad:'😢',anger:'😡',angry:'😡',care:'🥰',support:'🥰'};

/** أرقام محاور "حلوة" (1، 2، 5 × 10^n) */
function ticks(max,count=4){if(max<=0)return[0];const raw=max/count,p=10**Math.floor(Math.log10(raw)),s=[1,2,5,10].map(x=>x*p).find(x=>x>=raw);
 const out=[];for(let v=0;v<=max+s*.001;v+=s)out.push(v);if(out.at(-1)<max)out.push(out.at(-1)+s);return out}

/** أعمدة عمودية (مكدّسة أو مفردة). rows=[{label, values:[...], tip}] */
function columns(rows,series,{height=230,labelEvery=1,width=1000}={}){
 const W=width,H=height,L=44,B=26,T=8,plotW=W-L-6,plotH=H-B-T;
 const max=Math.max(1,...rows.map(r=>r.values.reduce((a,b)=>a+b,0)));const tk=ticks(max),top=tk.at(-1);
 const y=v=>T+plotH-(v/top)*plotH,step=plotW/Math.max(rows.length,1),bw=Math.max(2,Math.min(38,step*.68));
 let g=tk.map(v=>`<line class="gridline" x1="${L}" x2="${W-6}" y1="${y(v)}" y2="${y(v)}"/><text x="${L-8}" y="${y(v)+4}" text-anchor="end">${n(v)}</text>`).join('');
 g+=`<line class="baseline" x1="${L}" x2="${W-6}" y1="${y(0)}" y2="${y(0)}"/>`;
 rows.forEach((r,i)=>{const x=L+i*step+(step-bw)/2;let acc=0;let segs='';
  r.values.forEach((v,j)=>{if(!v)return;const y1=y(acc+v),h=y(acc)-y1;acc+=v;
   segs+=`<rect class="mark" x="${x}" y="${y1}" width="${bw}" height="${Math.max(h-(acc<r.values.reduce((a,b)=>a+b,0)?2:0),1)}" rx="${Math.min(4,bw/3)}" fill="var(${series[j].color})"/>`});
  // منطقة hover أعرض من العمود
  g+=`<g class="grp" data-tip="${esc(r.tip)}">${segs}<rect x="${L+i*step}" y="${T}" width="${step}" height="${plotH}" fill="transparent"/></g>`;
  if(i%labelEvery===0)g+=`<text x="${x+bw/2}" y="${H-8}" text-anchor="middle">${esc(r.label)}</text>`});
 return `<svg viewBox="0 0 ${W} ${H}" direction="ltr" role="img">${g}</svg>`}

/** أشرطة أفقية: rows=[{name, values:[...], total}] */
function hbars(rows,series){const max=Math.max(1,...rows.map(r=>r.total));
 return rows.map(r=>`<div class="hbar" data-tip="${esc(`<b>${esc(r.name)}</b>`+r.values.map((v,j)=>`<div><span><i style="background:var(${series[j].color})"></i>${series[j].name}</span>${n(v)}</div>`).join(''))}">
  <span class="name" title="${esc(r.name)}">${esc(r.name)}</span>
  <span class="track">${r.values.map((v,j)=>v?`<span class="mark" style="width:${v/max*100}%;background:var(${series[j].color})"></span>`:'').join('')}</span>
  <span class="val">${n(r.total)}</span></div>`).join('')||`<p class="rules-hint">${t('iEmpty')}</p>`}

const legend=series=>series.length<2?'':`<div class="legend">${series.map(s=>`<span><i style="background:var(${s.color})"></i>${s.name}</span>`).join('')}</div>`;
const table=(head,rows)=>`<div class="tblwrap"><table><thead><tr>${head.map((h,i)=>`<th class="${i?'num':''}">${h}</th>`).join('')}</tr></thead><tbody>${rows.map(r=>`<tr>${r.map((c,i)=>`<td class="${i?'num':''}">${i?n(c):esc(c)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;

function card(id,title,chart,tbl,full=false){
 return `<section class="viz-card ${full?'full':''}" data-id="${id}"><div class="viz-head"><h3>${title}</h3><button class="tbl" data-alt="${t('iChart')}">${t('iTable')}</button></div>
  <div class="v-chart">${chart}</div><div class="v-table" hidden>${tbl}</div></section>`}

export function renderInsights(ins){
 const ms=ins.months,every=Math.ceil(ms.length/12);
 const ks=KINDS.filter(([k])=>ms.some(m=>m[k])).map(([k,ar,color])=>({k,name:label(ar),color}));
 const tipRow=(m,list)=>`<b>${m.m}</b>`+list.map(s=>`<div><span><i style="background:var(${s.color})"></i>${s.name}</span>${n(s.v)}</div>`).join('');

 const act=columns(ms.map(m=>({label:m.m,values:ks.map(s=>m[s.k]),tip:tipRow(m,ks.map(s=>({...s,v:m[s.k]})))})),ks,{labelEvery:every});
 const riskS=[{name:t('iWithRisk'),color:'--s8'}];
 const risky=columns(ms.map(m=>({label:m.m,values:[m.risky],tip:tipRow(m,[{...riskS[0],v:m.risky}])})),riskS,{height:230,width:480,labelEvery:Math.ceil(ms.length/6)});
 const hrs=[{name:t('iItems',{n:''}).trim(),color:'--s1'}];
 const hours=columns(ins.hours.map((v,h)=>({label:String(h).padStart(2,'0'),values:[v],tip:`<b>${String(h).padStart(2,'0')}:00</b><div><span></span>${n(v)}</div>`})),hrs,{height:230,width:480,labelEvery:3});
 const pS=[{name:t('iNoRisk'),color:'--s1'},{name:t('iWithRisk'),color:'--s8'}];
 const people=hbars(ins.people.map(([name,c,r])=>({name:label(name),values:[c-r,r],total:c})),pS);
 const cS=[{name:t('iItems',{n:''}).trim(),color:'--s8'}];
 const cats=hbars(ins.cats.map(([c,v])=>({name:label(c),values:[v],total:v})),cS);
 const rS=[{name:t('reacts'),color:'--s1'}];
 const reacts=hbars(ins.reactions.map(([r,v])=>({name:`${EMOJI[r.toLowerCase()]||''} ${r}`,values:[v],total:v})),rS);

 // مين بتتناقش معهم أكتر: كبسة على الاسم بتفتح كل شي معه بالمراجعة
 // الخصوصية: أنواع المعلومات الخاصة، والصور يلي فيها مكان أو IP
 const piiS=[{name:t('iItems',{n:''}).trim(),color:'--s4'}];
 const piiC=hbars((ins.pii||[]).map(([k,v])=>({name:t('pii.'+k),values:[v],total:v})),piiS);
 const pl=ins.places||[];
 const coord=p=>p.lat!=null?`${p.lat.toFixed(5)}, ${p.lon.toFixed(5)}`:'';
 // صور فيها GPS: كرت لكل صورة. صور فيها IP بس: سطر لكل عنوان IP (كم صورة، من وإلى)
 const gps=pl.filter(p=>p.lat!=null),ipMap=new Map();
 pl.filter(p=>p.ip).forEach(p=>{const e=ipMap.get(p.ip)||{ip:p.ip,n:0,first:p.date,last:p.date};e.n++;if(p.date<e.first)e.first=p.date;if(p.date>e.last)e.last=p.date;ipMap.set(p.ip,e)});
 const ips=[...ipMap.values()].sort((a,b)=>b.n-a.n);
 const gpsHtml=gps.length?`<div class="places">${gps.slice(0,60).map(p=>`<div class="place">${p.uri?`<img src="http://media.localhost/${encodeURIComponent(p.uri)}" loading="lazy" alt="">`:''}<div><b>${esc(p.date)}</b><span>${icon('pin','sm')}<bdi dir="ltr">${coord(p)}</bdi></span>${p.device?`<span>${esc(p.device)}</span>`:''}</div></div>`).join('')}</div>`:'';
 const ipHtml=ips.length?`<h4 class="places-sub">${t('iIps',{n:n(ips.length)})}</h4><div class="iplist">${ips.slice(0,12).map(e=>`<div class="iprow"><bdi dir="ltr">${esc(e.ip)}</bdi><span>${t('iPhotos',{n:n(e.n)})}</span><span>${esc(e.first.slice(0,10))} – ${esc(e.last.slice(0,10))}</span></div>`).join('')}</div>`:'';
 const places=pl.length?`<p class="rules-hint">${t('iPlacesHint')}</p>${gpsHtml}${ipHtml}`:`<p class="rules-hint">${t('iNoPlaces')}</p>`;
 const placesTbl=`<div class="tblwrap"><table><thead><tr><th>${t('cDate')}</th><th>${t('cPlace')}</th><th>${t('cIp')}</th><th>${t('cDevice')}</th></tr></thead><tbody>${pl.map(p=>`<tr><td>${esc(p.date)}</td><td dir="ltr">${coord(p)}</td><td dir="ltr">${esc(p.ip||'')}</td><td>${esc(p.device||'')}</td></tr>`).join('')}</tbody></table></div>`;
 const hmax=Math.max(1,...ins.heated.map(p=>p.risky));
 const heated=ins.heated.length?`<p class="rules-hint">${t('iHeatedHint')}</p><div class="heat">${ins.heated.map(p=>{const share=Math.round(p.risky/p.n*100);
  return `<button class="heat-row" data-who="${esc(p.name)}">
   <span class="name" title="${esc(p.name)}">${esc(label(p.name))}</span>
   <span class="track"><span class="mark hi" style="width:${p.high/hmax*100}%"></span><span class="mark md" style="width:${(p.risky-p.high)/hmax*100}%"></span></span>
   <span class="val">${n(p.risky)}</span>
   <span class="sub">${t('hShare',{p:share,n:n(p.n)})} · <bdi dir="ltr">${esc(p.last.slice(0,10))}</bdi></span></button>`}).join('')}</div>`:`<p class="rules-hint">${t('iEmpty')}</p>`;
 const heatTbl=table([t('hName'),t('hRisky'),t('hHigh'),t('hAll')],ins.heated.map(p=>[label(p.name),p.risky,p.high,p.n]));

 $('insights').innerHTML=`<div class="viz"><div class="viz-grid">
  ${card('heated',t('iHeated'),heated,heatTbl,true)}
  ${card('act',t('iActivity'),legend(ks)+act,table(['',...ks.map(s=>s.name)],ms.map(m=>[m.m,...ks.map(s=>m[s.k])])),true)}
  ${card('risky',t('iRisky'),risky,table(['',t('iWithRisk')],ms.map(m=>[m.m,m.risky])))}
  ${card('hours',t('iHours'),hours,table(['',t('iItems',{n:''}).trim()],ins.hours.map((v,h)=>[String(h).padStart(2,'0')+':00',v])))}
  ${card('people',t('iPeople'),legend(pS)+people,table(['',t('iNoRisk'),t('iWithRisk')],ins.people.map(([a,c,r])=>[label(a),c-r,r])),true)}
  ${card('places',t('iPlaces'),places,placesTbl,true)}
  ${card('pii',t('iPii'),piiC,table(['',''],(ins.pii||[]).map(([k,v])=>[t('pii.'+k),v])))}
  ${card('cats',t('iCats'),cats,table(['',''],ins.cats.map(([c,v])=>[label(c),v])))}
  ${ins.reactions.length?card('reacts',t('iReactions'),reacts,table(['',''],ins.reactions)):''}
 </div></div>`;
 // صورة مش موجودة بالـ ZIP: منشيلها ومنخلّي المعلومات
 $('insights').querySelectorAll('.place img').forEach(i=>i.onerror=()=>i.remove());
 wireTips()}

// تلميح واحد بيلحق الماوس، وزر "اعرض كجدول" لكل رسم
let tip;
function wireTips(){const root=$('insights');
 if(!tip){tip=document.createElement('div');tip.className='vtip';tip.hidden=true;document.body.append(tip)}
 root.onmousemove=e=>{const el=e.target.closest('[data-tip]');if(!el){tip.hidden=true;return}
  tip.innerHTML=el.dataset.tip;tip.hidden=false;
  const w=tip.offsetWidth,h=tip.offsetHeight;let x=e.clientX+14,y=e.clientY+14;
  if(x+w>innerWidth-8)x=e.clientX-w-14;if(y+h>innerHeight-8)y=e.clientY-h-14;tip.style.left=x+'px';tip.style.top=y+'px'};
 root.onmouseleave=()=>tip.hidden=true;
 root.onclick=e=>{const w=e.target.closest('[data-who]');if(w){tip.hidden=true;window.dispatchEvent(new CustomEvent('pick-who',{detail:w.dataset.who}));return}
  const b=e.target.closest('.tbl');if(!b)return;const c=b.closest('.viz-card');
  const ch=c.querySelector('.v-chart'),tb=c.querySelector('.v-table');ch.hidden=!ch.hidden;tb.hidden=!tb.hidden;
  const a=b.dataset.alt;b.dataset.alt=b.textContent;b.textContent=a}}

export function hideTip(){if(tip)tip.hidden=true}
