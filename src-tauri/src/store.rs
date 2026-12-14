//! التخزين بـ SQLite: القرارات، سجل التغييرات (للتراجع)، الإعدادات، وكاش التحليل.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::crypto::{self, Key};
use crate::engine::Item;

const SCHEMA_VERSION: i64 = 1;
/// كم خطوة تراجع منحتفظ فيها
const HISTORY_BATCHES: i64 = 500;
/// كم تنزيل (ZIP) منحتفظ فيه للمقارنة ومعرفة شو انحذف
const IMPORTS_KEPT: i64 = 3;

pub struct Store {
    db: Connection,
    /// مفتاح القفل: إذا موجود، نصوص التحليل (جدول items) بتنحفظ مشفّرة
    key: Option<Key>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn err(e: rusqlite::Error) -> String {
    format!("خطأ بقاعدة البيانات: {e}")
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let db = Connection::open(path).map_err(err)?;
        // secure_delete: يلي بينمسح بيتصفّر عالقرص (ما بيضل نص قديم بالصفحات الفاضية)
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;")
            .map_err(err)?;
        let s = Store { db, key: None };
        s.migrate()?;
        Ok(s)
    }

    /// ترقية البنية خطوة خطوة حسب رقم الإصدار
    fn migrate(&self) -> Result<(), String> {
        let v: i64 = self.db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        if v > SCHEMA_VERSION {
            return Err("قاعدة البيانات من نسخة أحدث من البرنامج. حدّث البرنامج.".into());
        }
        if v < 1 {
            self.db
                .execute_batch(
                    "BEGIN;
                     CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                     CREATE TABLE imports(
                         id INTEGER PRIMARY KEY,
                         path TEXT NOT NULL,
                         cache_key TEXT NOT NULL UNIQUE,
                         imported_at INTEGER NOT NULL,
                         item_count INTEGER NOT NULL);
                     CREATE TABLE items(
                         import_id INTEGER NOT NULL REFERENCES imports(id) ON DELETE CASCADE,
                         pos INTEGER NOT NULL,
                         uid TEXT NOT NULL,
                         data TEXT NOT NULL,
                         PRIMARY KEY(import_id, pos));
                     CREATE INDEX items_uid ON items(uid);
                     CREATE TABLE marks(uid TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL);
                     CREATE TABLE history(
                         id INTEGER PRIMARY KEY,
                         batch INTEGER NOT NULL,
                         at INTEGER NOT NULL,
                         uid TEXT NOT NULL,
                         old TEXT,
                         new TEXT);
                     CREATE INDEX history_batch ON history(batch);
                     PRAGMA user_version=1;
                     COMMIT;",
                )
                .map_err(err)?;
        }
        Ok(())
    }

