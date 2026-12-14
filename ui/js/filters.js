// حالة الفلاتر: قراءتها من الشاشة، حفظها، ورجعتها بعد إعادة الفتح
import {$, esc, HOT} from './view.js';
import {label} from './i18n.js';
import {hasLock} from './lock.js';

export const UI_IDS=['q','kind','month','mark','progress','sort','aimin','risk','clf','who','pii'];
const DEFAULTS={q:'',kind:'',month:'',mark:'',progress:'',sort:'new',aimin:'',risk:'',clf:'DA',who:'',pii:''};

/** قائمة الأشخاص والصفحات للبحث بالاسم (الاسم الأصلي بالقيمة، وعدد العناصر جنبه) */
export function fillPeople(list){
 $('whoList').innerHTML=list.map(p=>`<option value="${esc(p.name)}">${esc(label(p.name))} · ${p.n.toLocaleString('en-US')}</option>`).join('')}

/** فلتر شخص/صفحة من مكان تاني (اسم بالكرت، أو صفحة الإحصائيات) */
export function setWho(v){$('who').value=v||''}
export const state={tags:new Set(),page:0};

export function current(){const f={tags:[...state.tags],page:state.page};UI_IDS.forEach(id=>f[id]=$(id).value);return f}

// مع القفل: نص البحث واسم الشخص ما بينحفظوا (الإعدادات مش مشفّرة)
export function snapshot(){const ui={tags:[...state.tags],theme:document.documentElement.dataset.theme||'',lang:document.documentElement.lang};
 UI_IDS.filter(id=>!(hasLock()&&(id==='q'||id==='who'))).forEach(id=>ui[id]=$(id).value);return ui}

/** الأزرار المجمّعة (النوع، القرار) بتكتب قيمتها بحقل مخفي */
function syncSegs(){document.querySelectorAll('.seg[data-for]').forEach(s=>{const v=$(s.dataset.for).value;
 s.querySelectorAll('button').forEach(b=>b.classList.toggle('on',b.dataset.v===v))})}

export function wireSegs(onChange){document.querySelectorAll('.seg[data-for]').forEach(s=>s.onclick=e=>{const b=e.target.closest('button');if(!b)return;
 $(s.dataset.for).value=b.dataset.v;syncSegs();onChange(s.dataset.for)})}

function setValue(id,v){const el=$(id);if(v==null)return;
 if(el.options&&![...el.options].some(o=>o.value===v))return;el.value=v}

/** بيعبّي الأشهر والمواضيع، وبيرجّع آخر فلاتر محفوظة */
export function setup(info){
 info.months.slice().reverse().forEach(m=>$('month').insertAdjacentHTML('beforeend',`<option value="${m}">${m}</option>`));
 $('chips').innerHTML=info.tags.map(([t,n])=>`<div class="chip ${HOT.has(t)?'hot':''}" data-tag="${esc(t)}"><span class="t">${label(t)}</span><span class="n">${n.toLocaleString('en-US')}</span></div>`).join('');
 const ui={...DEFAULTS,...(info.ui||{})};
 UI_IDS.forEach(id=>setValue(id,ui[id]));
 (ui.tags||[]).forEach(t=>{const c=chip(t);if(c){state.tags.add(t);c.classList.add('on')}});
 syncSegs();
 return ui}

const chip=t=>[...$('chips').children].find(x=>x.dataset.tag===t);

/** بيبدّل موضوع من القائمة، وبيرجع true إذا تغيّر شي */
export function toggleTag(el){const c=el.closest('.chip');if(!c)return false;const t=c.dataset.tag;
 state.tags.has(t)?state.tags.delete(t):state.tags.add(t);c.classList.toggle('on');return true}

/** رجوع لكل الفلاتر الافتراضية (الترتيب بيضل متل ما هو) */
export function reset(){UI_IDS.filter(id=>id!=='sort').forEach(id=>$(id).value=id==='clf'?'':DEFAULTS[id]);
 state.tags.clear();document.querySelectorAll('.chip.on').forEach(c=>c.classList.remove('on'));state.page=0;syncSegs()}
