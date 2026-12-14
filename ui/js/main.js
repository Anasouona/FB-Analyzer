// بداية البرنامج: تحميل، ربط الأزرار والكيبورد، والتنسيق بين الفلاتر والعرض والمحرّك
import {api} from './api.js';
import {$, esc, icon, draw, message, skeleton, toast, confirmBox, copyLink, toggleMore, hydrateIcons, missingMedia} from './view.js';
import {renderInsights, hideTip} from './insights.js';
import {openRules, wireRules, restoreFrom, when} from './rules.js';
import {t, label, LANGS, setLang, getLang, engineLabels} from './i18n.js';
import * as filters from './filters.js';
import {wireTitlebar, setTitleFile} from './titlebar.js';
import {openClean, closeClean, wireClean} from './clean.js';
import {printReport} from './report.js';
import {lockScreen, setHasLock} from './lock.js';

let last=null,seq=0,sel=-1,uiTimer,searchTimer,version='',zipPath='',mode='review';
const n=x=>x.toLocaleString('en-US');

/** بيطلب الصفحة الحالية. طلب أقدم بيوصل متأخر بينتجاهل */
async function render(){const my=++seq;let res;
 try{res=await api.query(filters.current())}catch(e){message('alert',t('error'),esc(e));return}
 if(my!==seq)return;
 last=res;filters.state.page=res.page;draw(res,$('q').value.trim());select(Math.min(sel,res.rows.length-1),false)}

function saveUi(){clearTimeout(uiTimer);uiTimer=setTimeout(()=>api.saveUi(filters.snapshot()).catch(e=>toast(esc(e),'err')),400)}
function refilter(){filters.state.page=0;sel=-1;saveUi();render();document.querySelector('.content').scrollTop=0}

/** أي تغيير بالقرارات: بعدين منرسم من جديد (والمساعد بيتعلم بالمحرّك) */
async function change(p){try{return await p}catch(e){toast(esc(e),'err')}finally{render()}}

// ===== تحديد كرت والمراجعة بالكيبورد =====
const cards=()=>[...$('list').querySelectorAll('.card')];
function select(i,scroll=true){const cs=cards();cs.forEach(c=>c.classList.remove('sel'));sel=i;
 if(i<0||!cs[i])return;cs[i].classList.add('sel');if(scroll)cs[i].scrollIntoView({block:'nearest',behavior:'smooth'})}
function decide(card,v){if(!card)return;change(api.setMark(card.dataset.id,card.dataset.mark===v?null:v))}

function goPage(d){filters.state.page+=d;sel=d>0?0:-1;render();document.querySelector('.content').scrollTop=0}

// ===== "إنذار غلط": قائمة صغيرة جنب التنبيه =====
// إما بتشيل التنبيه عن هالعنصر بس، أو بتقول إن الكلمة مش مسبة أبداً (بتنشال من كل العناصر)
function closeFa(){$('faMenu')?.remove()}
function faMenu(b,c){closeFa();
 const uid=c.dataset.id,lab=b.dataset.fa;
 // السبام ملاحظة فيها رقم مش كلمات
 const hits=[...new Set(b.dataset.hits.split('، ').map(h=>h.trim()).filter(h=>h&&!/\d/.test(h)))];
 const m=document.createElement('div');m.id='faMenu';m.className='fa-menu';m.setAttribute('role','menu');
 m.innerHTML=`<div class="fa-h">${icon('shield','sm')}${t('faHead')}</div>
  <button data-a="dismiss" role="menuitem">${icon('check','sm')}<span>${t('faItem')}</span></button>
  ${hits.length?`<div class="fa-sep">${t('faWordsHead')}</div>`:''}
  ${hits.map(h=>`<button data-a="except" data-w="${esc(h)}" role="menuitem">${icon('x','sm')}<span>${t('faWord',{w:`<bdi>${esc(h)}</bdi>`})}</span></button>`).join('')}`;
 document.body.append(m);
 const r=b.getBoundingClientRect(),w=m.offsetWidth,h=m.offsetHeight;
 m.style.left=Math.max(8,Math.min(innerWidth-w-8,r.left+r.width/2-w/2))+'px';
 m.style.top=(r.bottom+6+h>innerHeight-8?r.top-h-6:r.bottom+6)+'px';
 m.querySelector('button')?.focus();
 m.onclick=e=>{const x=e.target.closest('button[data-a]');if(!x)return;e.stopPropagation();closeFa();
  const args=x.dataset.a==='dismiss'?{action:'dismiss',uid,label:lab}:{action:'except',word:x.dataset.w};
  const back={...args,action:args.action==='dismiss'?'undismiss':'unexcept'};
  const msg=args.action==='dismiss'?t('faDone'):t('faWordDone',{w:esc(args.word)});
  change(api.riskFeedback(args)).then(res=>{if(res)toast(msg,'ok',{label:t('faUndo'),fn:()=>change(api.riskFeedback(back)).then(z=>{if(z)toast(t('undone'),'undo')})})})}}

