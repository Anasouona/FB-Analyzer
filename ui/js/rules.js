// نافذة تعديل القواعد: المواضيع (اسم + كلمات) وقوائم كلمات المخالفات
import {api} from './api.js';
import {$, esc, icon, toast, confirmBox} from './view.js';
import {t, label} from './i18n.js';
import {drawSecurity} from './lock.js';

let rules=null,tab='topics',wl='base';

// لغات كلمات المخالفات: الأساسي (عربي) + rules.risk.langs (لهجات، عربيزي، إنكليزي، ألماني...)
const langKeys=()=>['base',...Object.keys(rules.risk.langs||{})];
const langName=k=>{const s=t('wl.'+k);return s!=='wl.'+k?s:k.replace(/^\d+_/,'')};
const langWords=k=>k==='base'?rules.risk.words:((rules.risk.langs[k].words??={}));
const rtlLang=k=>k==='base'||/ar_/.test(k);
// فئات الكلمات بالترتيب الأصلي، ولو اللغة ما فيها كلمات بفئة منعرض الفئة فاضية
const wordCats=()=>Object.keys(rules.risk.words);

// السياق: إعدادات أرقام + كلمات مستثناة + تعابير متقدمة
const CTX_NUM=['near_you','short_reply'];
const CTX_RE=['negation','self_ref','quote','not_person_after','laugh'];
function drawWords(){
 const keys=langKeys();if(!keys.includes(wl))wl='base';
 const words=langWords(wl),dir=rtlLang(wl)?'rtl':'ltr';
 const cats=[...new Set([...wordCats(),...Object.keys(words)])];
 return `<div class="seg wl-tabs" id="wlTabs">${keys.map(k=>`<button data-wl="${esc(k)}" class="${k===wl?'on':''}">${esc(langName(k))}</button>`).join('')}</div>
  <p class="rules-hint">${t('rWordsHint')}${wl!=='base'?' '+t('rLangHint'):''}</p>
  <div class="words-grid">${cats.map(k=>`<div class="word-box"><label>${t('w.'+k)}</label><textarea data-k="${esc(k)}" dir="${dir}">${esc((words[k]||[]).join('\n'))}</textarea></div>`).join('')}</div>`}

function drawContext(){
 const c=rules.risk.context??={};
 const ex=rules.risk.except||[];
 return `<p class="rules-hint">${t('cHint')}</p>
  <div class="fa-box" id="faBox"></div>
  <div class="ctx-nums">${CTX_NUM.map(k=>`<label class="ctx-num"><span>${t('c.'+k)}</span><input type="number" min="0" max="500" data-c="${k}" value="${esc(c[k]??0)}"><small>${t('c.'+k+'.h')}</small></label>`).join('')}</div>
  <div class="words-grid">
   <div class="word-box"><label>${t('c.except')}</label><textarea data-x="except" dir="rtl">${esc(ex.join('\n'))}</textarea><small class="ctx-help">${t('c.except.h')}</small></div>
  </div>
  <h4 class="ctx-adv">${t('cAdvanced')}</h4>
  <div class="ctx-res">${CTX_RE.map(k=>`<div class="word-box"><label>${t('c.'+k)}</label><small class="ctx-help">${t('c.'+k+'.h')}</small><textarea class="ctx-re" data-c="${k}" dir="ltr" spellcheck="false">${esc(c[k]||'')}</textarea></div>`).join('')}</div>`}

// ملاحظات زر "إنذار غلط": بتتطبّق فوراً (مش مع "حفظ")
async function drawFeedback(r){
 const box=$('faBox');if(!box)return;
 try{r??=await api.riskFeedback({action:'get'})}catch(e){box.innerHTML='';return}
 if(!$('faBox'))return;
 box.innerHTML=`<label>${t('faMine')}</label><small class="ctx-help">${t('faMineH')}</small>
  <div class="fa-words">${r.words.map(w=>`<span class="fa-chip"><bdi>${esc(w)}</bdi><button data-unexcept="${esc(w)}" title="${t('rDelete')}">${icon('x','sm')}</button></span>`).join('')||`<span class="muted">${t('faNone')}</span>`}</div>
  <div class="fa-dis"><span>${t('faDismissed',{n:r.dismissed})}</span>${r.dismissed?`<button class="btn" id="faReset">${icon('undo','sm')}${t('faReset')}</button>`:''}</div>`}
