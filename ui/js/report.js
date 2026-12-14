// تقرير للطباعة أو الحفظ PDF: ملخص، كل سنة، أنواع التنبيهات، مين بتتناقش معهم، وأخطر العناصر.
// بينبنى من نفس أرقام المحرّك، وبينطبع بنافذة الطباعة تبع ويندوز (فيها "Microsoft Print to PDF").
import {api} from './api.js';
import {$, esc, toast} from './view.js';
import {t, label, getLang} from './i18n.js';

const n=x=>Number(x||0).toLocaleString('en-US');
const KINDS=[['post','منشور'],['comment','كومنت'],['message','رسالة'],['reaction','تفاعل']];
const TOP=25;

function years(months){const y=new Map();
 for(const m of months){const k=m.m.slice(0,4);const e=y.get(k)||{y:k,items:0,risky:0,del:0};
  e.items+=m.post+m.comment+m.message+m.reaction;e.risky+=m.risky;e.del+=m.del;y.set(k,e)}
 return [...y.values()].sort((a,b)=>a.y.localeCompare(b.y))}

const tbl=(head,rows,numFrom=1)=>`<table><thead><tr>${head.map((h,i)=>`<th class="${i>=numFrom?'num':''}">${h}</th>`).join('')}</tr></thead>
 <tbody>${rows.map(r=>`<tr>${r.map((c,i)=>`<td class="${i>=numFrom?'num':''}">${c}</td>`).join('')}</tr>`).join('')}</tbody></table>`;

export async function printReport(file){
 let ins,res;
 try{[ins,res]=await Promise.all([api.insights(),api.query({risk:'2',sort:'risk',clf:'',page:0})])}
 catch(e){toast(esc(e),'err');return}
 const s=res.stats,ms=ins.months;
 const kinds=KINDS.map(([k,ar])=>[label(ar),ms.reduce((a,m)=>a+m[k],0)]).filter(x=>x[1]);
 const period=ms.length?`<bdi dir="ltr">${ms[0].m} → ${ms.at(-1).m}</bdi>`:'—';
 const now=new Date(),pad=x=>String(x).padStart(2,'0');
 const made=`<bdi dir="ltr">${now.getFullYear()}-${pad(now.getMonth()+1)}-${pad(now.getDate())} ${pad(now.getHours())}:${pad(now.getMinutes())}</bdi>`;
 const box=(v,l,c='')=>`<div class="rp-num ${c}"><b>${n(v)}</b><span>${l}</span></div>`;
 const top=res.rows.slice(0,TOP);
 const rtl=getLang()==='ar';
 const html=`<div class="rp" dir="${rtl?'rtl':'ltr'}" lang="${getLang()}">
  <header class="rp-head"><div><h1>${t('rpTitle')}</h1><p>${esc(file||'')}</p></div>
   <dl><dt>${t('rpMade')}</dt><dd>${made}</dd><dt>${t('rpPeriod')}</dt><dd>${period}</dd></dl></header>

  <section><h2>${t('rpSummary')}</h2>
   <div class="rp-nums">${box(s.all,t('rpItems'))}${box(s.risk2,t('rpRisk2'),'warn')}${box(s.risk3,t('rpRisk3'),'bad')}
    ${box(s.del,t('del'))}${box(s.arc,t('arc'))}${box(s.keep,t('keep'))}${box(s.cleaned+s.done,t('rpCleaned'),'good')}${box(s.todo-s.cleaned,t('rpLeft'))}</div>
   ${tbl([t('rpKind'),t('rpCount')],kinds.map(([k,v])=>[esc(k),n(v)]))}
  </section>

  <section><h2>${t('rpYears')}</h2>
   ${tbl([t('rpYear'),t('rpItems'),t('rpRisk2'),t('rpMarked')],years(ms).map(y=>[y.y,n(y.items),n(y.risky),n(y.del)]))}
  </section>

  <section class="rp-two">
   <div><h2>${t('iCats')}</h2>${ins.cats.length?tbl(['',t('rpCount')],ins.cats.map(([c,v])=>[esc(label(c)),n(v)])):`<p>${t('iEmpty')}</p>`}</div>
   <div><h2>${t('iHeated')}</h2>${ins.heated.length?tbl([t('hName'),t('hRisky'),t('hHigh'),t('hAll')],ins.heated.slice(0,10).map(p=>[esc(label(p.name)),n(p.risky),n(p.high),n(p.n)])):`<p>${t('iEmpty')}</p>`}</div>
  </section>

  <section><h2>${t('rpTop',{n:top.length})}</h2>
   ${top.length?top.map((r,i)=>`<article class="rp-item">
    <div class="rp-meta"><b>${i+1}.</b> ${esc(label(r.kind))} · <bdi dir="ltr">${esc(r.date)}</bdi>${r.where?' · '+esc(label(r.where)):''}${r.mark?` · <i>${t(r.mark)}</i>`:''}</div>
    <div class="rp-alerts">${r.risk.map(c=>`<span>${esc(label(c[1]))}: ${esc(label(c[0]))} (${esc(label(c[2]))})</span>`).join('')}</div>
    <div class="rp-text" dir="auto">${esc(r.text.length>500?r.text.slice(0,500)+'…':r.text)}</div></article>`).join(''):`<p>${t('iEmpty')}</p>`}
  </section>
  <footer class="rp-foot">${t('rpFoot')}</footer></div>`;
 let el=$('report-print');if(!el){el=document.createElement('div');el.id='report-print';document.body.append(el)}
 el.innerHTML=html;document.body.classList.add('printing');
 const done=()=>{document.body.classList.remove('printing');el.innerHTML='';removeEventListener('afterprint',done)};
 addEventListener('afterprint',done);
 // لحظة ليترسم قبل نافذة الطباعة
 setTimeout(()=>{try{window.print()}catch(e){toast(esc(e),'err');done()}},120)}