async function bulk(text,fn,done){$('bulkMenu').hidden=true;if(!await confirmBox(text))return;const k=await change(fn());if(k!=null)toast(done(k))}

function wire(){
 const onFilter=id=>{if(id==='q'){filters.state.page=0;sel=-1;saveUi();clearTimeout(searchTimer);searchTimer=setTimeout(render,150)}else refilter()};
 filters.wireSegs(onFilter);
 // الشخص: منفلتر لما يكون الاسم كامل (من القائمة) أو فاضي، مش مع كل حرف
 filters.UI_IDS.filter(id=>id!=='who').forEach(id=>$(id).addEventListener('input',()=>onFilter(id)));
 $('who').addEventListener('input',()=>{const v=$('who').value;if(!v||[...$('whoList').options].some(o=>o.value===v))onFilter('who')});
 api.people().then(filters.fillPeople).catch(()=>{});
 // من الإحصائيات: كل شي مع هالشخص (باقي الفلاتر بترجع للكل)
 window.addEventListener('pick-who',e=>{filters.reset();filters.setWho(e.detail);setMode('review');refilter();toast(t('whoSet',{w:esc(label(e.detail))}))});
 $('chips').onclick=e=>{if(filters.toggleTag(e.target))refilter()};
 $('reset').onclick=()=>{filters.reset();refilter()};

 $('list').onclick=e=>{
  const of=e.target.closest('.open-fb');if(of){api.openUrl(of.dataset.url).then(()=>toast(t('opened'))).catch(x=>toast(esc(x),'err'));return}
  const ln=e.target.closest('a');if(ln){e.preventDefault();copyLink(ln);return}
  if(e.target.classList.contains('more')){toggleMore(e.target);return}
  const img=e.target.closest('.media img');if(img){$('lightbox').innerHTML=`<img src="${img.src}" alt="">`;$('lightbox').hidden=false;return}
  const c=e.target.closest('.card');if(!c)return;
  const fb=e.target.closest('button.fa');if(fb){e.stopPropagation();faMenu(fb,c);return}
  const wh=e.target.closest('[data-who]');if(wh){filters.setWho(wh.dataset.who);refilter();toast(t('whoSet',{w:esc(label(wh.dataset.who))}));return}
  const i=cards().indexOf(c);if(i!==sel)select(i,false);
  const b=e.target.closest('button[data-v]');if(b)decide(c,b.dataset.v)};
 $('pager').onclick=e=>{const b=e.target.closest('button');if(b?.id==='prev')goPage(-1);else if(b?.id==='next')goPage(1)};

 $('bulkBtn').onclick=e=>{e.stopPropagation();$('bulkMenu').hidden=!$('bulkMenu').hidden};
 document.addEventListener('click',e=>{if(!e.target.closest('.menu'))$('bulkMenu').hidden=true;if(!e.target.closest('#faMenu'))closeFa()});
 document.addEventListener('keydown',e=>{if(e.key==='Escape'&&$('faMenu')){e.stopPropagation();closeFa()}},true);
 document.querySelector('.content')?.addEventListener('scroll',closeFa,{passive:true});
 window.addEventListener('risk-feedback',()=>render());
 $('applyCl').onclick=()=>bulk(t('cApply',{n:n(last.stats.cl_d+last.stats.cl_a)}),api.applyLogic,k=>t('dApply',{n:n(k)}));
 $('bulkDel').onclick=()=>bulk(t('cBulkDel',{n:n(last.total)}),()=>api.bulkMark(filters.current(),'del'),k=>t('dBulkDel',{n:n(k)}));
 $('bulkClr').onclick=()=>bulk(t('cBulkClr',{n:n(last.total)}),()=>api.bulkMark(filters.current(),null),k=>t('dBulkClr',{n:n(k)}));
 // نسخة من القرارات لملف، أو رجّعها من ملف
 const marksLabels=()=>({...engineLabels(),save_title:t('dlgExportMarks'),pick_title:t('dlgImport')});
 $('expMarks').onclick=()=>{$('bulkMenu').hidden=true;api.exportMarks(marksLabels()).then(p=>{if(p)toast(t('dExported',{p:esc(p)}))}).catch(e=>toast(esc(e),'err'))};
 $('impMarks').onclick=()=>{$('bulkMenu').hidden=true;change(api.importMarks(marksLabels())).then(k=>{if(k!=null)toast(t('dImported',{n:n(k)}))})};

 // تبويب المراجعة / الإحصائيات
 document.querySelector('.tabs').onclick=e=>{const b=e.target.closest('button');if(b)setMode(b.dataset.tab)};

 // الصور: يلي مش موجودة بالملف بيطلع مكانها تنبيه، والضغط بيكبّرها
 $('list').addEventListener('error',e=>{if(e.target.matches?.('.media img,.media video,.media audio'))missingMedia(e.target)},true);
 $('lightbox').onclick=()=>{$('lightbox').hidden=true;$('lightbox').innerHTML=''};

 wireClean();
 $('report').onclick=()=>{$('bulkMenu').hidden=true;printReport(zipPath.split(/[\\/]/).pop())};
 $('exp').onclick=()=>api.exportCsv(engineLabels()).then(p=>{if(p)toast(t('saved',{p:esc(p)}))}).catch(e=>toast(t('saveFail',{e:esc(e)}),'err'));

 document.addEventListener('keydown',e=>{
  const typing=/^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName);
  if(e.key==='Escape'){if(typing)e.target.blur();$('bulkMenu').hidden=true;$('lightbox').hidden=true;return}
  if(e.ctrlKey&&!e.shiftKey&&(e.code==='KeyZ'||e.key.toLowerCase()==='z')&&!typing){e.preventDefault();
   change(api.undo()).then(k=>toast(t(k?'undone':'nothingUndo'),'undo'));return}
  if(typing||e.ctrlKey||e.altKey||e.metaKey||!$('modal').hidden||!$('rulesModal').hidden||$('faMenu')||mode!=='review')return;
  const cs=cards();
  if(e.key==='/'){e.preventDefault();$('q').focus();return}
  if(e.key==='ArrowDown'){e.preventDefault();if(sel<cs.length-1)select(sel+1);else if(last&&last.page<last.pages-1)goPage(1);return}
  if(e.key==='ArrowUp'){e.preventDefault();if(sel>0)select(sel-1);return}
  const v={KeyD:'del',KeyA:'arc',KeyK:'keep'}[e.code];
  if(v&&cs[sel]){e.preventDefault();decide(cs[sel],v)}
 });
}

