#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod crypto;
mod engine;
mod export;
mod log;
mod model;
mod privacy;
mod store;

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::{Local, TimeZone};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

use engine::{fnv_bytes, Engine, RawExport, ENGINE_VERSION};
use model::{CsvLabels, Feedback, Filter, Model};
use store::Store;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// النسخ اليومية + قبل العمليات الحساسة + اليدوية
const BACKUPS_KEPT: usize = 15;
const DEFAULT_RULES: &str = include_str!("../resources/rules.json");


/// بدون نت أبداً: منطفّي خدمات WebView2 الخلفية (تحديثات، إحصائيات...) ومنوجّه أي اتصال لبروكسي ميت
const OFFLINE_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --disable-background-networking --disable-component-update --disable-domain-reliability \
    --disable-sync --no-pings --proxy-server=127.0.0.1:9";

/// منطق Anas: قرارات مبدئية خاصة بصاحب الجهاز (مفتاح العنصر ← القرار والسبب).
/// ملف اختياري بمجلد البيانات (decisions.json)، مش جوّا البرنامج، لأنه فيه مقتطفات من بيانات شخصية.
static DECISIONS: OnceLock<(HashMap<String, (String, String)>, u32)> = OnceLock::new();

fn load_decisions(dir: &Path) {
    let raw = fs::read_to_string(dir.join("decisions.json")).unwrap_or_default();
    let m: HashMap<String, [String; 2]> = serde_json::from_str(&raw).unwrap_or_default();
    if !m.is_empty() {
        log::info(&format!("قرارات مبدئية من decisions.json: {}", m.len()));
    }
    let map = m.into_iter().map(|(k, v)| (k, (v[0].clone(), v[1].clone()))).collect();
    let _ = DECISIONS.set((map, fnv_bytes(raw.as_bytes())));
}

fn decisions() -> &'static HashMap<String, (String, String)> {
    static EMPTY: OnceLock<HashMap<String, (String, String)>> = OnceLock::new();
    DECISIONS.get().map(|d| &d.0).unwrap_or_else(|| EMPTY.get_or_init(HashMap::new))
}

fn decisions_hash() -> u32 {
    DECISIONS.get().map_or(0, |d| d.1)
}

fn local_date(ts: i64) -> String {
    Local.timestamp_opt(ts, 0).single().map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

/// تواريخ صفحات HTML مكتوبة بتوقيت الجهاز
fn local_ts(d: chrono::NaiveDateTime) -> i64 {
    Local.from_local_datetime(&d).earliest().map_or_else(|| d.and_utc().timestamp(), |x| x.timestamp())
}

/// كل الصيغ (JSON/HTML، قديم/جديد، مقسوم): export.rs
fn read_zip(parts: &[PathBuf]) -> Result<RawExport, String> {
    export::read_export(parts, &local_ts)
}

// ===== الصور والفيديوهات =====
// فيسبوك بيقسم التنزيل الكبير لكذا ملف ZIP، فمندوّر بكل الملفات يلي بتشبه اسمه بنفس المجلد.

const MEDIA_EXT: [&str; 12] = ["jpg", "jpeg", "png", "webp", "gif", "mp4", "mov", "m4v", "webm", "mp3", "m4a", "aac"];

#[derive(Default)]
struct MediaIndex {
    /// المسار الكامل جوّا الـ ZIP ← (ملف الـ ZIP، رقم الملف جوّاه)
    by_path: HashMap<String, (PathBuf, usize)>,
    /// اسم الملف بس (احتياط إذا الجذر مختلف)
    by_name: HashMap<String, (PathBuf, usize)>,
}

static MEDIA: Mutex<Option<std::sync::Arc<MediaIndex>>> = Mutex::new(None);

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/aac",
        _ => "application/octet-stream",
    }
}

/// ملفات الـ ZIP يلي من نفس التنزيل: نفس المجلد ونفس أول كلمة بالاسم (facebook-...)
fn sibling_zips(path: &Path) -> Vec<PathBuf> {
    let stem = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let prefix = stem.split(['-', '_', '.']).next().unwrap_or(stem).to_lowercase();
    let mut out = vec![path.to_path_buf()];
    if let Some(dir) = path.parent() {
        let mut more: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                p != path && n.ends_with(".zip") && n.starts_with(&prefix)
            })
            .collect();
        more.sort();
        more.truncate(20);
        out.extend(more);
    }
    out
}

fn build_media_index(path: &str, parts: &[PathBuf]) -> MediaIndex {
    let mut idx = MediaIndex::default();
    let mut zips: Vec<PathBuf> = parts.to_vec();
    for p in sibling_zips(Path::new(path)) {
        if !zips.contains(&p) {
            zips.push(p);
        }
    }
    for zp in zips {
        let Ok(file) = fs::File::open(&zp) else { continue };
        let Ok(mut zip) = zip::ZipArchive::new(file) else { continue };
        for i in 0..zip.len() {
            let Ok(e) = zip.by_index_raw(i) else { continue };
            let name = e.name().replace('\\', "/");
            let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
            if !MEDIA_EXT.contains(&ext.as_str()) {
                continue;
            }
            let base = name.rsplit('/').next().unwrap_or("").to_string();
            idx.by_name.entry(base).or_insert((zp.clone(), i));
            idx.by_path.entry(name).or_insert((zp.clone(), i));
        }
    }
    idx
}

