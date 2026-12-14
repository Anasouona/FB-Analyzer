// العرض: بيحوّل نتيجة المحرّك لـ HTML
import {t, label} from './i18n.js';
export const $=id=>document.getElementById(id);
const LV={'عالي':3,'متوسط':2,'منخفض':1};
export const HOT=new Set(['كلام حاد/شتائم','مزاج حزين/غاضب']);

// ===== أيقونات (SVG مدمجة، بدون نت) =====
const P={
 search:'<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
 file:'<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M10 12h4M10 16h4"/>',
 swap:'<path d="M7 16V4M3 8l4-4 4 4M17 8v12M21 16l-4 4-4-4"/>',
 x:'<path d="M18 6 6 18M6 6l12 12"/>',
 moon:'<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
 gear:'<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
 list:'<path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/>',
 chart:'<path d="M3 3v18h18"/><path d="M8 17V11M13 17V7M18 17v-4"/>',
 upload:'<path d="M12 21V9M7 14l5-5 5 5M4 3h16"/>',
 photo:'<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m21 16-5-5-9 9"/>',
 message:'<path d="M4 4h16v12H8l-4 4z"/>',
 heart:'<path d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z"/>',
 monitor:'<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
 sun:'<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
 layers:'<path d="m12 3 9 5-9 5-9-5z"/><path d="m3 13 9 5 9-5"/>',
 chev:'<path d="m6 9 6 6 6-6"/>',
 brain:'<path d="M3 5h18l-7 8v5l-4 2v-7z"/>',
 trash:'<path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3"/>',
 archive:'<rect x="3" y="4" width="18" height="5" rx="1"/><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4"/>',
 check:'<path d="m5 12 5 5L20 7"/>',
 eraser:'<path d="m7 21-4-4L14 6l6 6-9 9zM21 21H7"/>',
 download:'<path d="M12 3v12M7 10l5 5 5-5M4 21h16"/>',
 alert:'<path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17h.01"/>',
 shield:'<path d="M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6z"/><path d="M12 9v4M12 16h.01"/>',
 post:'<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9h10M7 13h6"/>',
 comment:'<path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.4A8 8 0 1 1 21 12z"/>',
 pin:'<path d="M12 21s-7-6.1-7-11a7 7 0 0 1 14 0c0 4.9-7 11-7 11z"/><circle cx="12" cy="10" r="2.5"/>',
 link:'<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
 sparkle:'<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
 ok:'<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>',
 undo:'<path d="M9 14 4 9l5-5"/><path d="M4 9h11a5 5 0 0 1 0 10h-3"/>',
 inbox:'<path d="M3 13h5l2 3h4l2-3h5"/><path d="M5 5h14l2 8v6H3v-6z"/>',
 lock:'<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4M12 15v2"/>',
 broom:'<path d="M19 3 11 11M8.5 10.5l5 5M4 21c0-5 2-9 4.5-10.5l5 5C12 18 8 20 4 21zM8 17l-2 2"/>',
 print:'<path d="M7 9V3h10v6M7 17H4v-7a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v7h-3"/><rect x="7" y="14" width="10" height="7"/>',
 user:'<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
 copy:'<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1"/>',
 next:'<path d="m15 18-6-6 6-6"/>',prev:'<path d="m9 18 6-6-6-6"/>',
};
export const icon=(n,cls='')=>`<span class="ico ${cls}"><svg viewBox="0 0 24 24">${P[n]||''}</svg></span>`;
/** بيعبّي أي عنصر فيه data-i بالأيقونة المناسبة */
export function hydrateIcons(root=document){root.querySelectorAll('[data-i]').forEach(e=>{e.innerHTML=`<svg viewBox="0 0 24 24">${P[e.dataset.i]||''}</svg>`})}

export function esc(s){return String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]))}
// التظليل بيتجاهل التشكيل والهمزات متل البحث بالمحرّك (اسرائيل بتلاقي إسرائيل)
const AR_EQ={'ا':'[اأإآٱ]','ه':'[هة]','ي':'[يىئ]','و':'[وؤ]'};
const normQ=q=>q.toLowerCase().replace(/[\u064B-\u065F\u0670\u0640]/g,'').replace(/[أإآٱ]/g,'ا').replace(/ة/g,'ه').replace(/[ىئ]/g,'ي').replace(/ؤ/g,'و');
function hl(s,q){s=esc(s);if(!q)return s;
 const pat=[...normQ(q)].map(c=>AR_EQ[c]||esc(c).replace(/[.*+?^${}()|[\]\\]/g,'\\$&')).join('[\\u064B-\\u065F\\u0670\\u0640]*');
 try{return s.replace(new RegExp(pat,'gi'),m=>`<mark>${m}</mark>`)}catch(e){return s}}