// ===== المظهر: تلقائي (حسب ويندوز) ← فاتح ← داكن =====
const THEMES=['','light','dark'],THEME_KEY={'':'themeAuto',light:'themeLight',dark:'themeDark'},THEME_ICON={'':'monitor',light:'sun',dark:'moon'};
let theme='';
function setTheme(th,announce=false){theme=THEMES.includes(th)?th:'';
 if(theme)document.documentElement.dataset.theme=theme;else delete document.documentElement.dataset.theme;
 try{localStorage.setItem('theme',theme)}catch(e){}   // ليتطبّق فوراً بالفتحة الجاية قبل ما يحمّل شي
 $('theme').innerHTML=icon(THEME_ICON[theme]);$('theme').title=t('themeTitle',{t:t(THEME_KEY[theme])});
 api.setWindowTheme(theme).catch(()=>{});
 if(announce)toast(t('theme')+': '+t(THEME_KEY[theme]))}

// ===== اللغة =====
function applyLang(l){setLang(l);
 $('theme').title=t('themeTitle',{t:t(THEME_KEY[theme])});
 if(version)$('ver').textContent=version;
 if(zipPath)$('pick').title=zipPath;
 document.querySelectorAll('#chips .chip').forEach(c=>c.querySelector('.t').textContent=label(c.dataset.tag));
 api.setWindowTitle(t('app')).catch(()=>{})}