fn media_bytes(uri: &str) -> Option<(Vec<u8>, &'static str)> {
    let idx = MEDIA.lock().ok()?.clone()?;
    let base = uri.rsplit('/').next().unwrap_or(uri);
    let (zp, i) = idx
        .by_path
        .get(uri)
        .or_else(|| idx.by_path.iter().find(|(k, _)| k.ends_with(uri)).map(|(_, v)| v))
        .or_else(|| idx.by_name.get(base))?
        .clone();
    let mut zip = zip::ZipArchive::new(fs::File::open(zp).ok()?).ok()?;
    let mut e = zip.by_index(i).ok()?;
    let mut buf = Vec::with_capacity(e.size() as usize);
    e.read_to_end(&mut buf).ok()?;
    Some((buf, mime(uri)))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

struct Core {
    store: Store,
    engine: Engine,
    model: Option<Model>,
    zip: Option<String>,
    error: Option<String>,
    custom_rules: bool,
    /// القاعدة لقيناها فاضية وفي نسخة احتياطية فيها قرارات
    recovery: Option<store::BackupInfo>,
    backups: PathBuf,
}

impl Core {
    fn open(dir: &Path) -> Result<Core, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut store = Store::open(&dir.join("fb-analyzer.db"))?;
        log::info(&format!(
            "فتح القاعدة: قرارات {}، تنزيلات {}، آخر ملف {}",
            store.marks()?.len(),
            store.import_count()?,
            store.meta("last_zip")?.is_some()
        ));
        match store.meta("app_version")? {
            Some(v) if v == VERSION => {}
            old => {
                log::info(&format!("ترقية من {} لـ {VERSION}", old.as_deref().unwrap_or("نسخة قديمة")));
                store.set_meta("app_version", VERSION)?;
            }
        }
        // حماية: إذا القاعدة فاضية بس في نسخة احتياطية فيها قرارات، منعرض استرجاعها
        // (وما منعمل نسخة يومية من القاعدة الفاضية لحتى ما تطرد النسخ المنيحة)
        let backups = dir.join("backups");
        let empty = store.marks()?.is_empty();
        let recovery = if empty { store::list_backups(&backups).into_iter().find(|b| b.marks > 0) } else { None };
        if let Some(b) = &recovery {
            log::error(&format!("القاعدة فاضية! في نسخة احتياطية فيها {} قرار: {}", b.marks, b.name));
        } else if !empty {
            // النسخة الاحتياطية ما لازم توقّف البرنامج إذا فشلت
            match store.backup_daily(&backups, BACKUPS_KEPT) {
                Ok(Some(p)) => log::info(&format!("نسخة احتياطية: {}", p.display())),
                Ok(None) => {}
                Err(e) => log::error(&format!("فشلت النسخة الاحتياطية: {e}")),
            }
        }
        // قواعد معدّلة من المستخدم (اختياري) بتغلب على القواعد المدمجة
        let custom = dir.join("rules.json");
        let custom_rules = custom.exists();
        let rules = if custom_rules { fs::read_to_string(&custom).map_err(|e| e.to_string())? } else { DEFAULT_RULES.into() };
        // قواعد معدّلة قديمة أو تالفة ما لازم توقّف البرنامج: منرجع للأصلية ومنسجّل
        let (engine, custom_rules) = match Engine::new(&rules) {
            Ok(e) => (e, custom_rules),
            Err(e) if custom_rules => {
                log::error(&format!("القواعد المعدّلة ما اشتغلت، رجعنا للأصلية: {e}"));
                (Engine::new(DEFAULT_RULES)?, false)
            }
            Err(e) => return Err(e),
        };
        migrate_state_json(dir, &mut store)?;
        Ok(Core { store, engine, model: None, zip: None, error: None, custom_rules, recovery, backups })
    }

    /// نسخة فورية قبل عملية حساسة؛ إذا فشلت منكمّل بس منسجّلها
    fn safety_backup(&self) {
        match self.store.backup_now(&self.backups, "auto", BACKUPS_KEPT) {
            Ok(p) => log::info(&format!("نسخة قبل عملية حساسة: {}", p.display())),
            Err(e) => log::error(&format!("فشلت النسخة قبل العملية: {e}")),
        }
    }

    /// استرجاع القرارات من نسخة احتياطية: خطوة وحدة بترجع بـ Ctrl+Z،
    /// والقاعدة بتضل مفتوحة (ما منبدّل الملف).
    fn restore(&mut self, path: &Path) -> Result<usize, String> {
        let b = store::read_backup(path)?;
        self.safety_backup();
        let current = self.store.marks()?;
        let mut keys: Vec<&String> = current.keys().chain(b.marks.keys()).collect();
        keys.sort();
        keys.dedup();
        let changes: Vec<(String, Option<String>)> = keys.into_iter().map(|k| (k.clone(), b.marks.get(k).cloned())).collect();
        let n = self.store.apply(&current, &changes, true)?;
        for (k, v) in [("last_zip", &b.last_zip), ("ui", &b.ui)] {
            if let (Some(v), None) = (v, self.store.meta(k)?) {
                self.store.set_meta(k, v)?;
            }
        }
        log::info(&format!("استرجاع من {}: {} تغيير", path.display(), n));
        self.recovery = None;
        self.model = None;
        self.error = None;
        Ok(n)
    }

    /// بيحمّل ملف ZIP: من الكاش إذا نفس الملف ونفس القواعد، وإلا بيحلّله من جديد
    fn load(&mut self, path: &str) -> Result<(), String> {
        if self.locked()? {
            return Err("البرنامج مقفول بكلمة سر".into());
        }
        let meta = fs::metadata(path).map_err(|e| format!("ما لقيت الملف ({path}): {e}"))?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let tz = Local::now().offset().local_minus_utc();
        // التنزيل المقسوم: الأجزاء التانية جزء من المفتاح (إذا انضاف جزء منعيد التحليل)
        let parts = export::export_parts(Path::new(path));
        let others: String = parts
            .iter()
            .skip(1)
            .map(|p| {
                let m = fs::metadata(p).ok();
                format!("|{}:{}", p.display(), m.map_or(0, |m| m.len()))
            })
            .collect();
        let key = format!(
            "{:08x}",
            fnv_bytes(
                format!(
                    "{path}|{}|{mtime}|{}|{ENGINE_VERSION}|{:08x}|{tz}{others}",
                    meta.len(),
                    self.engine.fingerprint,
                    decisions_hash()
                )
                .as_bytes()
            )
        );
        if parts.len() > 1 {
            log::info(&format!("تنزيل مقسوم: {} أجزاء", parts.len()));
        }
        let t = std::time::Instant::now();
        let (import_id, items) = match self.store.cached_items(&key)? {
            Some((id, items)) => {
                log::info(&format!("فتح من الكاش: {} عنصر بـ {:?} ({path})", items.len(), t.elapsed()));
                (id, items)
            }
            None => {
                let items = self.engine.build(&read_zip(&parts)?, decisions(), &local_date)?;
                let id = self.store.save_import(path, &key, &items)?;
                log::info(&format!("تحليل جديد: {} عنصر بـ {:?} ({path})", items.len(), t.elapsed()));
                (id, items)
            }
        };
        // المقارنة مع التنزيلات السابقة: شو انحذف فعلاً من فيسبوك
        let newest = items.iter().map(|i| i.ts).max().unwrap_or(0);
        let gone = self.store.gone_items(import_id, newest)?;
        if !gone.is_empty() {
            log::info(&format!("انحذف فعلاً (مقارنة بتنزيل سابق): {}", gone.len()));
        }
        let mut model = Model::with_gone(items, gone, self.store.marks()?);
        model.compared = self.store.import_count()? > 1;
        // "إنذار غلط": بعد التحليل (الكاش بيضل صالح)
        model.apply_feedback(&self.feedback()?);
        // وضع التنظيف: يلي قلت إنك حذفته (منخلّي بس يلي لسا موجود بالتنزيل)
        let present: std::collections::HashSet<&str> =
            model.rows.iter().filter(|r| !r.gone).map(|r| r.item.uid.as_str()).collect();
        let cleaned: Vec<String> = self.store.meta("cleaned")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        model.cleaned = cleaned.into_iter().filter(|u| present.contains(u.as_str())).collect();
        // الصور: فهرس بالخلفية لأنه ممكن ياخد وقت مع ملفات كبيرة
        let p = path.to_string();
        std::thread::spawn(move || {
            let idx = build_media_index(&p, &parts);
            log::info(&format!("صور وفيديوهات موجودة: {}", idx.by_path.len()));
            if let Ok(mut m) = MEDIA.lock() {
                *m = Some(std::sync::Arc::new(idx));
            }
        });
        // أول مرة: منطق Anas (إذا موجود) بيصير القرارات المبدئية (إلا إذا في قرارات بنسخة احتياطية لازم ترجع)
        if model.marks.is_empty() && self.recovery.is_none() {
            let changes = model.logic_changes();
            self.store.apply(&model.marks, &changes, false)?;
            model.marks = self.store.marks()?;
            model.train();
        }
        self.model = Some(model);
        self.zip = Some(path.to_string());
        self.error = None;
        Ok(())
    }

    /// قواعد جديدة: الملف بيتحلّل من جديد بالفتحة الجاية (init)
    fn use_engine(&mut self, engine: Engine, custom: bool) {
        self.engine = engine;
        self.custom_rules = custom;
        self.model = None;
        self.error = None;
    }

    fn model(&mut self) -> Result<&mut Model, String> {
        self.model.as_mut().ok_or_else(|| "ما في ملف مفتوح".to_string())
    }

    // ===== القفل بكلمة سر =====
    fn lock_info(&self) -> Result<Option<LockInfo>, String> {
        Ok(self.store.meta("lock")?.and_then(|s| serde_json::from_str(&s).ok()))
    }

    /// في قفل وما انفتح لسا
    fn locked(&self) -> Result<bool, String> {
        Ok(!self.store.has_key() && self.lock_info()?.is_some())
    }

    fn key_for(&self, password: &str) -> Result<crypto::Key, String> {
        let info = self.lock_info()?.ok_or("ما في كلمة سر")?;
        let salt = crypto::unhex(&info.salt).ok_or("بيانات القفل تالفة")?;
        let key = crypto::derive(password, &salt, info.iter);
        if !crypto::check_ok(&key, &info.check) {
            return Err("كلمة السر غلط".into());
        }
        Ok(key)
    }

    fn unlock(&mut self, password: &str) -> Result<(), String> {
        let key = self.key_for(password)?;
        self.store.use_key(Some(key));
        self.model = None;
        self.error = None;
        log::info("انفتح القفل");
        Ok(())
    }

    /// تفعيل أو تغيير كلمة السر (للتغيير لازم القديمة). الكاش بيتشفّر بالمفتاح الجديد
    fn set_password(&mut self, old: &str, new: &str) -> Result<(), String> {
        if new.chars().count() < 4 {
            return Err("كلمة السر لازم تكون 4 أحرف على الأقل".into());
        }
        if self.lock_info()?.is_some() {
            self.key_for(old)?;
        }
        let salt: [u8; 16] = crypto::random();
        let key = crypto::derive(new, &salt, crypto::ITERATIONS);
        let info = LockInfo { salt: crypto::hex(&salt), iter: crypto::ITERATIONS, check: crypto::check_tag(&key) };
        // أول شي التشفير وبعدين حفظ القفل: إذا انقطع بالنص، الكاش بس بينعاد تحليله
        self.store.reseal_all(Some(key))?;
        self.store.set_meta("lock", &serde_json::to_string(&info).map_err(|e| e.to_string())?)?;
        // نص البحث واسم الشخص بإعدادات الواجهة (مش مشفّرة) منشيلهم
        if let Some(Value::Object(mut ui)) = self.store.meta("ui")?.and_then(|s| serde_json::from_str(&s).ok()) {
            ui.remove("q");
            ui.remove("who");
            self.store.set_meta("ui", &Value::Object(ui).to_string())?;
        }
        log::info("كلمة سر جديدة، والكاش انشفّر");
        Ok(())
    }

    fn remove_password(&mut self, password: &str) -> Result<(), String> {
        self.key_for(password)?;
        self.store.reseal_all(None)?;
        self.store.del_meta("lock")?;
        log::info("انشال القفل");
        Ok(())
    }

    /// نسيت كلمة السر: الكاش المشفّر بينمسح (بينعاد تحليله من الـ ZIP)، والقرارات بتضل
    fn reset_lock(&mut self) -> Result<(), String> {
        self.store.use_key(None);
        self.store.clear_cache()?;
        self.store.del_meta("lock")?;
        self.model = None;
        self.error = None;
        log::info("انمسح القفل (نسيان كلمة السر): الكاش انمسح، القرارات باقية");
        Ok(())
    }

    // ===== وضع التنظيف =====
    fn set_cleaned(&mut self, uids: Vec<String>, done: bool) -> Result<usize, String> {
        let model = self.model.as_mut().ok_or("ما في ملف مفتوح")?;
        for u in uids {
            if done {
                model.cleaned.insert(u);
            } else {
                model.cleaned.remove(&u);
            }
        }
        let mut list: Vec<&String> = model.cleaned.iter().collect();
        list.sort();
        self.store.set_meta("cleaned", &serde_json::to_string(&list).map_err(|e| e.to_string())?)?;
        Ok(model.cleaned.len())
    }

    /// ملاحظات "إنذار غلط" محفوظة بجدول meta (بدون تغيير بنية القاعدة)
    fn feedback(&self) -> Result<Feedback, String> {
        Ok(self.store.meta("risk_feedback")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    fn risk_feedback(&mut self, action: &str, uid: &str, label: &str, word: &str) -> Result<FeedbackInfo, String> {
        let mut fb = self.feedback()?;
        let word = engine::norm_risk(word.trim());
        let pair = [uid.to_string(), label.to_string()];
        match action {
            "dismiss" if !uid.is_empty() => {
                if !fb.dismissed.contains(&pair) {
                    fb.dismissed.push(pair);
                }
            }
            "undismiss" => fb.dismissed.retain(|d| *d != pair),
            "except" if !word.is_empty() => {
                if !fb.words.contains(&word) {
                    fb.words.push(word.clone());
                }
            }
            "unexcept" => fb.words.retain(|w| *w != word),
            "reset_dismissed" => fb.dismissed.clear(),
            "get" => {}
            _ => return Err(format!("طلب غير معروف: {action}")),
        }
        if action != "get" {
            self.store.set_meta("risk_feedback", &serde_json::to_string(&fb).map_err(|e| e.to_string())?)?;
            log::info(&format!("إنذار غلط: {action} (مستثنيات {}، تنبيهات مشالة {})", fb.words.len(), fb.dismissed.len()));
        }
        let hidden = match self.model.as_mut() {
            Some(m) => {
                if action != "get" {
                    m.apply_feedback(&fb);
                }
                m.hidden_alerts()
            }
            None => 0,
        };
        Ok(FeedbackInfo { words: fb.words, dismissed: fb.dismissed.len(), hidden })
    }

    fn change(&mut self, changes: Vec<(String, Option<String>)>) -> Result<usize, String> {
        let model = self.model.as_mut().ok_or("ما في ملف مفتوح")?;
        let n = self.store.apply(&model.marks, &changes, true)?;
        apply_to_memory(model, &changes);
        Ok(n)
    }
}

fn apply_to_memory(model: &mut Model, changes: &[(String, Option<String>)]) {
    for (uid, v) in changes {
        match v {
            Some(v) => model.marks.insert(uid.clone(), v.clone()),
            None => model.marks.remove(uid),
        };
    }
    model.train();
}

/// نقل البيانات من state.json (النسخة الأولى من البرنامج) لقاعدة البيانات، مرة وحدة
fn migrate_state_json(dir: &Path, store: &mut Store) -> Result<(), String> {
    let path = dir.join("state.json");
    let Ok(text) = fs::read_to_string(&path) else { return Ok(()) };
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
    if let Some(z) = v.get("lastZip").and_then(Value::as_str) {
        store.set_meta("last_zip", z)?;
    }
    if let Some(ui) = v.get("ui").filter(|u| u.is_object()) {
        store.set_meta("ui", &ui.to_string())?;
    }
    if let Some(marks) = v.get("marks").and_then(Value::as_object) {
        let changes: Vec<(String, Option<String>)> =
            marks.iter().filter_map(|(k, m)| m.as_str().map(|m| (k.clone(), Some(m.to_string())))).collect();
        let current = store.marks()?;
        if current.is_empty() {
            store.apply(&current, &changes, false)?;
        }
    }
    fs::rename(&path, dir.join("state.json.migrated")).map_err(|e| e.to_string())
}

struct AppState(Mutex<Option<Core>>);

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn with_core<T>(app: &AppHandle, state: &State<'_, AppState>, f: impl FnOnce(&mut Core) -> Result<T, String>) -> Result<T, String> {
    let mut guard = state.0.lock().map_err(|_| "خطأ داخلي (lock)".to_string())?;
    if guard.is_none() {
        *guard = Some(Core::open(&data_dir(app)?).inspect_err(|e| log::error(&format!("فشل التشغيل: {e}")))?);
    }
    f(guard.as_mut().unwrap()).inspect_err(|e| log::error(e))
}

/// القفل: ملح + عدد دورات + بصمة للتأكد من كلمة السر (ما في كلمة سر ولا مفتاح محفوظ)
#[derive(Serialize, serde::Deserialize)]
struct LockInfo {
    salt: String,
    iter: u32,
    check: String,
}

#[derive(Serialize)]
struct InitInfo {
    version: &'static str,
    /// في كلمة سر ولازم تنفتح قبل أي شي
    locked: bool,
    /// في كلمة سر (مفتوحة أو لا)
    has_lock: bool,
    /// القاعدة فاضية وفي نسخة احتياطية فيها قرارات
    recovery: Option<store::BackupInfo>,
    zip: Option<String>,
    error: Option<String>,
    months: Vec<String>,
    tags: Vec<(String, usize)>,
    ui: Option<Value>,
    custom_rules: bool,
}

#[tauri::command]
async fn init(app: AppHandle, state: State<'_, AppState>) -> Result<InitInfo, String> {
    with_core(&app, &state, |core| {
        let locked = core.locked()?;
        if !locked && core.model.is_none() && core.error.is_none() {
            if let Some(path) = core.store.meta("last_zip")? {
                if let Err(e) = core.load(&path) {
                    core.zip = Some(path);
                    core.error = Some(e);
                }
            }
        }
        let (months, tags) = match &core.model {
            Some(m) => (m.months(), m.tag_counts()),
            None => (Vec::new(), Vec::new()),
        };
        Ok(InitInfo {
            version: VERSION,
            locked,
            has_lock: core.lock_info()?.is_some(),
            zip: if locked { None } else { core.zip.clone() },
            error: core.error.clone(),
            months,
            tags,
            ui: core.store.meta("ui")?.and_then(|s| serde_json::from_str(&s).ok()),
            custom_rules: core.custom_rules,
            recovery: core.recovery.clone(),
        })
    })
}

/// نصوص النوافذ والـ CSV باللغة المختارة بالواجهة
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct UiLabels {
    pick_title: String,
    zip_filter: String,
    save_title: String,
    csv_name: String,
    #[serde(flatten)]
    csv: CsvLabels,
}

#[tauri::command]
async fn open_zip(app: AppHandle, state: State<'_, AppState>, labels: UiLabels) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title(&labels.pick_title)
        .add_filter(&labels.zip_filter, &["zip"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned());
    let Some(path) = picked else { return Ok(None) };
    with_core(&app, &state, |core| {
        core.load(&path)?;
        core.store.set_meta("last_zip", &path)?;
        Ok(Some(path))
    })
}

#[tauri::command]
async fn query(app: AppHandle, state: State<'_, AppState>, f: Filter) -> Result<Value, String> {
    with_core(&app, &state, |core| serde_json::to_value(core.model()?.page(&f)).map_err(|e| e.to_string()))
}

#[tauri::command]
async fn set_mark(app: AppHandle, state: State<'_, AppState>, uid: String, value: Option<String>) -> Result<usize, String> {
    with_core(&app, &state, |core| core.change(vec![(uid, value)]))
}

#[tauri::command]
async fn bulk_mark(app: AppHandle, state: State<'_, AppState>, f: Filter, value: Option<String>) -> Result<usize, String> {
    with_core(&app, &state, |core| {
        let model = core.model()?;
        let changes = model.select(&f).into_iter().map(|i| (model.rows[i].item.uid.clone(), value.clone())).collect();
        core.change(changes)
    })
}

#[tauri::command]
async fn apply_logic(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    with_core(&app, &state, |core| {
        let changes = core.model()?.logic_changes();
        core.change(changes)
    })
}

#[tauri::command]
async fn undo(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    with_core(&app, &state, |core| {
        let back = core.store.undo()?;
        if let Some(model) = core.model.as_mut() {
            apply_to_memory(model, &back);
        }
        Ok(back.len())
    })
}

/// قفل البرنامج: action = unlock | set (old?, new) | remove | reset (نسيت كلمة السر)
#[tauri::command]
async fn lock(
    app: AppHandle,
    state: State<'_, AppState>,
    action: String,
    password: Option<String>,
    new_password: Option<String>,
) -> Result<bool, String> {
    let pw = password.unwrap_or_default();
    with_core(&app, &state, |core| {
        match action.as_str() {
            "unlock" => core.unlock(&pw)?,
            "set" => core.set_password(&pw, &new_password.unwrap_or_default())?,
            "remove" => core.remove_password(&pw)?,
            // اقفل هلق: بينسى المفتاح، والفتحة الجاية بتطلب كلمة السر
            "lock_now" => {
                core.store.use_key(None);
                core.model = None;
                core.error = None;
            }
            "reset" => {
                core.safety_backup();
                core.reset_lock()?
            }
            _ => return Err(format!("طلب غير معروف: {action}")),
        }
        Ok(core.lock_info()?.is_some())
    })
}

/// بس روابط فيسبوك (https، والدومين facebook.com أو فرع منه)، بدون فراغات أو علامات اقتباس
fn facebook_url(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let ok_host = (host == "facebook.com" || host.ends_with(".facebook.com"))
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    let clean = url.len() < 2048 && url.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\'' && c != '`' && c != '\\');
    (ok_host && clean).then_some(url)
}

/// بيفتح رابط فيسبوك بالمتصفح العادي. البرنامج نفسه ما بيتصل بالنت: بس بيعطي الرابط لويندوز
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let url = facebook_url(&url).ok_or("بس روابط فيسبوك بتنفتح")?;
    std::process::Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("ما قدرت افتح المتصفح: {e}"))
}

