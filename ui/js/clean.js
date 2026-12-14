// وضع التنظيف: عنصر وحدة بوحدة (الأخطر أول) لتحذفه فعلاً من فيسبوك، وعدّاد ووقت تقريبي.
// البرنامج ما بيفتح النت: بينسخ الرابط أو النص، وإنت بتفتحه بالمتصفح وبتحذف، وبترجع بتكبس "خلصت".
import {api} from './api.js';
import {$, esc, icon, toast, fbLink} from './view.js';
import {t, label} from './i18n.js';

const LV={'عالي':3,'متوسط':2,'منخفض':1};
const ACTIVITY='https://www.facebook.com/me/allactivity';
const n=x=>x.toLocaleString('en-US');

let queue=[],total=0,stats=null,history=[],times=[],shownAt=0,busy=false,active=false;

/** بيجيب الدور من المحرّك (المعلّم للحذف/الأرشيف، لسا موجود، وما خلصته) */
async function load(){
 const res=await api.query({progress:'queue',sort:'risk',clf:'',page:0});
 queue=res.rows;total=res.total;stats=res.stats}

export async function openClean(){active=true;
 $('clean').innerHTML='<div class="skel"></div>';
 try{await load()}catch(e){$('clean').innerHTML=`<div class="empty-state"><div class="big">${icon('alert')}</div><h2>${t('error')}</h2><p>${esc(e)}</p></div>`;return}
 draw()}
export function closeClean(){active=false}

// متوسط وقت العنصر (من آخر 20 عنصر بهالجلسة)؛ بالبداية 30 ثانية
function eta(){const s=times.length?times.slice(-20).sort((a,b)=>a-b)[Math.floor(Math.min(times.length,20)/2)]:30;
 const min=Math.round(total*s/60);return min<1?t('clLessMin'):min<90?t('clMins',{n:n(min)}):t('clHours',{n:(min/60).toFixed(1)})}

function draw(){
 const done=(stats?.cleaned||0)+(stats?.done||0),all=done+total;
 const pct=all?Math.round(done/all*100):100;
 const head=`<div class="cl-head">
  <div class="cl-big"><b>${n(total)}</b><span>${t('clLeft')}</span></div>
  <div class="cl-meta"><span>${icon('check','sm')}${t('clDoneAll',{n:n(done),all:n(all)})}</span><span>${icon('sparkle','sm')}${t('clEta',{t:eta()})}</span>${history.length?`<span>${icon('ok','sm')}${t('clSession',{n:n(history.length)})}</span>`:''}</div>
  <div class="cl-bar"><i style="width:${pct}%"></i></div></div>`;
 const r=queue[0];
 if(!r){$('clean').innerHTML=`<div class="cl">${head}<div class="empty-state"><div class="big">${icon('ok')}</div><h2>${t(all?'clEmpty':'clNone')}</h2><p>${t(all?'clEmptyBody':'clNoneBody')}</p>${history.length?`<button class="btn" id="clBack">${icon('undo','sm')}${t('clBack')}</button>`:''}</div></div>`;return}
 const arc=r.mark==='arc';
 const risk=r.risk.length?`<div class="risks">${r.risk.map(c=>`<span class="risk"><span class="lv lv${LV[c[1]]||1}">${label(c[1])}</span>${label(c[0])} <i>(${esc(label(c[2]))})</i></span>`).join('')}</div>`:'';
 // بس رابط فيسبوك بيوصل للعنصر؛ رابط مقال شاركته جوّا منشور مش هو
 const link=fbLink(r);
 const steps=link
  ?`<ol class="cl-steps"><li>${t('clStep1')}</li><li>${t(arc?'clStep2a':'clStep2')}</li><li>${t('clStep3')}</li></ol>`
  :`<ol class="cl-steps"><li>${t('clNoLink1')}</li><li>${t('clNoLink2',{d:`<bdi dir="ltr">${esc(r.date.slice(0,10))}</bdi>`})}</li><li>${t(arc?'clStep2a':'clStep2')}</li><li>${t('clStep3')}</li></ol>`;
 $('clean').innerHTML=`<div class="cl">${head}
  <article class="cl-card ${arc?'arc':'del'}">
   <div class="c-head"><span class="kind">${label(r.kind)}</span><span class="pill ${arc?'':'custom'}">${t(arc?'arc':'del')}</span><span><bdi dir="ltr">${esc(r.date)}</bdi></span>${r.where?`<span class="dot"></span><span class="where">${icon('pin')}${esc(label(r.where))}</span>`:''}</div>
   ${r.action?`<div class="c-action">${esc(r.action)}</div>`:''}
   ${risk}
   <div class="txt cl-txt" dir="auto">${r.text.trim()?esc(r.text):`<span class="muted">${t('noText')}</span>`}</div>
   ${steps}
   <div class="cl-copy">
    ${link?`<button class="btn pri-soft" id="clOpen">${icon('link','sm')}${t('openFb')}<kbd>O</kbd></button><button class="btn" id="clLink">${icon('copy','sm')}${t('clCopyLink')}<kbd>C</kbd></button>`
     :`<button class="btn pri-soft" id="clOpenAct">${icon('link','sm')}${t('clOpenActivity')}<kbd>O</kbd></button><button class="btn" id="clAct">${icon('copy','sm')}${t('clCopyActivity')}<kbd>C</kbd></button>`}
    ${r.text.trim()?`<button class="btn" id="clText">${icon('copy','sm')}${t('clCopyText')}<kbd>T</kbd></button>`:''}
   </div>
  </article>
  <div class="cl-acts">
   <button class="btn" id="clBack" ${history.length?'':'disabled'}>${icon('undo','sm')}${t('clBack')}<kbd>⌫</kbd></button>
   <button class="btn" id="clSkip">${t('clSkip')}<kbd>S</kbd></button>
   <button class="btn pri" id="clDone">${icon('check','sm')}${t(arc?'clDoneArc':'clDone')}<kbd>Enter</kbd></button>
  </div>
  <p class="cl-note">${t('clNote')}</p></div>`;
 shownAt=performance.now()}

