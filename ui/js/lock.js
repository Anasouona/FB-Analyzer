// قفل البرنامج بكلمة سر: شاشة الفتح، وتبويب "الأمان" بالإعدادات.
// كلمة السر ما بتنحفظ؛ منها بينعمل مفتاح بيشفّر نصوص التحليل المحفوظة بالقاعدة.
import {api} from './api.js';
import {$, esc, icon, toast, confirmBox} from './view.js';
import {t} from './i18n.js';

let has=false;
export const setHasLock=v=>{has=!!v};
export const hasLock=()=>has;

const field=(id,ph,auto='current-password')=>`<input type="password" id="${id}" class="lk-in" placeholder="${esc(ph)}" autocomplete="${auto}" dir="auto">`;

/** شاشة الفتح (البرنامج مقفول من أول ما يفتح) */
export function lockScreen(){document.body.classList.add('locked');
 $('list').innerHTML=`<div class="empty-state lk">
  <div class="big">${icon('lock')}</div><h2>${t('lkTitle')}</h2><p>${t('lkBody')}</p>
  <form class="lk-form" id="lkForm">${field('lkPw',t('lkPw'))}<button class="btn pri" type="submit">${icon('lock','sm')}${t('lkOpen')}</button></form>
  <p class="lk-err" id="lkErr" hidden></p>
  <button class="link-btn" id="lkForgot">${t('lkForgot')}</button></div>`;
 $('pager').innerHTML='';
 setTimeout(()=>$('lkPw')?.focus(),50);
 $('lkForm').onsubmit=async e=>{e.preventDefault();const pw=$('lkPw').value;if(!pw)return;
  const b=e.submitter||$('lkForm').querySelector('button');b.disabled=true;$('lkErr').hidden=true;
  try{await api.lock({action:'unlock',password:pw});location.reload()}
  catch(x){$('lkErr').textContent=String(x);$('lkErr').hidden=false;$('lkPw').select();$('lkForm').classList.remove('shake');void $('lkForm').offsetWidth;$('lkForm').classList.add('shake')}
  finally{b.disabled=false}};
 $('lkForgot').onclick=forgot}

async function forgot(){
 if(!await confirmBox(t('lkForgotConfirm')))return;
 try{await api.lock({action:'reset'});toast(t('lkResetDone'));setTimeout(()=>location.reload(),600)}catch(e){toast(esc(e),'err')}}

/** تبويب "الأمان" بالإعدادات */
export function drawSecurity(){
 const body=$('rulesBody');
 body.innerHTML=has
  ?`<div class="sec">
    <div class="sec-state on">${icon('lock')}<div><b>${t('secOn')}</b><span>${t('secOnBody')}</span></div></div>
    <section class="sec-box"><h4>${t('secChange')}</h4>
     <form id="secChange" class="sec-form">${field('scOld',t('secOld'))}${field('scNew',t('secNew'),'new-password')}${field('scNew2',t('secNew2'),'new-password')}
      <button class="btn pri" type="submit">${t('secChangeBtn')}</button></form></section>
    <section class="sec-box"><h4>${t('secNow')}</h4><p class="rules-hint">${t('secNowBody')}</p><button class="btn" id="secLockNow">${icon('lock','sm')}${t('secLockNow')}</button></section>
    <section class="sec-box danger"><h4>${t('secRemove')}</h4><p class="rules-hint">${t('secRemoveBody')}</p>
     <form id="secRemove" class="sec-form">${field('srPw',t('lkPw'))}<button class="btn" type="submit">${t('secRemoveBtn')}</button></form></section>
   </div>`
  :`<div class="sec">
    <div class="sec-state">${icon('lock')}<div><b>${t('secOff')}</b><span>${t('secOffBody')}</span></div></div>
    <section class="sec-box"><h4>${t('secSet')}</h4>
     <form id="secSet" class="sec-form">${field('ssNew',t('secNew'),'new-password')}${field('ssNew2',t('secNew2'),'new-password')}
      <button class="btn pri" type="submit">${icon('lock','sm')}${t('secSetBtn')}</button></form>
     <p class="rules-hint">${t('secWarn')}</p></section>
   </div>`;
 const run=async(form,args,ok)=>{const b=form.querySelector('button');b.disabled=true;
  if(args.action!=='lock_now')toast(t('secWorking'));
  try{has=await api.lock(args);toast(ok);drawSecurity()}catch(e){toast(esc(e),'err')}finally{b.disabled=false}};
 const same=(a,b)=>{if($(a).value!==$(b).value){toast(t('secMismatch'),'err');return false}return true};
 const f=id=>body.querySelector('#'+id);
 f('secSet')&&(f('secSet').onsubmit=e=>{e.preventDefault();if(same('ssNew','ssNew2'))run(e.target,{action:'set',newPassword:$('ssNew').value},t('secSetDone'))});
 f('secChange')&&(f('secChange').onsubmit=e=>{e.preventDefault();if(same('scNew','scNew2'))run(e.target,{action:'set',password:$('scOld').value,newPassword:$('scNew').value},t('secChangeDone'))});
 f('secRemove')&&(f('secRemove').onsubmit=async e=>{e.preventDefault();if(!await confirmBox(t('secRemoveConfirm')))return;run(e.target,{action:'remove',password:$('srPw').value},t('secRemoveDone'))});
 f('secLockNow')&&(f('secLockNow').onclick=()=>api.lock({action:'lock_now'}).then(()=>location.reload()).catch(e=>toast(esc(e),'err')))}