/// وضع التنظيف: علّم إنك حذفت العنصر من فيسبوك (أو رجّعه)
#[tauri::command]
async fn set_cleaned(app: AppHandle, state: State<'_, AppState>, uids: Vec<String>, done: bool) -> Result<usize, String> {
    with_core(&app, &state, |core| core.set_cleaned(uids, done))
}

/// كل الأشخاص والصفحات (للبحث بالاسم)
#[tauri::command]
async fn people(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    with_core(&app, &state, |core| {
        let mut p = core.model()?.people(false);
        p.truncate(5000);
        serde_json::to_value(p).map_err(|e| e.to_string())
    })
}

#[derive(Serialize)]
struct FeedbackInfo {
    words: Vec<String>,
    dismissed: usize,
    hidden: usize,
}

/// زر "إنذار غلط": action = dismiss/undismiss (uid+label) أو except/unexcept (word) أو reset_dismissed أو get
#[tauri::command]
async fn risk_feedback(
    app: AppHandle,
    state: State<'_, AppState>,
    action: String,
    uid: Option<String>,
    label: Option<String>,
    word: Option<String>,
) -> Result<FeedbackInfo, String> {
    with_core(&app, &state, |core| {
        core.risk_feedback(&action, uid.as_deref().unwrap_or(""), label.as_deref().unwrap_or(""), word.as_deref().unwrap_or(""))
    })
}