// القائمة ورا النافذة بتتحدّث لما تتسكّر (main.js بيسمع 'risk-feedback')
let fbDirty=false;
const feedback=args=>api.riskFeedback(args).then(r=>{fbDirty=true;drawFeedback(r);toast(t('faSaved'))}).catch(e=>toast(esc(e),'err'));

export async function openRules(start='topics'){
 let info;try{info=await api.getRules()}catch(e){toast(esc(e),'err');return}
 rules=JSON.parse(info.json);tab=typeof start==='string'?start:'topics';
 $('rulesState').textContent=t(info.custom?'rCustom':'rDefault');$('rulesState').className='pill '+(info.custom?'custom':'');
 $('rulesErr').hidden=true;$('rulesModal').hidden=false;draw()}

function draw(){
 $('rulesTabs').querySelectorAll('button').forEach(b=>b.classList.toggle('on',b.dataset.v===tab));
 $('rulesActs').hidden=tab==='backups'||tab==='about'||tab==='security';
 if(tab==='security'){drawSecurity();return}
 if(tab==='backups'){drawBackups();return}
 if(tab==='about'){drawAbout();return}
 $('rulesBody').innerHTML=tab==='topics'
  ?rules.tags.categories.map(c=>row(c.name,c.pattern)).join('')+`<button class="add-row" id="ruleAdd">${icon('x','sm')}${t('rAdd')}</button>`
  :tab==='context'?drawContext():drawWords();
 if(tab==='context')drawFeedback();
 const add=$('ruleAdd');if(add)add.querySelector('.ico').style.transform='rotate(45deg)'}

const row=(name,pattern)=>`<div class="rule-row"><input class="r-name" value="${esc(name)}" placeholder="${t('rName')}" title="${esc(label(name))}">
 <textarea class="r-pat" dir="rtl" placeholder="${t('rPattern')}">${esc(pattern)}</textarea>
 <button class="icon-btn r-del" title="${t('rDelete')}">${icon('trash','sm')}</button></div>`;

// ===== عن البرنامج والمطوّر =====
const SITE='https://www.anasaounalsoud.eu/';
function drawAbout(){
 const ver=document.getElementById('ver')?.textContent||'';
 $('rulesBody').innerHTML=`<div class="about">
  <section class="profile">
   <img class="profile-photo" src="img/developer.jpg" alt="Anas Aoun Alsoud">
   <div class="profile-id">
    <div class="profile-role">${t('devRole')}</div>
    <h3 class="profile-name">Anas Aoun Alsoud</h3>
    <a class="dev-site" href="${SITE}" title="${t('siteCopy')}">${icon('link','sm')}<span>www.anasaounalsoud.eu</span></a>
   </div>
  </section>
  <p class="profile-bio">${t('devBio')}</p>
  <ul class="facts">
   <li>${icon('shield','sm')}<span>${t('fact1')}</span></li>
   <li>${icon('archive','sm')}<span>${t('fact2')}</span></li>
   <li>${icon('message','sm')}<span>${t('fact3')}</span></li>
  </ul>
  <div class="about-app"><span>${t('app')}</span><span class="tb-ver">${esc(ver)}</span></div>
 </div>`}

/** بيجمع يلي بالشاشة جوّا rules (قبل تبديل التبويب أو الحفظ) */
function collect(){
 if(tab==='backups'||tab==='about'||tab==='security')return;
 if(tab==='topics')rules.tags.categories=[...$('rulesBody').querySelectorAll('.rule-row')]
  .map(r=>({name:r.querySelector('.r-name').value.trim(),pattern:r.querySelector('.r-pat').value.trim()})).filter(c=>c.name&&c.pattern);
 else if(tab==='context'){const c=rules.risk.context??={};
  $('rulesBody').querySelectorAll('input[data-c]').forEach(i=>c[i.dataset.c]=Math.max(0,parseInt(i.value,10)||0));
  $('rulesBody').querySelectorAll('textarea[data-c]').forEach(a=>{const v=a.value.trim();if(v)c[a.dataset.c]=v;else delete c[a.dataset.c]});
  const x=$('rulesBody').querySelector('textarea[data-x="except"]');if(x)rules.risk.except=lines(x.value)}
 else{const words=langWords(wl);
  $('rulesBody').querySelectorAll('textarea[data-k]').forEach(a=>{const v=lines(a.value);
   // ما منضيف فئات فاضية للغات (بيضل الملف نضيف)
   if(v.length||wl==='base'||a.dataset.k in words)words[a.dataset.k]=v})}}
