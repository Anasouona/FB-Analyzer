// شريط العنوان: أزرار النافذة (تصغير، تكبير، إغلاق) واسم الملف المفتوح
import {$, esc} from './view.js';

const win=window.__TAURI__.window.getCurrentWindow();
const MAX='<svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9"/></svg>';
const RESTORE='<svg viewBox="0 0 10 10"><rect x=".5" y="2.5" width="7" height="7"/><path d="M2.5 2.5V.5h7v7h-2"/></svg>';

/** زر التكبير بيصير "استرجاع" لما النافذة مكبّرة */
async function sync(){try{$('tbMax').innerHTML=(await win.isMaximized())?RESTORE:MAX}catch(e){}}

export function wireTitlebar(){
 $('tbMin').onclick=()=>win.minimize();
 $('tbMax').onclick=()=>win.toggleMaximize();
 $('tbClose').onclick=()=>win.close();
 win.onResized(sync);sync()}

export function setTitleFile(name){
 $('tbFile').innerHTML=name?`<span class="dot" data-tauri-drag-region></span><b data-tauri-drag-region>${esc(name)}</b>`:''}