function pcol(p){return p>=.9?'var(--del)':p>=.75?'var(--del)':p>=.5?'var(--arc)':p>=.25?'var(--muted)':'var(--keep)'}
const n=x=>x.toLocaleString('en-US');

// ===== الحالات الفاضية =====
export function message(kind,title,body='',action=''){
 const big=kind==='load'?'<div class="spin"></div>':`<div class="big">${icon(kind)}</div>`;
 $('list').innerHTML=`<div class="empty-state">${big}<h2>${title}</h2><p>${body}</p>${action}</div>`;
 $('pager').innerHTML='';}
export function skeleton(){$('list').innerHTML='<div class="skel"></div>'.repeat(3)}

// ===== الكرت =====
const KIND_ICON={'منشور':'post','كومنت':'comment','رسالة':'message','تفاعل':'heart'};
const EMOJI={like:'👍',love:'❤️',haha:'😆',wow:'😮',sorry:'😢',sad:'😢',anger:'😡',angry:'😡',care:'🥰',support:'🥰'};
const VIDEO=/\.(mp4|mov|m4v|webm)$/i,AUDIO=/\.(mp3|m4a|aac)$/i;
/** الصور من جوّا ملف الـ ZIP (عن طريق المحرّك). إذا مش موجودة بيطلع مكانها تنبيه */
const mediaUrl=u=>'http://media.localhost/'+encodeURIComponent(u);
function mediaTag(u){const s=mediaUrl(u);
 return VIDEO.test(u)?`<video src="${s}" controls preload="metadata"></video>`:AUDIO.test(u)?`<audio src="${s}" controls></audio>`:`<img src="${s}" loading="lazy" alt="">`}