const lines=s=>s.split('\n').map(x=>x.trim()).filter(Boolean);

// ===== النسخ الاحتياطية =====
const pad=x=>String(x).padStart(2,'0');
// التاريخ دايماً من اليسار لليمين حتى جوّا نص عربي
export const when=at=>{const d=new Date(at*1000);return `<bdi dir="ltr">${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}</bdi>`};
const KIND={daily:'bDaily',auto:'bAuto',manual:'bManual'};
async function drawBackups(){
 $('rulesBody').innerHTML=`<p class="rules-hint">${t('bHint')}</p><div class="skel" style="height:60px"></div>`;
 let list;try{list=await api.listBackups()}catch(e){$('rulesBody').innerHTML=`<p class="rules-err">${esc(e)}</p>`;return}
 if(tab!=='backups')return;
 $('rulesBody').innerHTML=`<p class="rules-hint">${t('bHint')}</p><button class="add-row" id="bNow">${icon('download','sm')}${t('bNow')}</button>
  <div class="backups">${list.map(b=>`<div class="backup-row"><div><b>${when(b.at)}</b><span class="pill ${b.kind==='auto'?'':'custom'}">${t(KIND[b.kind])}</span></div>
   <span class="muted">${t('bMarks',{n:b.marks.toLocaleString('en-US')})}</span><button class="btn" data-restore="${esc(b.name)}" data-at="${b.at}" data-n="${b.marks}">${icon('undo','sm')}${t('bRestore')}</button></div>`).join('')||`<p class="rules-hint">${t('bNone')}</p>`}</div>`}

export async function restoreFrom(name,at,n){
 if(!await confirmBox(t('bConfirm',{d:when(at),n:Number(n).toLocaleString('en-US')})))return false;
 try{const k=await api.restoreBackup(name);toast(t('bRestored',{n:k}));setTimeout(()=>location.reload(),500);return true}catch(e){toast(esc(e),'err');return false}}

export function wireRules(){
 $('rulesClose').onclick=()=>{$('rulesModal').hidden=true;if(fbDirty){fbDirty=false;window.dispatchEvent(new Event('risk-feedback'))}};
 $('rulesTabs').onclick=e=>{const b=e.target.closest('button');if(!b||b.dataset.v===tab)return;collect();tab=b.dataset.v;draw()};
 $('rulesBody').onclick=e=>{
  const w=e.target.closest('[data-wl]');if(w){if(w.dataset.wl!==wl){collect();wl=w.dataset.wl;draw()}return}
  const site=e.target.closest('.dev-site');if(site){e.preventDefault();navigator.clipboard.writeText(site.href).then(()=>toast(t('copied')));return}
  if(e.target.closest('#ruleAdd')){collect();rules.tags.categories.push({name:'',pattern:''});draw();
   const rows=$('rulesBody').querySelectorAll('.r-name');rows[rows.length-1]?.focus();return}
  const ux=e.target.closest('[data-unexcept]');if(ux){feedback({action:'unexcept',word:ux.dataset.unexcept});return}
  if(e.target.closest('#faReset')){confirmBox(t('faResetConfirm')).then(ok=>{if(ok)feedback({action:'reset_dismissed'})});return}
  const d=e.target.closest('.r-del');if(d){d.closest('.rule-row').remove();return}
  if(e.target.closest('#bNow')){api.backupNow().then(()=>{toast(t('bMade'));drawBackups()}).catch(x=>toast(esc(x),'err'));return}
  const r=e.target.closest('[data-restore]');if(r)restoreFrom(r.dataset.restore,r.dataset.at,r.dataset.n)};
 $('rulesSave').onclick=async()=>{collect();$('rulesErr').hidden=true;
  try{await api.saveRules(JSON.stringify(rules,null,2));toast(t('rSaved'));setTimeout(()=>location.reload(),400)}
  catch(e){$('rulesErr').textContent=String(e);$('rulesErr').hidden=false}};
 $('rulesReset').onclick=async()=>{if(!await confirmBox(t('rConfirmReset')))return;
  try{await api.resetRules();location.reload()}catch(e){toast(esc(e),'err')}};
}
