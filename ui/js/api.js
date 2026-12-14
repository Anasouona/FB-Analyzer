// الاتصال بمحرّك Rust: كل أوامر البرنامج بمكان واحد
const {invoke}=window.__TAURI__.core;

export const api={
 init:()=>invoke('init'),
 openZip:labels=>invoke('open_zip',{labels}),
 query:f=>invoke('query',{f}),
 setMark:(uid,value)=>invoke('set_mark',{uid,value}),
 bulkMark:(f,value)=>invoke('bulk_mark',{f,value}),
 applyLogic:()=>invoke('apply_logic'),
 undo:()=>invoke('undo'),
 saveUi:ui=>invoke('save_ui',{ui}),
 exportCsv:labels=>invoke('export_csv',{labels}),
 setWindowTitle:title=>invoke('set_window_title',{title}),
 insights:()=>invoke('insights'),
 exportMarks:labels=>invoke('export_marks',{labels}),
 importMarks:labels=>invoke('import_marks',{labels}),
 getRules:()=>invoke('get_rules'),
 saveRules:json=>invoke('save_rules',{json}),
 resetRules:()=>invoke('reset_rules'),
 listBackups:()=>invoke('list_backups'),
 restoreBackup:name=>invoke('restore_backup',{name}),
 backupNow:()=>invoke('backup_now'),
 dismissRecovery:()=>invoke('dismiss_recovery'),
 setWindowTheme:theme=>invoke('set_window_theme',{theme}),
 // "إنذار غلط": {action:'dismiss'|'undismiss'|'except'|'unexcept'|'reset_dismissed'|'get', uid?, label?, word?}
 riskFeedback:a=>invoke('risk_feedback',a),
 // القفل: {action:'unlock'|'set'|'remove'|'reset'|'lock_now', password?, newPassword?} → في قفل؟
 lock:a=>invoke('lock',a),
 setCleaned:(uids,done)=>invoke('set_cleaned',{uids,done}),
 people:()=>invoke('people'),
 // بيفتح رابط فيسبوك بالمتصفح العادي (البرنامج نفسه ما بيتصل بالنت)
 openUrl:url=>invoke('open_url',{url}),
};