export function missingMedia(el){const d=document.createElement('div');d.className='missing';d.innerHTML=icon('photo')+t('mediaMissing');el.replaceWith(d)}
const whyText=([k,v])=>k==='at'?t('wAt',{v:label(v)}):k==='tag'?t('wTag',{v:label(v)}):k==='risk'?'⚠ '+label(v):k==='kind'?label(v):k==='flag'?t(v==='empty'?'wEmpty':'wShout'):`"${v}"`;
/** أول رابط فيسبوك بالعنصر (https وعلى facebook.com)، أو '' */
export const fbLink=r=>(r.link||'').split(' ').find(u=>/^https:\/\/([a-z0-9-]+\.)*facebook\.com([\/?#]|$)/i.test(u))||'';
function card(r,q,ready){const mk=r.mark||'';const pct=Math.round(r.p*100);
 const head=`<div class="c-head">
  <span class="kind">${icon(KIND_ICON[r.kind]||'comment')}${label(r.kind)}</span>
  ${r.gone?`<span class="gone-badge">${icon('check')}${t('goneBadge')}</span>`:''}
  <span>${r.date}</span>
  ${r.where?`<span class="dot"></span><button class="where" data-who="${esc(r.where)}" title="${t('whoClick')}">${icon('pin')}${hl(label(r.where),q)}</button>`:''}
  ${ready?`<span class="score" title="${t('aiScore')}"><span class="ring" style="--p:${pct};--c:${pcol(r.p)}"></span>${pct}%</span>`:''}
 </div>`;
 const action=r.action?`<div class="c-action">${esc(r.action)}</div>`:'';
 const tags=r.tags.length?`<div class="c-tags">${r.tags.map(x=>`<span class="tag ${HOT.has(x)?'hot':''}">${label(x)}</span>`).join('')}</div>`:'';
 const cl=r.cl!=='K'?`<div class="note cl-${r.cl}">${icon('brain')}<div><b>${t(r.cl==='D'?'logicDel':'logicArc')}</b><span class="sep"></span><span dir="rtl">${esc(r.clw)}</span></div></div>`:'';
 const risk=r.risk.length?`<div class="risks">${r.risk.map(c=>`<span class="risk"><span class="lv lv${LV[c[1]]}">${label(c[1])}</span>${label(c[0])} <i>(${esc(label(c[2]))})</i><button class="fa" data-fa="${esc(c[0])}" data-hits="${esc(c[2])}" title="${t('faTitle')}" aria-label="${t('faTitle')}">${icon('x','sm')}</button></span>`).join('')}</div>`:'';
 // معلومات خاصة بالنص (مخفية جزئياً)، ومعلومات الصور (مكان، IP، جهاز) بسطر لحالها
 const piiText=(r.pii||[]).filter(([k])=>k!=='location'&&k!=='ip');
 const pii=piiText.length?`<div class="pii">${icon('lock','sm')}<span class="pii-t">${t('piiFound')}</span>${piiText.map(([k,v])=>`<span class="pv"><b>${t('pii.'+k)}</b><bdi dir="ltr">${esc(v)}</bdi></span>`).join('')}</div>`:'';
 const geo=(r.geo||[]).filter(g=>g.lat!=null||g.ip).slice(0,3).map(g=>`<div class="geo">${icon('pin','sm')}<span class="pii-t">${t('photoMeta')}</span>${g.lat!=null?`<span class="pv"><b>${t('pii.location')}</b><bdi dir="ltr">${g.lat.toFixed(5)}, ${g.lon.toFixed(5)}</bdi></span>`:''}${g.ip?`<span class="pv"><b>${t('pii.ip')}</b><bdi dir="ltr">${esc(g.ip)}</bdi></span>`:''}${g.device?`<span class="pv"><b>${t('cDevice')}</b><bdi dir="ltr">${esc(g.device)}</bdi></span>`:''}</div>`).join('');
 const long=r.text.length>350;
 const reaction=r.note?`<div class="reaction"><span class="emo">${EMOJI[r.note.toLowerCase()]||'👍'}</span>${esc(r.note)}</div>`:'';
 const media=r.media?.length?`<div class="media">${r.media.slice(0,6).map(mediaTag).join('')}</div>`:'';
 const txt=r.kind==='تفاعل'&&!r.text.trim()?'':r.text.trim()?`<div class="txt ${long?'clamp':''}" dir="auto">${hl(r.text,q)}</div>${long?`<button class="more">${t('more')}</button>`:''}`:`<div class="txt empty">${t('noText')}</div>`;
 // رابط فيسبوك (للتفاعلات وغيرها): زر بيفتحه بالمتصفح. غير هيك (رابط شاركته جوّا منشور): نسخ بس
 const fb=fbLink(r);
 const ext=r.link.split(' ').filter(u=>u&&u!==fb)[0]||'';
 const link=(fb?`<div class="open-row"><button class="open-fb" data-url="${esc(fb)}">${icon('link','sm')}${t('openFb')}</button><a class="link" href="${esc(fb)}" title="${t('linkTitle')}"><span>${esc(fb.slice(0,80))}</span></a></div>`:'')
  +(ext?`<a class="link" href="${esc(ext)}" title="${t('linkShared')}">${icon('link')}<span>${esc(ext.slice(0,90))}</span></a>`:'');
 const why=r.why.length?`<div class="why">${icon('sparkle')}${t('why')} ${r.why.map(w=>`<span class="w">${esc(whyText(w))}</span>`).join('')}</div>`:'';
 const btn=(v,c,i,k)=>`<button class="dec ${c} ${mk===v?'on':''}" data-v="${v}">${icon(i,'sm')}${t(v)}<kbd>${k}</kbd></button>`;
 return `<article class="card ${mk} ${r.gone?'gone':''}" data-id="${esc(r.uid)}" data-mark="${mk}">${head}${action}${tags}${cl}${risk}${pii}${reaction}${txt}${media}${geo}${link}${why}
  <div class="acts">${btn('del','d','trash','D')}${btn('arc','a','archive','A')}${btn('keep','g','check','K')}</div></article>`}

/** دفتر الجرد: رقم كبير لقديش راجعت، وشريط سميك بألوان القرارات، وتحته كل عدد جنب لونه */
function stats(res){const s=res.stats,done=s.del+s.arc+s.keep;
 // أي قرار بيبيّن بالشريط حتى لو صغير كتير بالنسبة للمجموع
 const w=x=>!s.all||!x?0:Math.max(.4,x/s.all*100).toFixed(2);
 const pct=s.all?done/s.all*100:0,pf=pct>0&&pct<10?pct.toFixed(1):Math.round(pct);
 const lg=(c,num,l)=>`<span class="lg ${c}"><i></i><b>${n(num)}</b>${l}</span>`;
 return `<div class="ledger-top"><div><div class="ledger-title">${t('pTitle')}</div>
   <div class="ledger-num"><b>${n(done)}</b><span>${t('pOf',{all:n(s.all)})}</span><em><bdi dir="ltr">${pf}%</bdi></em></div></div>
   ${s.cl_d||s.cl_a?`<div class="ledger-sugg">${icon('brain','sm')}<span>${t('logicSays',{d:n(s.cl_d),a:n(s.cl_a)})}</span></div>`:''}</div>
  <div class="bar">${[['del',s.del],['arc',s.arc],['keep',s.keep]].filter(([,x])=>x).map(([c,x])=>`<span class="b-${c}" style="width:${w(x)}%"></span>`).join('')}</div>
  <div class="ledger-legend">${lg('del',s.del,t('sDel'))}${lg('arc',s.arc,t('sArc'))}${lg('keep',s.keep,t('sKeep'))}<span class="lg pii">${icon('lock','sm')}<b>${n(s.pii||0)}</b>${t('sPii')}</span><span class="lg viol">${icon('shield','sm')}<b>${n(s.risk2)}</b>${t('sViol',{n:n(s.risk3)})}</span></div>
  ${s.compared?`<div class="exec">${icon('ok','sm')}<span>${t('exec',{done:n(s.done),todo:n(s.todo)})}</span></div>`:`<div class="exec hint-only">${icon('swap','sm')}<span>${t('execHint')}</span></div>`}`}

function aiBox(ai){return icon('sparkle')+`<div>${ai.ready?t('aiReady',{pos:n(ai.pos),neg:n(ai.neg),hi:n(ai.hi)}):t('aiLearning',{pos:ai.pos,neg:ai.neg})}</div>`}

/** بيرسم صفحة كاملة: الإحصائيات، المساعد، الكروت، والتنقّل */
export function draw(res,q){
 $('stats').innerHTML=stats(res);
 // فلتر منطق Anas بيبيّن بس إذا في اقتراحات (ملف decisions.json)
 const cg=$('clf')?.closest('.fgroup');if(cg)cg.hidden=!(res.stats.cl_d||res.stats.cl_a);
 $('aibox').innerHTML=aiBox(res.ai);
 $('count').innerHTML=t('results',{n:n(res.total)});
 $('list').innerHTML=res.rows.map(r=>card(r,q,res.ai.ready)).join('')||`<div class="empty-state"><div class="big">${icon('inbox')}</div><h2>${t('noResults')}</h2><p>${t('noResultsHint')}</p></div>`;
 $('pager').innerHTML=res.pages>1?`<button ${res.page?'':'disabled'} id="prev">${icon('prev','sm')}${t('prev')}</button><span>${t('page',{p:res.page+1,n:res.pages})}</span><button ${res.page<res.pages-1?'':'disabled'} id="next">${t('next')}${icon('next','sm')}</button>`:''}

// ===== رسائل قصيرة ونافذة تأكيد =====
/** act = {label, fn}: زر جوّا الرسالة (متل "تراجع")، والرسالة بتطوّل شوي لحتى تلحق تكبسه */
export function toast(text,kind='ok',act){const el=document.createElement('div');el.className='toast '+kind;
 el.innerHTML=icon(kind==='err'?'alert':kind==='undo'?'undo':'ok')+`<span>${text}</span>`;
 if(act){const b=document.createElement('button');b.className='t-act';b.textContent=act.label;b.onclick=()=>{el.remove();act.fn()};el.append(b)}
 $('toasts').append(el);setTimeout(()=>el.remove(),act?6000:2600)}

export function confirmBox(html){return new Promise(res=>{const m=$('modal');$('modalText').innerHTML=html;m.hidden=false;$('modalYes').focus();
 const done=v=>{m.hidden=true;document.removeEventListener('keydown',key,true);res(v)};
 const key=e=>{if(e.key==='Escape'){e.stopPropagation();done(false)}};
 document.addEventListener('keydown',key,true);
 $('modalYes').onclick=()=>done(true);$('modalNo').onclick=()=>done(false);m.onclick=e=>{if(e.target===m)done(false)}})}

/** نسخ الرابط بدل فتحه (البرنامج ما بيفتح النت) */
export function copyLink(a){navigator.clipboard.writeText(a.href).then(()=>toast(t('copied')))}

export function toggleMore(btn){const x=btn.previousElementSibling;x.classList.toggle('clamp');btn.textContent=t(x.classList.contains('clamp')?'more':'less')}