const open=u=>api.openUrl(u).then(()=>toast(t('opened'))).catch(e=>toast(esc(e),'err'));
const copy=(s,msg)=>navigator.clipboard.writeText(s).then(()=>toast(msg)).catch(e=>toast(esc(e),'err'));

async function done(){const r=queue[0];if(!r||busy)return;busy=true;
 try{await api.setCleaned([r.uid],true);
  const s=(performance.now()-shownAt)/1000;if(s>2&&s<600)times.push(s);
  history.push(r);queue.shift();total--;if(stats)stats.cleaned++;
  if(queue.length<5&&total>queue.length)await load();
  draw()}catch(e){toast(esc(e),'err')}finally{busy=false}}

async function back(){const r=history.pop();if(!r||busy)return;busy=true;
 try{await api.setCleaned([r.uid],false);queue.unshift(r);total++;if(stats)stats.cleaned--;draw();toast(t('undone'),'undo')}
 catch(e){history.push(r);toast(esc(e),'err')}finally{busy=false}}

// تخطّي: بيروح لآخر الدور (بهالجلسة بس)
function skip(){if(queue.length<2)return;queue.push(queue.shift());draw()}

function act(id){const r=queue[0];
 if(id==='clDone')done();else if(id==='clBack')back();else if(id==='clSkip')skip();
 else if(id==='clLink'&&r)copy(fbLink(r),t('clCopiedLink'));
 else if(id==='clOpen'&&r)open(fbLink(r));
 else if(id==='clOpenAct')open(ACTIVITY);
 else if(id==='clAct')copy(ACTIVITY,t('clCopiedLink'));
 else if(id==='clText'&&r)copy(r.text.trim().slice(0,120),t('clCopiedText'))}

export function wireClean(){
 $('clean').onclick=e=>{const b=e.target.closest('button[id]');if(b&&!b.disabled)act(b.id)};
 document.addEventListener('keydown',e=>{
  if(!active||e.ctrlKey||e.altKey||e.metaKey||/^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName))return;
  if(!$('modal').hidden||!$('rulesModal').hidden)return;
  const k={Enter:'clDone',Backspace:'clBack',KeyS:'clSkip',KeyT:'clText'}[e.key==='Enter'||e.key==='Backspace'?e.key:e.code];
  const c=e.code==='KeyC'?($('clLink')?'clLink':'clAct'):e.code==='KeyO'?($('clOpen')?'clOpen':'clOpenAct'):null;
  const id=k||c;if(!id||!$(id))return;e.preventDefault();act(id)})}