    /// نسخة احتياطية لملف: فيها القرارات والسجل والإعدادات؛ كاش التحليل منشيله لأنه بينعاد بناؤه من الـ ZIP.
    fn backup_to(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("tmp");
        let _ = fs::remove_file(&tmp);
        self.db.execute("VACUUM INTO ?", [tmp.to_string_lossy()]).map_err(err)?;
        Connection::open(&tmp)
            .and_then(|b| b.execute_batch("DELETE FROM items; DELETE FROM imports; PRAGMA journal_mode=DELETE; VACUUM;"))
            .map_err(err)?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// نسخة احتياطية مرة باليوم بمجلد `dir`، ومنخلّي آخر `keep` نسخ بس
    pub fn backup_daily(&self, dir: &Path, keep: usize) -> Result<Option<PathBuf>, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("fb-analyzer-{}.db", chrono::Local::now().format("%Y-%m-%d")));
        let made = if path.exists() {
            None
        } else {
            self.backup_to(&path)?;
            Some(path)
        };
        prune_backups(dir, keep);
        Ok(made)
    }

    /// نسخة فورية (قبل عملية حساسة، أو بطلب منك). `tag`: auto أو manual
    pub fn backup_now(&self, dir: &Path, tag: &str, keep: usize) -> Result<PathBuf, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("fb-analyzer-{}-{tag}.db", chrono::Local::now().format("%Y-%m-%d-%H%M%S")));
        self.backup_to(&path)?;
        prune_backups(dir, keep);
        Ok(path)
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, String> {
        self.db.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0)).optional().map_err(err)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.db
            .execute("INSERT INTO meta(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value])
            .map(|_| ())
            .map_err(err)
    }

    pub fn del_meta(&self, key: &str) -> Result<(), String> {
        self.db.execute("DELETE FROM meta WHERE key=?", [key]).map(|_| ()).map_err(err)
    }

    pub fn marks(&self) -> Result<HashMap<String, String>, String> {
        let mut st = self.db.prepare("SELECT uid, value FROM marks").map_err(err)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }

    /// بيغيّر مجموعة قرارات بخطوة وحدة (بتنحسب Ctrl+Z وحدة). None = امسح القرار.
    /// `record=false` للتعبئة الأولى (ما بتدخل بالسجل)
    pub fn apply(
        &mut self,
        current: &HashMap<String, String>,
        changes: &[(String, Option<String>)],
        record: bool,
    ) -> Result<usize, String> {
        let tx = self.db.transaction().map_err(err)?;
        let batch: i64 = tx.query_row("SELECT COALESCE(MAX(batch),0)+1 FROM history", [], |r| r.get(0)).map_err(err)?;
        let at = now();
        let mut n = 0;
        for (uid, new) in changes {
            let old = current.get(uid);
            if old == new.as_ref() {
                continue;
            }
            n += 1;
            match new {
                Some(v) => tx.execute(
                    "INSERT INTO marks(uid,value,updated_at) VALUES(?1,?2,?3)
                     ON CONFLICT(uid) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                    params![uid, v, at],
                ),
                None => tx.execute("DELETE FROM marks WHERE uid=?", [uid]),
            }
            .map_err(err)?;
            if record {
                tx.execute("INSERT INTO history(batch,at,uid,old,new) VALUES(?,?,?,?,?)", params![batch, at, uid, old, new])
                    .map_err(err)?;
            }
        }
        if record {
            tx.execute("DELETE FROM history WHERE batch <= ?", [batch - HISTORY_BATCHES]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
        Ok(n)
    }

    /// بيرجّع آخر خطوة. بيرجع التغييرات يلي انعملت (لتحديث الذاكرة)
    pub fn undo(&mut self) -> Result<Vec<(String, Option<String>)>, String> {
        let tx = self.db.transaction().map_err(err)?;
        let Some(batch): Option<i64> = tx.query_row("SELECT MAX(batch) FROM history", [], |r| r.get(0)).map_err(err)? else {
            return Ok(Vec::new());
        };
        let back: Vec<(String, Option<String>)> = {
            let mut st = tx.prepare("SELECT uid, old FROM history WHERE batch=? ORDER BY id DESC").map_err(err)?;
            let rows = st.query_map([batch], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
            rows.collect::<Result<_, _>>().map_err(err)?
        };
        let at = now();
        for (uid, old) in &back {
            match old {
                Some(v) => tx.execute(
                    "INSERT INTO marks(uid,value,updated_at) VALUES(?1,?2,?3)
                     ON CONFLICT(uid) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                    params![uid, v, at],
                ),
                None => tx.execute("DELETE FROM marks WHERE uid=?", [uid]),
            }
            .map_err(err)?;
        }
        tx.execute("DELETE FROM history WHERE batch=?", [batch]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(back)
    }

    /// عناصر محفوظة من تحليل سابق لنفس الملف بنفس القواعد: (رقم التحليل، العناصر)
    pub fn cached_items(&self, cache_key: &str) -> Result<Option<(i64, Vec<Item>)>, String> {
        let Some(id): Option<i64> =
            self.db.query_row("SELECT id FROM imports WHERE cache_key=?", [cache_key], |r| r.get(0)).optional().map_err(err)?
        else {
            return Ok(None);
        };
        let mut st = self.db.prepare("SELECT data FROM items WHERE import_id=? ORDER BY pos").map_err(err)?;
        let rows = st.query_map([id], |r| r.get::<_, String>(0)).map_err(err)?;
        let mut items = Vec::new();
        for data in rows {
            match self.decode(&data.map_err(err)?) {
                Some(it) => items.push(it),
                None => return Ok(None), // كاش تالف (أو مشفّر بمفتاح تاني): منعيد التحليل
            }
        }
        Ok(Some((id, items)))
    }

    fn decode(&self, data: &str) -> Option<Item> {
        if crypto::is_sealed(data) {
            serde_json::from_str(&crypto::open(self.key.as_ref()?, data)?).ok()
        } else {
            serde_json::from_str(data).ok()
        }
    }

    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    /// مفتاح للقراءة والكتابة بدون ما يتغيّر شي بالقاعدة (بعد فتح القفل)
    pub fn use_key(&mut self, key: Option<Key>) {
        self.key = key;
    }

    /// بيعيد حفظ كل الكاش بالمفتاح الجديد (None = بدون تشفير). يلي ما بينقرا بينمسح (بينعاد تحليله).
    /// بعدها VACUUM لحتى ما يضل ولا نسخة قديمة من النصوص بالملف.
    pub fn reseal_all(&mut self, new: Option<Key>) -> Result<(), String> {
        let rows: Vec<(i64, i64, String)> = {
            let mut st = self.db.prepare("SELECT import_id, pos, data FROM items").map_err(err)?;
            let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?;
            r.collect::<Result<_, _>>().map_err(err)?
        };
        let decoded: Vec<(i64, i64, Option<Item>)> = rows.into_iter().map(|(i, p, d)| (i, p, self.decode(&d))).collect();
        self.key = new;
        let mut bad: Vec<i64> = Vec::new();
        let tx = self.db.transaction().map_err(err)?;
        {
            let mut up = tx.prepare("UPDATE items SET data=? WHERE import_id=? AND pos=?").map_err(err)?;
            for (imp, pos, it) in &decoded {
                match it {
                    Some(it) => {
                        let json = serde_json::to_string(it).map_err(|e| e.to_string())?;
                        let data = match &self.key {
                            Some(k) => crypto::seal(k, &json),
                            None => json,
                        };
                        up.execute(params![data, imp, pos]).map_err(err)?;
                    }
                    None => bad.push(*imp),
                }
            }
        }
        bad.sort();
        bad.dedup();
        for id in bad {
            tx.execute("DELETE FROM imports WHERE id=?", [id]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
        self.compact()
    }

    /// بيمسح كاش التحليل كله (القرارات بتضل). للقفل المنسي.
    pub fn clear_cache(&mut self) -> Result<(), String> {
        self.db.execute("DELETE FROM imports", []).map_err(err)?;
        self.compact()
    }

    fn compact(&self) -> Result<(), String> {
        self.db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);").map_err(err)
    }

    /// العناصر يلي علّمتها للحذف/الأرشيف وكانت موجودة بتنزيل سابق بس مش موجودة بالحالي:
    /// يعني انحذفت (أو انأرشفت) فعلاً من فيسبوك.
    /// منتجاهل يلي أحدث من آخر عنصر بالتنزيل الحالي، لأنه ما منقدر نحكم عليهن.
    pub fn gone_items(&self, current: i64, newest_ts: i64) -> Result<Vec<Item>, String> {
        let mut st = self
            .db
            .prepare(
                "SELECT i.data FROM items i JOIN marks m ON m.uid = i.uid
                 WHERE i.import_id != ?1 AND m.value IN ('del','arc')
                   AND i.uid NOT IN (SELECT uid FROM items WHERE import_id = ?1)
                 GROUP BY i.uid",
            )
            .map_err(err)?;
        let rows = st.query_map([current], |r| r.get::<_, String>(0)).map_err(err)?;
        let mut out = Vec::new();
        for data in rows {
            if let Some(it) = self.decode(&data.map_err(err)?) {
                if it.ts <= newest_ts {
                    out.push(it);
                }
            }
        }
        Ok(out)
    }

    /// بيحفظ نتيجة التحليل. منخلّي آخر `IMPORTS_KEPT` تنزيلات لنقدر نقارن ونعرف شو انحذف
    pub fn save_import(&mut self, path: &str, cache_key: &str, items: &[Item]) -> Result<i64, String> {
        let tx = self.db.transaction().map_err(err)?;
        tx.execute("DELETE FROM imports WHERE cache_key=?", [cache_key]).map_err(err)?;
        tx.execute(
            "DELETE FROM imports WHERE id NOT IN (SELECT id FROM imports ORDER BY imported_at DESC, id DESC LIMIT ?)",
            [IMPORTS_KEPT - 1],
        )
        .map_err(err)?;
        tx.execute(
            "INSERT INTO imports(path,cache_key,imported_at,item_count) VALUES(?,?,?,?)",
            params![path, cache_key, now(), items.len() as i64],
        )
        .map_err(err)?;
        let id = tx.last_insert_rowid();
        {
            let mut st = tx.prepare("INSERT INTO items(import_id,pos,uid,data) VALUES(?,?,?,?)").map_err(err)?;
            for (i, it) in items.iter().enumerate() {
                let data = match &self.key {
                    Some(k) => crypto::seal(k, &serde_json::to_string(it).map_err(|e| e.to_string())?),
                    None => serde_json::to_string(it).map_err(|e| e.to_string())?,
                };
                st.execute(params![id, i as i64, it.uid, data]).map_err(err)?;
            }
        }
        tx.commit().map_err(err)?;
        Ok(id)
    }

    pub fn import_count(&self) -> Result<i64, String> {
        self.db.query_row("SELECT COUNT(*) FROM imports", [], |r| r.get(0)).map_err(err)
    }

    /// كل القرارات (للتصدير)
    pub fn export_marks(&self) -> Result<serde_json::Value, String> {
        let marks = self.marks()?;
        Ok(serde_json::json!({ "app": "fb-analyzer", "exported_at": now(), "marks": marks }))
    }
}

fn backup_files(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    let mut v: Vec<(PathBuf, SystemTime)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("fb-analyzer-") && n.ends_with(".db")
        })
        .map(|e| (e.path(), e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH)))
        .collect();
    v.sort_by_key(|x| x.1);
    v
}

/// منخلّي آخر `keep` نسخ (حسب وقت الحفظ)
fn prune_backups(dir: &Path, keep: usize) {
    let files = backup_files(dir);
    for (p, _) in files.iter().take(files.len().saturating_sub(keep)) {
        let _ = fs::remove_file(p);
    }
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct BackupInfo {
    pub name: String,
    pub path: String,
    /// وقت الحفظ (ثواني)
    pub at: i64,
    pub marks: usize,
    /// daily أو auto أو manual
    pub kind: String,
}

/// محتوى نسخة احتياطية: القرارات، آخر ملف، إعدادات الواجهة
pub struct BackupData {
    pub marks: HashMap<String, String>,
    pub last_zip: Option<String>,
    pub ui: Option<String>,
}

pub fn read_backup(path: &Path) -> Result<BackupData, String> {
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
    let marks = {
        let mut st = db.prepare("SELECT uid, value FROM marks").map_err(err)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<Result<HashMap<String, String>, _>>().map_err(err)?
    };
    let meta = |k: &str| db.query_row("SELECT value FROM meta WHERE key=?", [k], |r| r.get(0)).optional().map_err(err);
    Ok(BackupData { last_zip: meta("last_zip")?, ui: meta("ui")?, marks })
}

/// كل النسخ الاحتياطية، الأحدث أولاً (النسخ التالفة منتجاهلها)
pub fn list_backups(dir: &Path) -> Vec<BackupInfo> {
    let mut out: Vec<BackupInfo> = backup_files(dir)
        .into_iter()
        .filter_map(|(p, t)| {
            let data = read_backup(&p).ok()?;
            let name = p.file_name()?.to_string_lossy().to_string();
            let kind = if name.ends_with("-auto.db") {
                "auto"
            } else if name.ends_with("-manual.db") {
                "manual"
            } else {
                "daily"
            };
            Some(BackupInfo {
                at: t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0),
                marks: data.marks.len(),
                path: p.to_string_lossy().to_string(),
                kind: kind.into(),
                name,
            })
        })
        .collect();
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        let p = std::env::temp_dir().join(format!("fb-analyzer-test-{}-{:?}.db", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_file(&p);
        Store::open(&p).unwrap()
    }

    #[test]
    fn marks_and_undo() {
        let mut s = store();
        let set = |u: &str, v: Option<&str>| (u.to_string(), v.map(String::from));
        s.apply(&s.marks().unwrap(), &[set("a", Some("del")), set("b", Some("keep"))], true).unwrap();
        s.apply(&s.marks().unwrap(), &[set("a", Some("arc")), set("b", None)], true).unwrap();
        let m = s.marks().unwrap();
        assert_eq!(m.get("a").map(String::as_str), Some("arc"));
        assert!(!m.contains_key("b"));
        s.undo().unwrap();
        let m = s.marks().unwrap();
        assert_eq!(m.get("a").map(String::as_str), Some("del"));
        assert_eq!(m.get("b").map(String::as_str), Some("keep"));
        s.undo().unwrap();
        assert!(s.marks().unwrap().is_empty());
        assert!(s.undo().unwrap().is_empty(), "ما في شي يرجع");
    }

    #[test]
    fn daily_backup_keeps_marks_and_prunes() {
        let mut s = store();
        let item = crate::engine::Item {
            uid: "u1".into(),
            kind: "منشور".into(),
            date: String::new(),
            ts: 1,
            action: String::new(),
            text: "نص".into(),
            link: String::new(),
            tags: vec![],
            where_: String::new(),
            risk: vec![],
            cl: "K".into(),
            clw: String::new(),
            ..Default::default()
        };
        s.save_import("x.zip", "k", &[item]).unwrap();
        s.apply(&HashMap::new(), &[("u1".into(), Some("del".into()))], true).unwrap();
        let dir = std::env::temp_dir().join(format!("fb-backup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for d in 1..=9 {
            fs::write(dir.join(format!("fb-analyzer-2000-01-0{d}.db")), b"old").unwrap();
        }
        let made = s.backup_daily(&dir, 7).unwrap().expect("انعملت نسخة");
        assert!(s.backup_daily(&dir, 7).unwrap().is_none(), "مرة وحدة باليوم");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 7, "آخر 7 بس");
        let b = Connection::open(&made).unwrap();
        let mark: String = b.query_row("SELECT value FROM marks WHERE uid='u1'", [], |r| r.get(0)).unwrap();
        assert_eq!(mark, "del");
        let items: i64 = b.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0)).unwrap();
        assert_eq!(items, 0, "الكاش مش بالنسخة");
    }

    #[test]
    fn locked_cache_is_encrypted_on_disk() {
        let p = std::env::temp_dir().join(format!("fb-analyzer-lock-{}.db", std::process::id()));
        let _ = fs::remove_file(&p);
        let mut s = Store::open(&p).unwrap();
        let it = |uid: &str| crate::engine::Item { uid: uid.into(), ts: 1, text: "سرّ خاص جداً zzsecretzz".into(), ..Default::default() };
        s.save_import("a.zip", "k1", &[it("a"), it("b")]).unwrap();
        s.apply(&HashMap::new(), &[("a".into(), Some("del".into()))], true).unwrap();
        // تفعيل القفل: الموجود بيتشفّر
        let key = crypto::derive("pw", b"0123456789abcdef", 1000);
        s.reseal_all(Some(key.clone())).unwrap();
        s.save_import("b.zip", "k2", &[it("c")]).unwrap();
        drop(s);
        let raw = fs::read(&p).unwrap();
        let needle = "zzsecretzz".as_bytes();
        assert!(!raw.windows(needle.len()).any(|w| w == needle), "ما في نص مكشوف بالملف");
        // بدون مفتاح: الكاش ما بينقرا (بينعاد التحليل)، والقرارات موجودة
        let mut s = Store::open(&p).unwrap();
        assert!(s.cached_items("k1").unwrap().is_none());
        assert_eq!(s.marks().unwrap().len(), 1);
        // بمفتاح غلط: نفس الشي
        s.use_key(Some(crypto::derive("غلط", b"0123456789abcdef", 1000)));
        assert!(s.cached_items("k1").unwrap().is_none());
        // بالمفتاح الصح كلشي رجع
        s.use_key(Some(key));
        assert_eq!(s.cached_items("k1").unwrap().unwrap().1[0].text, "سرّ خاص جداً zzsecretzz");
        assert_eq!(s.cached_items("k2").unwrap().unwrap().1.len(), 1);
        // شيل القفل: بيرجع نص عادي
        s.reseal_all(None).unwrap();
        assert_eq!(s.cached_items("k1").unwrap().unwrap().1.len(), 2);
        // نسيان كلمة السر: الكاش بينمسح والقرارات بتضل
        s.clear_cache().unwrap();
        assert_eq!(s.import_count().unwrap(), 0);
        assert_eq!(s.marks().unwrap().len(), 1);
        drop(s);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn gone_items_between_exports() {
        let mut s = store();
        let it = |uid: &str, ts: i64| crate::engine::Item { uid: uid.into(), ts, ..Default::default() };
        // التنزيل القديم فيه a,b,c و الجديد فيه b بس (+ d أحدث)
        let old = s.save_import("old.zip", "k1", &[it("a", 1), it("b", 2), it("c", 3), it("late", 99)]).unwrap();
        let set = |u: &str, v: &str| (u.to_string(), Some(v.to_string()));
        s.apply(&HashMap::new(), &[set("a", "del"), set("b", "del"), set("c", "keep"), set("late", "arc")], true).unwrap();
        let new = s.save_import("new.zip", "k2", &[it("b", 2), it("d", 50)]).unwrap();
        let gone: Vec<String> = s.gone_items(new, 50).unwrap().into_iter().map(|i| i.uid).collect();
        assert_eq!(gone, ["a"], "a انحذف؛ b لسا موجود؛ c مش معلّم للحذف؛ late أحدث من التنزيل الجديد");
        assert!(s.gone_items(old, 99).unwrap().is_empty());
        assert_eq!(s.import_count().unwrap(), 2);
    }

    /// فحص يدوي لقاعدة حقيقية: FB_DB=<المسار> cargo test dump_db -- --ignored --nocapture
    #[test]
    #[ignore]
    fn dump_db() {
        let p = std::env::var("FB_DB").unwrap();
        let db = Connection::open_with_flags(&p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        for q in ["SELECT COUNT(*) FROM marks", "SELECT COUNT(*) FROM imports", "SELECT COUNT(*) FROM items", "SELECT COUNT(*) FROM history", "PRAGMA user_version"] {
            let n: i64 = db.query_row(q, [], |r| r.get(0)).unwrap();
            eprintln!("{q}: {n}");
        }
        let mut st = db.prepare("SELECT key, substr(value,1,80) FROM meta").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap() {
            eprintln!("meta {:?}", r.unwrap());
        }
    }

    #[test]
    fn meta_roundtrip() {
        let s = store();
        assert_eq!(s.meta("x").unwrap(), None);
        s.set_meta("x", "1").unwrap();
        s.set_meta("x", "2").unwrap();
        assert_eq!(s.meta("x").unwrap().as_deref(), Some("2"));
    }
}