#[tauri::command]
async fn save_ui(app: AppHandle, state: State<'_, AppState>, ui: Value) -> Result<(), String> {
    with_core(&app, &state, |core| core.store.set_meta("ui", &ui.to_string()))
}

#[tauri::command]
async fn export_csv(app: AppHandle, state: State<'_, AppState>, labels: UiLabels) -> Result<Option<String>, String> {
    let content = with_core(&app, &state, |core| Ok(core.model()?.csv(&labels.csv)))?;
    let Some(target) = app
        .dialog()
        .file()
        .set_title(&labels.save_title)
        .set_file_name(&labels.csv_name)
        .add_filter("CSV", &["csv"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = target.into_path().map_err(|e| e.to_string())?;
    fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
async fn insights(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    with_core(&app, &state, |core| serde_json::to_value(core.model()?.insights()).map_err(|e| e.to_string()))
}

/// تصدير كل القرارات لملف JSON (لنقلها لجهاز تاني أو كنسخة)
#[tauri::command]
async fn export_marks(app: AppHandle, state: State<'_, AppState>, labels: UiLabels) -> Result<Option<String>, String> {
    let data = with_core(&app, &state, |core| core.store.export_marks())?;
    let name = format!("fb-analyzer-{}.json", Local::now().format("%Y-%m-%d"));
    let Some(target) = app.dialog().file().set_title(&labels.save_title).set_file_name(&name).add_filter("JSON", &["json"]).blocking_save_file()
    else {
        return Ok(None);
    };
    let path = target.into_path().map_err(|e| e.to_string())?;
    fs::write(&path, serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// استيراد قرارات من ملف JSON: بتنضاف كخطوة وحدة (فيك ترجعها بـ Ctrl+Z)
#[tauri::command]
async fn import_marks(app: AppHandle, state: State<'_, AppState>, labels: UiLabels) -> Result<Option<usize>, String> {
    let Some(src) = app.dialog().file().set_title(&labels.pick_title).add_filter("JSON", &["json"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = src.into_path().map_err(|e| e.to_string())?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("الملف مش JSON صالح: {e}"))?;
    let marks = v.get("marks").and_then(Value::as_object).ok_or("الملف ما فيه قرارات (marks)")?;
    let changes: Vec<(String, Option<String>)> = marks
        .iter()
        .filter_map(|(k, m)| m.as_str().filter(|m| matches!(*m, "del" | "arc" | "keep")).map(|m| (k.clone(), Some(m.to_string()))))
        .collect();
    with_core(&app, &state, |core| {
        core.safety_backup();
        core.change(changes)
    })
    .map(Some)
}

#[derive(Serialize)]
struct RulesInfo {
    json: String,
    custom: bool,
}

/// القواعد الحالية (المعدّلة إذا في، وإلا المدمجة)
#[tauri::command]
fn get_rules(app: AppHandle) -> Result<RulesInfo, String> {
    let custom = data_dir(&app)?.join("rules.json");
    Ok(match fs::read_to_string(&custom) {
        Ok(json) => RulesInfo { json, custom: true },
        Err(_) => RulesInfo { json: DEFAULT_RULES.into(), custom: false },
    })
}

/// بيحفظ قواعد معدّلة بعد ما يتأكد إنها صالحة، والبرنامج بيعيد التحليل.
/// منبدّل المحرّك بس: الاتصال بقاعدة البيانات بيضل نفسه (ما منسكّرها ومنفتحها من جديد).
#[tauri::command]
async fn save_rules(app: AppHandle, state: State<'_, AppState>, json: String) -> Result<(), String> {
    let engine = Engine::new(&json)?;
    let dir = data_dir(&app)?;
    with_core(&app, &state, |core| {
        core.safety_backup();
        fs::write(dir.join("rules.json"), &json).map_err(|e| e.to_string())?;
        core.use_engine(engine, true);
        log::info("انحفظت قواعد معدّلة");
        Ok(())
    })
}

/// رجوع للقواعد المدمجة
#[tauri::command]
async fn reset_rules(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let dir = data_dir(&app)?;
    with_core(&app, &state, |core| {
        core.safety_backup();
        let _ = fs::remove_file(dir.join("rules.json"));
        core.use_engine(Engine::new(DEFAULT_RULES)?, false);
        log::info("رجوع للقواعد الأصلية");
        Ok(())
    })
}

#[tauri::command]
async fn list_backups(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<store::BackupInfo>, String> {
    with_core(&app, &state, |core| Ok(store::list_backups(&core.backups)))
}

/// استرجاع من نسخة احتياطية (لازم تكون من قائمة النسخ)
#[tauri::command]
async fn restore_backup(app: AppHandle, state: State<'_, AppState>, name: String) -> Result<usize, String> {
    with_core(&app, &state, |core| {
        let b = store::list_backups(&core.backups).into_iter().find(|b| b.name == name).ok_or("ما لقيت النسخة")?;
        core.restore(Path::new(&b.path))
    })
}

#[tauri::command]
async fn backup_now(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    with_core(&app, &state, |core| {
        let p = core.store.backup_now(&core.backups, "manual", BACKUPS_KEPT)?;
        log::info(&format!("نسخة يدوية: {}", p.display()));
        Ok(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    })
}

/// تجاهل اقتراح الاسترجاع: منكمّل بقاعدة فاضية (ومنطق Anas بيرجّع القرارات المبدئية)
#[tauri::command]
async fn dismiss_recovery(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    with_core(&app, &state, |core| {
        log::info("تجاهل الاسترجاع");
        core.recovery = None;
        core.model = None;
        core.error = None;
        Ok(())
    })
}

/// لون شريط العنوان يتبع مظهر البرنامج ("" = حسب ويندوز)
#[tauri::command]
fn set_window_theme(window: tauri::WebviewWindow, theme: String) -> Result<(), String> {
    let t = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(t).map_err(|e| e.to_string())
}

/// عنوان النافذة باللغة المختارة
#[tauri::command]
fn set_window_title(window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    window.set_title(&format!("{title} {VERSION}")).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(None)))
        // الصور من جوّا الـ ZIP: http://media.localhost/<المسار>
        .register_asynchronous_uri_scheme_protocol("media", |_ctx, request, responder| {
            let uri = percent_decode(request.uri().path().trim_start_matches('/'));
            std::thread::spawn(move || {
                let res = match media_bytes(&uri) {
                    Some((bytes, mime)) => tauri::http::Response::builder()
                        .header("Content-Type", mime)
                        .header("Cache-Control", "max-age=86400")
                        .body(bytes),
                    None => tauri::http::Response::builder().status(404).body(Vec::new()),
                };
                responder.respond(res.unwrap());
            });
        })
        .invoke_handler(tauri::generate_handler![
            init, open_zip, query, set_mark, bulk_mark, apply_logic, undo, save_ui, export_csv, set_window_theme,
            set_window_title, insights, export_marks, import_marks, get_rules, save_rules, reset_rules,
            list_backups, restore_backup, backup_now, dismiss_recovery, risk_feedback, lock, set_cleaned, people, open_url
        ])
        .setup(|app| {
            log::init(&app.path().app_data_dir()?);
            load_decisions(&app.path().app_data_dir()?);
            log::info(&format!("تشغيل محلل فيسبوك {VERSION}"));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(format!("محلل فيسبوك {VERSION}"))
                .inner_size(1280.0, 860.0)
                .min_inner_size(820.0, 560.0)
                .center()
                // شريط العنوان مرسوم بالواجهة (ui/js/titlebar.js) بدل شريط ويندوز
                .decorations(false)
                .shadow(true)
                .additional_browser_args(OFFLINE_ARGS)
                // بدون نت: ممنوع الانتقال لأي صفحة برا البرنامج
                .on_navigation(|url| url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri")
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_facebook_links_open() {
        for ok in [
            "https://www.facebook.com/reel/1497725148900820/?comment_id=1&reply_comment_id=2",
            "https://m.facebook.com/story.php?story_fbid=1&id=2",
            "https://facebook.com/me/allactivity",
        ] {
            assert!(facebook_url(ok).is_some(), "{ok}");
        }
        for bad in [
            "http://www.facebook.com/x",
            "https://evil.com/facebook.com",
            "https://facebook.com.evil.com/x",
            "https://notfacebook.com/x",
            "https://www.facebook.com/x\" & calc",
            "https://www.facebook.com/a b",
            "file:///C:/Windows/system32/calc.exe",
            "https://www.facebook.com@evil.com/",
        ] {
            assert!(facebook_url(bad).is_none(), "{bad}");
        }
    }

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fb-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    /// القاعدة بتنفضى (متل يلي صار)، والبرنامج لازم يكتشف ويرجّع من النسخة
    #[test]
    fn detects_empty_db_and_restores_from_backup() {
        let dir = tmp_dir("recover");
        let set = |u: &str, v: Option<&str>| (u.to_string(), v.map(String::from));
        {
            let mut core = Core::open(&dir).unwrap();
            assert!(core.recovery.is_none(), "أول مرة ما في شي يرجع");
            core.store.apply(&HashMap::new(), &[set("a", Some("del")), set("b", Some("keep"))], false).unwrap();
            core.store.set_meta("last_zip", "C:/x.zip").unwrap();
            core.store.backup_now(&core.backups, "manual", BACKUPS_KEPT).unwrap();
            // المسح
            let cur = core.store.marks().unwrap();
            core.store.apply(&cur, &[set("a", None), set("b", None)], false).unwrap();
            core.store.set_meta("last_zip", "").unwrap();
        }
        let mut core = Core::open(&dir).unwrap();
        let rec = core.recovery.clone().expect("لازم يقترح الاسترجاع");
        assert_eq!(rec.marks, 2);
        assert_eq!(store::list_backups(&core.backups).iter().filter(|b| b.kind == "daily").count(), 0, "ما منعمل نسخة يومية من قاعدة فاضية");
        assert_eq!(core.restore(Path::new(&rec.path)).unwrap(), 2);
        let m = core.store.marks().unwrap();
        assert_eq!((m.get("a").map(String::as_str), m.get("b").map(String::as_str)), (Some("del"), Some("keep")));
        assert!(core.recovery.is_none());
        // الاسترجاع خطوة وحدة بترجع بـ Ctrl+Z
        core.store.undo().unwrap();
        assert!(core.store.marks().unwrap().is_empty());
        let auto = store::list_backups(&core.backups).into_iter().filter(|b| b.kind == "auto").count();
        assert_eq!(auto, 1, "نسخة تلقائية قبل الاسترجاع");
        let _ = fs::remove_dir_all(&dir);
    }
}