// ===== المراجعة / الإحصائيات =====
async function setMode(m){const was=mode;mode=m;hideTip();document.querySelectorAll('.tabs button').forEach(b=>b.classList.toggle('on',b.dataset.tab===m));
 document.querySelector('.main').classList.toggle('mode-insights',m!=='review');
 $('review').hidden=m!=='review';$('insights').hidden=m!=='insights';$('clean').hidden=m!=='clean';document.querySelector('.content').scrollTop=0;
 if(m==='clean')openClean();else closeClean();
 // رجعة من التنظيف: القرارات/الأرقام ممكن تغيّرت
 if(m==='review'&&was==='clean')render();
 if(m==='insights'){$('insights').innerHTML='<div class="skel"></div>'.repeat(2);
  try{renderInsights(await api.insights())}catch(e){$('insights').innerHTML=`<div class="empty-state"><div class="big">${icon('alert')}</div><h2>${t('error')}</h2><p>${esc(e)}</p></div>`}}}

async function pickZip(){try{if(await api.openZip(engineLabels()))location.reload()}catch(e){toast(t('openFail')+': '+esc(e),'err')}}
const openBtn=()=>`<button class="btn pri" id="pick2">${icon('file','sm')}${t('openZip')}</button>`;

(async()=>{
 hydrateIcons();wireTitlebar();
 $('lang').innerHTML=Object.entries(LANGS).map(([k,v])=>`<option value="${k}">${v}</option>`).join('');
 const early=(()=>{try{return localStorage.getItem('lang')}catch(e){return null}})()||'ar';
 $('lang').value=early;setTheme(document.documentElement.dataset.theme||'');applyLang(early);
 $('pick').onclick=pickZip;
 $('rulesBtn').onclick=()=>openRules();$('credit').onclick=()=>openRules('about');wireRules();
 $('list').addEventListener('click',e=>{if(e.target.closest('#pick2'))pickZip()});
 skeleton();
 let info;try{info=await api.init()}catch(e){message('alert',t('startFail'),esc(e));return}
 version=info.version;setHasLock(info.has_lock);
 const ui=info.ui||{};
 if(ui.lang&&ui.lang!==getLang()){$('lang').value=ui.lang;applyLang(ui.lang)}else applyLang(getLang());
 // مقفول بكلمة سر: ما منعرض شي قبل ما ينفتح
 if(info.locked){$('lang').onchange=()=>{applyLang($('lang').value);location.reload()};lockScreen();return}
 $('lang').onchange=()=>{applyLang($('lang').value);saveUi();if(!last)return location.reload();render();if(mode==='insights')setMode('insights')};
 $('theme').onclick=()=>{setTheme(THEMES[(THEMES.indexOf(theme)+1)%THEMES.length],true);saveUi()};
 if(info.zip){zipPath=info.zip;const f=$('fileName');f.removeAttribute('data-t');f.textContent=zipPath.split(/[\\/]/).pop();setTitleFile(f.textContent);$('pick').title=zipPath}
 // القاعدة فاضية وفي نسخة احتياطية: منعرض الاسترجاع قبل أي شي
 if(info.recovery){const r=info.recovery;
  message('alert',t('recTitle'),t('recBody',{d:when(r.at),n:r.marks.toLocaleString('en-US')}),
   `<div class="acts-row"><button class="btn pri" id="recYes">${icon('undo','sm')}${t('recRestore')}</button><button class="btn" id="recNo">${t('recSkip')}</button></div>`);
  $('recYes').onclick=()=>restoreFrom(r.name,r.at,r.marks);
  $('recNo').onclick=()=>api.dismissRecovery().then(()=>location.reload()).catch(e=>toast(esc(e),'err'));
  return}
 if(info.error){message('alert',t('openFail'),esc(info.error),openBtn());return}
 if(!info.zip){message('file',t('welcome'),t('welcomeBody'),`<ol class="steps"><li>${t('st1')}</li><li>${t('st2')}</li><li>${t('st3')}</li></ol>`+openBtn());return}
 filters.setup(info);setTheme(ui.theme||'');wire();render();
})();
