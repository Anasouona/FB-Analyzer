//! قراءة تنزيل فيسبوك ("Download your information") بكل صيغه:
//! - JSON وHTML (نفس المجلدات، بس .html بدل .json)
//! - المجلدات القديمة (posts/، comments/، messages/inbox/ بالجذر) والجديدة
//!   (your_activity_across_facebook/، your_facebook_activity/)
//! - تنزيل مقسوم لكذا ملف ZIP، أو ZIP محطوط جوّا مجلد زيادة
//! - لغات الواجهة: أسماء الملفات دايماً إنكليزي، بس التواريخ بـ HTML بتكون بلغة الحساب
//!
//! الناتج دايماً RawExport بنفس شكل JSON، فالمحرّك بيشتغل عليه متل ما هو.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{json, Value};

use crate::engine::RawExport;

// ===================== تصنيف الملفات =====================

/// شو نوع الملف جوّا التنزيل
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// your_posts_N / your_posts__check_ins__photos_and_videos_N (الرقم للترتيب)
    Posts(u32),
    /// comments.json بمجلد comments أو comments_and_reactions
    Comments,
    /// likes_and_reactions_N، أو posts_and_comments (القديم): قائمة تفاعلات
    ReactionsOld(u32),
    /// likes_and_reactions.json (الصيغة الجديدة: label_values)
    ReactionsNew,
    /// messages/**/message_N
    Messages,
    /// منشورات وكومنتات المجموعات
    Groups,
    /// profile_information.json: منه منعرف اسم صاحب الحساب
    Profile,
}

/// (النوع، هل هو HTML) أو None إذا الملف ما بيهمنا
pub fn classify_entry(name: &str) -> Option<(Part, bool)> {
    let lower = name.replace('\\', "/").to_lowercase();
    let segs: Vec<&str> = lower.split('/').filter(|s| !s.is_empty()).collect();
    let (base, dirs) = segs.split_last()?;
    // تنزيل إنستغرام فيه نفس أسماء ملفات الرسائل: منتجاهله
    if dirs.iter().any(|d| d.contains("instagram")) {
        return None;
    }
    let (stem, ext) = base.rsplit_once('.')?;
    let html = match ext {
        "json" => false,
        "html" | "htm" => true,
        _ => return None,
    };
    let parent = dirs.last().copied().unwrap_or("");
    // "x" ← 0، "x_7" ← 7، غير هيك None
    let num = |prefix: &str| -> Option<u32> {
        let r = stem.strip_prefix(prefix)?;
        if r.is_empty() {
            return Some(0);
        }
        r.strip_prefix('_')?.parse().ok()
    };
    if let Some(n) = num("your_posts__check_ins__photos_and_videos").or_else(|| num("your_posts")) {
        return Some((Part::Posts(n), html));
    }
    let reactions_dir = matches!(parent, "comments_and_reactions" | "likes_and_reactions" | "comments" | "reactions");
    if stem == "comments" && reactions_dir {
        return Some((Part::Comments, html));
    }
    if let Some(n) = num("likes_and_reactions") {
        return Some((if n == 0 { Part::ReactionsNew } else { Part::ReactionsOld(n) }, html));
    }
    if stem == "posts_and_comments" && reactions_dir {
        return Some((Part::ReactionsOld(0), html));
    }
    if dirs.contains(&"messages") && num("message").is_some() {
        return Some((Part::Messages, html));
    }
    if matches!(
        stem,
        "your_comments_in_groups" | "your_posts_in_groups" | "your_posts_and_comments_in_groups" | "group_posts_and_comments"
    ) {
        return Some((Part::Groups, html));
    }
    if stem == "profile_information" && !html {
        return Some((Part::Profile, false));
    }
    None
}

// ===================== التنزيل المقسوم =====================

/// اسم الملف بدون رقم الجزء/الكود العشوائي:
/// facebook-anas-05_12_2024-AbCdEf.zip و facebook-anas-05_12_2024-XyZ123.zip ← facebook-anas-05_12_2024
/// test-fb.zip و "test-fb (2).zip" ← test-fb
pub fn part_key(file_name: &str) -> String {
    static DATE: OnceLock<regex::Regex> = OnceLock::new();
    static TAIL: OnceLock<regex::Regex> = OnceLock::new();
    let date = DATE.get_or_init(|| regex::Regex::new(r"\d{1,2}[_-]\d{1,2}[_-]\d{4}|\d{4}[_-]\d{1,2}[_-]\d{1,2}").unwrap());
    let tail = TAIL.get_or_init(|| regex::Regex::new(r"(?:\s*\(\d+\)|[-_ .]?part[-_ ]?\d+|[-_]\d{1,3})+$").unwrap());
    let n = file_name.to_lowercase();
    let stem = n.strip_suffix(".zip").unwrap_or(&n);
    if let Some(m) = date.find(stem) {
        return stem[..m.end()].to_string();
    }
    tail.replace(stem, "").to_string()
}

/// أسماء ملفات البيانات يلي منعرفها جوّا ZIP (بدون ما نفك ضغط شي)
fn data_entries(zp: &Path) -> Option<HashSet<String>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zp).ok()?).ok()?;
    let mut out = HashSet::new();
    for i in 0..zip.len() {
        let Ok(e) = zip.by_index_raw(i) else { continue };
        let name = e.name().replace('\\', "/");
        if classify_entry(&name).is_some() {
            out.insert(name);
        }
    }
    Some(out)
}

/// كل أجزاء نفس التنزيل: الملف نفسه + يلي بنفس المجلد وإلهن نفس الاسم (بدون رقم الجزء).
/// الأجزاء الحقيقية ما بتتشارك ولا ملف بيانات؛ إذا تشاركوا فهنّ تنزيلين مختلفين، فما منخلطهن.
pub fn export_parts(path: &Path) -> Vec<PathBuf> {
    let mut out = vec![path.to_path_buf()];
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let key = part_key(name);
    let Some(dir) = path.parent() else { return out };
    let mut more: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            p != path && n.to_lowercase().ends_with(".zip") && part_key(n) == key
        })
        .collect();
    if more.is_empty() {
        return out;
    }
    more.sort();
    more.truncate(30);
    let mut seen = data_entries(path).unwrap_or_default();
    for p in more {
        let Some(names) = data_entries(&p) else { continue };
        if names.iter().any(|n| seen.contains(n)) {
            continue; // تنزيل تاني بنفس الاسم، مش جزء من هاد
        }
        seen.extend(names);
        out.push(p);
    }
    out
}

// ===================== القراءة =====================

/// شو لقينا بالملف (للرسالة إذا ما في شي منعرفه)
#[derive(Default)]
struct Inventory {
    top: BTreeSet<String>,
    json: usize,
    html: usize,
    zips: Vec<String>,
    media: usize,
    instagram: bool,
    entries: usize,
}

impl Inventory {
    fn add(&mut self, name: &str) {
        self.entries += 1;
        let lower = name.to_lowercase();
        let segs: Vec<&str> = name.split('/').filter(|s| !s.is_empty()).collect();
        if segs.len() > 1 {
            self.top.insert(format!("{}/", segs[0]));
        } else if let Some(s) = segs.first() {
            self.top.insert(s.to_string());
        }
        // المجلد التاني كمان (لما يكون في مجلد زيادة فوق)
        if segs.len() > 2 {
            self.top.insert(format!("{}/{}/", segs[0], segs[1]));
        }
        if lower.contains("instagram") {
            self.instagram = true;
        }
        match lower.rsplit('.').next().unwrap_or("") {
            "json" => self.json += 1,
            "html" | "htm" => self.html += 1,
            "zip" => self.zips.push(segs.last().unwrap_or(&"").to_string()),
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "mp4" | "mov" => self.media += 1,
            _ => {}
        }
    }

    fn error(&self, parts: usize) -> String {
        let mut top: Vec<&String> = self.top.iter().collect();
        top.truncate(12);
        let found = if self.entries == 0 {
            "الملف فاضي.".to_string()
        } else {
            format!(
                "لقيت {} ملف ({} JSON، {} HTML، {} صورة/فيديو) بهالمجلدات: {}",
                self.entries,
                self.json,
                self.html,
                self.media,
                top.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("، ")
            )
        };
        let hint = if !self.zips.is_empty() {
            format!(
                "\nجوّا الملف في ملفات ZIP تانية ({}). فك ضغطه وافتح الأجزاء نفسها (حطهن كلهن بنفس المجلد).",
                self.zips.iter().take(4).cloned().collect::<Vec<_>>().join("، ")
            )
        } else if self.instagram {
            "\nهاد شكله تنزيل إنستغرام، مش فيسبوك.".to_string()
        } else if self.media > 0 && self.json + self.html == 0 {
            format!(
                "\nهاد شكله جزء من تنزيل مقسوم فيه صور بس. حط كل الأجزاء بنفس المجلد بنفس الأسماء يلي نزلوا فيها (لقيت {parts} جزء)."
            )
        } else {
            String::new()
        };
        format!(
            "ما لقيت بيانات فيسبوك بهالملف.\n{found}\n\
             المتوقع: منشورات (your_posts_1 أو your_posts__check_ins__photos_and_videos_1)، \
             كومنتات (comments)، تفاعلات (likes_and_reactions)، أو رسائل (messages/inbox/…/message_1)، \
             بصيغة .json أو .html، جوّا your_facebook_activity/ أو your_activity_across_facebook/ أو مباشرة بالجذر.{hint}"
        )
    }
}

/// بيقرأ التنزيل (مع كل أجزائه). to_ts بيحوّل تواريخ HTML (توقيت الحساب المحلي) لـ unix
pub fn read_export(parts: &[PathBuf], to_ts: &dyn Fn(NaiveDateTime) -> i64) -> Result<RawExport, String> {
    let mut found: Vec<(Part, bool, String, String)> = Vec::new();
    let mut inv = Inventory::default();
    for (pi, zp) in parts.iter().enumerate() {
        let file = fs::File::open(zp).map_err(|e| format!("ما لقيت الملف ({}): {e}", zp.display()))?;
        let mut zip = match zip::ZipArchive::new(file) {
            Ok(z) => z,
            Err(e) if pi == 0 => return Err(format!("الملف مش ZIP صالح: {e}")),
            Err(_) => continue,
        };
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().replace('\\', "/");
            if entry.is_dir() {
                continue;
            }
            inv.add(&name);
            let Some((part, html)) = classify_entry(&name) else { continue };
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| format!("ما قدرت اقرأ {name}: {e}"))?;
            let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
            found.push((part, html, name, text));
        }
    }
    assemble(found, to_ts).map_err(|e| if e.is_empty() { inv.error(parts.len()) } else { e })
}

/// من الملفات المصنّفة لـ RawExport. خطأ فاضي = ما في شي منعرفه (المتصل بيكتب الرسالة)
pub fn assemble(mut found: Vec<(Part, bool, String, String)>, to_ts: &dyn Fn(NaiveDateTime) -> i64) -> Result<RawExport, String> {
    let mut raw = RawExport::default();
    let has_data = found.iter().any(|f| f.0 != Part::Profile);
    if !has_data {
        return Err(String::new());
    }
    found.sort_by(|a, b| {
        let n = |p: &Part| match p {
            Part::Posts(n) | Part::ReactionsOld(n) => *n,
            _ => 0,
        };
        n(&a.0).cmp(&n(&b.0)).then_with(|| a.2.cmp(&b.2))
    });
    let mut html_files: Vec<String> = Vec::new();
    let mut html_records = 0usize;
    let mut json_files = 0usize;
    for (part, html, name, text) in found {
        if !html {
            if part != Part::Profile {
                json_files += 1;
            }
            match part {
                Part::Posts(_) => raw.posts.push(text),
                Part::Comments if raw.comments.is_none() => raw.comments = Some(text),
                Part::Comments | Part::Groups => raw.extra.push(text),
                Part::ReactionsOld(_) => raw.reactions_old.push(text),
                Part::ReactionsNew if raw.reactions_new.is_none() => raw.reactions_new = Some(text),
                Part::ReactionsNew => raw.reactions_old.push(text),
                Part::Messages => raw.messages.push(text),
                Part::Profile => raw.profile = Some(text),
            }
            continue;
        }
        let dir = name.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let doc = html::parse(&text);
        let recs = html::records(&doc, dir, to_ts);
        html_files.push(name.clone());
        html_records += recs.len();
        let entry = |r: &html::Rec, key: &str| {
            let mut data = Vec::new();
            for m in &r.media {
                data.push(json!({"media": {"uri": m}}));
            }
            for l in &r.links {
                data.push(json!({"external_context": {"url": l}}));
            }
            let mut v = json!({"timestamp": r.ts, "title": r.title, "attachments": [{"data": data}]});
            if !r.body.is_empty() {
                v["data"] = match key {
                    "post" => json!([{"post": r.body}]),
                    _ => json!([{"comment": {"comment": r.body}}]),
                };
            }
            v
        };
        match part {
            Part::Posts(_) => {
                // منشور بدون عنوان: النص الوحيد هو المنشور
                let list: Vec<Value> = recs.iter().map(|r| entry(&r.single_as_body(), "post")).collect();
                raw.posts.push(Value::Array(list).to_string());
            }
            Part::Comments | Part::Groups => {
                let list: Vec<Value> = recs
                    .iter()
                    .map(|r| {
                        // بملف المجموعات في منشورات وكومنتات: "commented"/"replied" = كومنت
                        let is_post = part == Part::Groups && !html::looks_like_comment(&r.title);
                        entry(r, if is_post { "post" } else { "comment" })
                    })
                    .collect();
                let key = if part == Part::Comments { "comments_v2" } else { "group_posts_v2" };
                let s = json!({ key: list }).to_string();
                if part == Part::Comments && raw.comments.is_none() {
                    raw.comments = Some(s);
                } else {
                    raw.extra.push(s);
                }
            }
            Part::ReactionsOld(_) | Part::ReactionsNew => {
                let list: Vec<Value> = recs
                    .iter()
                    .map(|r| {
                        let mut v = json!({"timestamp": r.ts, "title": r.title});
                        if !r.kind.is_empty() {
                            v["data"] = json!([{"reaction": {"reaction": r.kind}}]);
                        }
                        v
                    })
                    .collect();
                raw.reactions_old.push(Value::Array(list).to_string());
            }
            Part::Messages => {
                let list: Vec<Value> = recs
                    .iter()
                    .map(|r| {
                        let mut v = json!({"sender_name": r.title, "timestamp_ms": r.ts * 1000, "content": r.body});
                        if !r.media.is_empty() {
                            v["photos"] = Value::Array(r.media.iter().map(|m| json!({"uri": m})).collect());
                        }
                        if let Some(l) = r.links.first() {
                            v["share"] = json!({"link": l});
                        }
                        v
                    })
                    .collect();
                let title = doc.page_title().unwrap_or_default();
                raw.messages.push(json!({"title": title, "messages": list}).to_string());
            }
            Part::Profile => {}
        }
    }
    // ملفات HTML موجودة بس ما قدرنا نقرأ منها ولا عنصر: الصيغة (أو صيغة التاريخ) مش معروفة
    if json_files == 0 && !html_files.is_empty() && html_records == 0 {
        html_files.truncate(4);
        return Err(format!(
            "لقيت ملفات فيسبوك بصيغة HTML بس ما قدرت اقرأ منها ولا عنصر (يمكن شكل الصفحة أو صيغة التاريخ جديدة):\n{}\n\
             جرّب تنزّل نسخة جديدة بصيغة JSON (Format: JSON) من فيسبوك.",
            html_files.join("\n")
        ));
    }
    Ok(raw)
}

// ===================== التواريخ (HTML) =====================

/// أسماء الأشهر بكذا لغة (بادئة الكلمة). العربي بمكان تاني لأنه كلمة كاملة
const MONTH_PREFIX: &[(&str, u32)] = &[
    ("jan", 1), ("gen", 1), ("ene", 1), ("oca", 1), ("янв", 1),
    ("feb", 2), ("fév", 2), ("fev", 2), ("şub", 2), ("sub", 2), ("фев", 2),
    ("mar", 3), ("mär", 3), ("maa", 3), ("мар", 3),
    ("apr", 4), ("avr", 4), ("abr", 4), ("nis", 4), ("апр", 4),
    ("may", 5), ("mai", 5), ("mag", 5), ("mei", 5), ("мая", 5), ("май", 5),
    ("jun", 6), ("juin", 6), ("giu", 6), ("haz", 6), ("июн", 6),
    ("jul", 7), ("juil", 7), ("lug", 7), ("tem", 7), ("июл", 7),
    ("aug", 8), ("ago", 8), ("aoû", 8), ("aou", 8), ("ağu", 8), ("agu", 8), ("авг", 8),
    ("sep", 9), ("set", 9), ("eyl", 9), ("сен", 9),
    ("oct", 10), ("okt", 10), ("ott", 10), ("out", 10), ("eki", 10), ("окт", 10),
    ("nov", 11), ("kas", 11), ("ноя", 11),
    ("dec", 12), ("déc", 12), ("dez", 12), ("dic", 12), ("ara", 12), ("дек", 12),
];
/// كلمات بتبلش متل شهر بس هي أيام (الثلاثاء بالإسباني/الفرنسي/الإيطالي)
const NOT_MONTH: [&str; 6] = ["martes", "mardi", "martedì", "martedi", "marți", "marti"];

fn arabic_month(w: &str, next: Option<&str>) -> Option<u32> {
    Some(match w {
        "يناير" | "جانفي" => 1,
        "فبراير" | "شباط" | "فيفري" => 2,
        "مارس" | "اذار" => 3,
        "ابريل" | "نيسان" | "افريل" => 4,
        "مايو" | "ايار" | "ماي" => 5,
        "يونيو" | "يونيه" | "حزيران" | "جوان" => 6,
        "يوليو" | "يوليه" | "تموز" | "جويليه" => 7,
        "اغسطس" | "اب" | "اوت" => 8,
        "سبتمبر" | "ايلول" => 9,
        "اكتوبر" => 10,
        "نوفمبر" => 11,
        "ديسمبر" => 12,
        "كانون" => match next {
            Some("الثاني") => 1,
            Some("الاول") => 12,
            _ => return None,
        },
        "تشرين" => match next {
            Some("الاول") => 10,
            Some("الثاني") => 11,
            _ => return None,
        },
        _ => return None,
    })
}

fn norm_ar(w: &str) -> String {
    w.chars()
        .filter(|c| !matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            c => c,
        })
        .collect()
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(norm_ar).collect()
}

fn month_of(ws: &[String]) -> Option<u32> {
    for (i, w) in ws.iter().enumerate() {
        if let Some(m) = arabic_month(w, ws.get(i + 1).map(|s| s.as_str())) {
            return Some(m);
        }
        if w.chars().count() < 3 || NOT_MONTH.contains(&w.as_str()) {
            continue;
        }
        if let Some(&(_, m)) = MONTH_PREFIX.iter().find(|(p, _)| w.starts_with(p)) {
            return Some(m);
        }
    }
    None
}

/// تاريخ ووقت من نص متل "Dec 24, 2023 10:12:31 pm" أو "٢٤ ديسمبر ٢٠٢٣ ١٠:١٢ م" أو "24.12.2023, 22:12".
/// لازم يكون فيه سنة وشهر ويوم ووقت.
pub fn parse_date(s: &str) -> Option<NaiveDateTime> {
    if s.chars().count() > 70 {
        return None;
    }
    let mut t = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            '\u{660}'..='\u{669}' => char::from(b'0' + (c as u32 - 0x660) as u8),
            '\u{6f0}'..='\u{6f9}' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
            '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => continue,
            '،' => ',',
            c => c,
        };
        t.extend(c.to_lowercase());
    }
    static RE: OnceLock<[regex::Regex; 4]> = OnceLock::new();
    let [time, ymd, dmy, year] = RE.get_or_init(|| {
        [
            regex::Regex::new(r"(\d{1,2})[:：](\d{2})(?:[:：](\d{2}))?").unwrap(),
            regex::Regex::new(r"(\d{4})\s*[-/.年년]\s*(\d{1,2})\s*[-/.月월]\s*(\d{1,2})").unwrap(),
            regex::Regex::new(r"(\d{1,2})\s*[-/.]\s*(\d{1,2})\s*[-/.]\s*(\d{4})").unwrap(),
            regex::Regex::new(r"(?:^|\D)((?:19|20)\d\d)(?:\D|$)").unwrap(),
        ]
    });
    let tc = time.captures(&t)?;
    let (tm, n) = (tc.get(0)?, |i: usize| tc.get(i).and_then(|m| m.as_str().parse::<u32>().ok()));
    let (mut h, mi, sec) = (n(1)?, n(2)?, n(3).unwrap_or(0));
    let before = &t[..tm.start()];
    let after = t[tm.end()..].replace('.', "");
    let aw = words(&after);
    let bw = words(before);
    let has = |ws: &[String], list: &[&str]| ws.iter().any(|w| list.contains(&w.as_str()));
    let pm = has(&aw, &["pm", "م", "مساء", "nachm"]) || has(&bw, &["午後", "下午", "오후"]);
    let am = has(&aw, &["am", "ص", "صباحا", "صباح"]) || has(&bw, &["午前", "上午", "오전"]);
    if pm && h < 12 {
        h += 12;
    } else if am && h == 12 {
        h = 0;
    }
    let rest = format!("{} {}", before, &t[tm.end()..]);
    let num = |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<u32>().ok());
    let (y, m, d) = if let Some(c) = ymd.captures(&rest) {
        (num(&c, 1)?, num(&c, 2)?, num(&c, 3)?)
    } else if let Some(c) = dmy.captures(&rest) {
        let (a, b) = (num(&c, 1)?, num(&c, 2)?);
        // يوم/شهر، إلا إذا التاني أكبر من 12 (شهر/يوم)
        if b > 12 { (num(&c, 3)?, a, b) } else { (num(&c, 3)?, b, a) }
    } else {
        let yc = year.captures(&rest)?;
        let ym = yc.get(1)?;
        let y: u32 = ym.as_str().parse().ok()?;
        let no_year = format!("{} {}", &rest[..ym.start()], &rest[ym.end()..]);
        let m = month_of(&words(&no_year))?;
        let d = no_year
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|x| if x.len() <= 2 { x.parse::<u32>().ok() } else { None })
            .find(|d| (1..=31).contains(d))?;
        (y, m, d)
    };
    NaiveDate::from_ymd_opt(y as i32, m, d)?.and_hms_opt(h, mi, sec)
}

// ===================== HTML =====================

pub mod html {
    use super::*;

    pub enum Kid {
        El(usize),
        Text(String),
    }
    pub struct Node {
        pub tag: String,
        pub attrs: Vec<(String, String)>,
        pub parent: usize,
        pub kids: Vec<Kid>,
    }
    pub struct Doc {
        pub nodes: Vec<Node>,
    }

    const VOID: [&str; 14] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr", "param"];
    const BLOCK: [&str; 22] = [
        "div", "p", "li", "ul", "ol", "tr", "td", "th", "table", "tbody", "section", "article", "header", "footer", "main", "h1",
        "h2", "h3", "h4", "h5", "h6", "blockquote",
    ];

    pub fn decode(s: &str) -> String {
        if !s.contains('&') {
            return s.to_string();
        }
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(i) = rest.find('&') {
            out.push_str(&rest[..i]);
            rest = &rest[i..];
            let end = rest[1..].find(|c: char| c == ';' || c == '&' || c.is_whitespace() || c == '<').map(|j| j + 1);
            let decoded = match end {
                Some(j) if rest.as_bytes()[j] == b';' => {
                    let ent = &rest[1..j];
                    let c = match ent {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        "nbsp" => Some('\u{a0}'),
                        _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                            u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                        }
                        _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
                        _ => None,
                    };
                    c.map(|c| (c, j + 1))
                }
                _ => None,
            };
            match decoded {
                Some((c, len)) => {
                    out.push(c);
                    rest = &rest[len..];
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        }
        out.push_str(rest);
        out
    }

    fn find_ci(hay: &str, needle: &str) -> Option<usize> {
        let h = hay.as_bytes();
        let n = needle.as_bytes();
        (0..h.len().saturating_sub(n.len() - 1)).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
    }

    /// محلل HTML صغير ومتسامح: بيكفي لصفحات تنزيل فيسبوك
    pub fn parse(s: &str) -> Doc {
        let mut nodes = vec![Node { tag: String::new(), attrs: Vec::new(), parent: 0, kids: Vec::new() }];
        let mut stack: Vec<usize> = vec![0];
        let b = s.as_bytes();
        let mut i = 0;
        let mut text_from = 0;
        let flush = |nodes: &mut Vec<Node>, stack: &Vec<usize>, from: usize, to: usize| {
            if to > from {
                let t = &s[from..to];
                if !t.trim().is_empty() || t.contains(' ') {
                    let top = *stack.last().unwrap();
                    nodes[top].kids.push(Kid::Text(decode(t)));
                }
            }
        };
        while i < b.len() {
            if b[i] != b'<' {
                i += 1;
                continue;
            }
            let next = b.get(i + 1).copied().unwrap_or(0);
            if s[i..].starts_with("<!--") {
                flush(&mut nodes, &stack, text_from, i);
                i = s[i + 4..].find("-->").map_or(b.len(), |j| i + 4 + j + 3);
                text_from = i;
            } else if next == b'!' || next == b'?' {
                flush(&mut nodes, &stack, text_from, i);
                i = s[i..].find('>').map_or(b.len(), |j| i + j + 1);
                text_from = i;
            } else if next == b'/' {
                flush(&mut nodes, &stack, text_from, i);
                let end = s[i..].find('>').map_or(b.len(), |j| i + j);
                let name = s[i + 2..end].trim().to_ascii_lowercase();
                if let Some(pos) = stack.iter().rposition(|&n| nodes[n].tag == name) {
                    if pos > 0 {
                        stack.truncate(pos);
                    }
                }
                i = (end + 1).min(b.len());
                text_from = i;
            } else if next.is_ascii_alphabetic() {
                flush(&mut nodes, &stack, text_from, i);
                let mut j = i + 1;
                while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
                    j += 1;
                }
                let tag = s[i + 1..j].to_ascii_lowercase();
                let mut attrs = Vec::new();
                let mut self_close = false;
                loop {
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j >= b.len() {
                        break;
                    }
                    if b[j] == b'>' {
                        j += 1;
                        break;
                    }
                    if b[j] == b'/' {
                        self_close = true;
                        j += 1;
                        continue;
                    }
                    let ns = j;
                    while j < b.len() && !b[j].is_ascii_whitespace() && !matches!(b[j], b'=' | b'>' | b'/') {
                        j += 1;
                    }
                    let an = s[ns..j].to_ascii_lowercase();
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let mut val = String::new();
                    if j < b.len() && b[j] == b'=' {
                        j += 1;
                        while j < b.len() && b[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                            let q = b[j];
                            let vs = j + 1;
                            j = vs + s[vs..].bytes().position(|c| c == q).unwrap_or(b.len() - vs);
                            val = decode(&s[vs..j]);
                            j = (j + 1).min(b.len());
                        } else {
                            let vs = j;
                            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                                j += 1;
                            }
                            val = decode(&s[vs..j]);
                        }
                    }
                    if !an.is_empty() {
                        attrs.push((an, val));
                    } else if ns == j {
                        j += 1;
                    }
                }
                let parent = *stack.last().unwrap();
                let id = nodes.len();
                nodes.push(Node { tag: tag.clone(), attrs, parent, kids: Vec::new() });
                nodes[parent].kids.push(Kid::El(id));
                i = j;
                if tag == "script" || tag == "style" {
                    let close = format!("</{tag}");
                    i = find_ci(&s[i..], &close).map_or(b.len(), |k| i + k);
                    i = s[i..].find('>').map_or(b.len(), |k| i + k + 1);
                } else if !self_close && !VOID.contains(&tag.as_str()) {
                    stack.push(id);
                }
                text_from = i;
            } else {
                i += 1;
            }
        }
        flush(&mut nodes, &stack, text_from, b.len());
        Doc { nodes }
    }

    impl Doc {
        pub fn attr(&self, n: usize, name: &str) -> Option<&str> {
            self.nodes[n].attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
        }

        fn raw_text(&self, n: usize, out: &mut String) {
            for k in &self.nodes[n].kids {
                match k {
                    Kid::Text(t) => out.push_str(t),
                    Kid::El(c) => {
                        let tag = self.nodes[*c].tag.as_str();
                        if tag == "br" {
                            out.push('\n');
                            continue;
                        }
                        let block = BLOCK.contains(&tag);
                        if block {
                            out.push('\n');
                        }
                        self.raw_text(*c, out);
                        if block {
                            out.push('\n');
                        }
                    }
                }
            }
        }

        /// النص المرئي: كل سطر بدون فراغات زيادة، بدون أسطر فاضية
        pub fn text(&self, n: usize) -> String {
            let mut s = String::new();
            self.raw_text(n, &mut s);
            s.lines()
                .map(|l| l.split(|c: char| c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        }

        pub fn page_title(&self) -> Option<String> {
            (0..self.nodes.len()).find(|&n| self.nodes[n].tag == "title").map(|n| self.text(n)).filter(|t| !t.is_empty())
        }

        fn is_under(&self, mut n: usize, anc: usize) -> bool {
            while n != 0 {
                if n == anc {
                    return true;
                }
                n = self.nodes[n].parent;
            }
            anc == 0
        }

        /// كل الروابط والصور تحت عقدة
        fn collect(&self, n: usize, dir: &str, links: &mut Vec<String>, media: &mut Vec<String>, kind: &mut String) {
            let node = &self.nodes[n];
            let src = match node.tag.as_str() {
                "img" | "video" | "source" | "audio" => self.attr(n, "src"),
                "a" => self.attr(n, "href"),
                _ => None,
            };
            if let Some(src) = src {
                let lower = src.to_lowercase();
                let ext = lower.split(['?', '#']).next().unwrap_or("").rsplit('.').next().unwrap_or("");
                let is_media = matches!(ext, "jpg" | "jpeg" | "png" | "gif" | "webp" | "mp4" | "mov" | "m4v" | "webm" | "mp3" | "m4a" | "aac");
                let mut icon = kind_icon(&lower);
                if node.tag == "img" {
                    let alt = self.attr(n, "alt").unwrap_or("").to_lowercase();
                    let file = lower.rsplit('/').next().unwrap_or("");
                    for r in ["like", "love", "haha", "wow", "sorry", "sad", "anger", "angry", "care"] {
                        if alt == r || file.split('.').next() == Some(r) {
                            if kind.is_empty() {
                                *kind = r.to_uppercase();
                            }
                            icon = true;
                            break;
                        }
                    }
                }
                if lower.starts_with("http://") || lower.starts_with("https://") {
                    if node.tag == "a" && !links.iter().any(|l| l == src) {
                        links.push(src.to_string());
                    }
                } else if is_media && !lower.starts_with("data:") && !icon {
                    let p = resolve(dir, src);
                    if !media.contains(&p) {
                        media.push(p);
                    }
                }
            }
            for k in &node.kids {
                if let Kid::El(c) = k {
                    self.collect(*c, dir, links, media, kind);
                }
            }
        }
    }

    /// أيقونات التفاعل الصغيرة مش صور حقيقية
    fn kind_icon(p: &str) -> bool {
        p.starts_with("icons/") || p.contains("/icons/") || p.contains("reaction")
    }

    /// مسار نسبي (../media/x.jpg) بالنسبة لمجلد ملف الـ HTML؛ الباقي من جذر التنزيل
    fn resolve(dir: &str, src: &str) -> String {
        let src = src.split(['?', '#']).next().unwrap_or(src);
        if !(src.starts_with("./") || src.starts_with("../")) {
            return src.trim_start_matches('/').to_string();
        }
        let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
        for seg in src.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        parts.join("/")
    }

    #[derive(Clone, Debug, Default)]
    pub struct Rec {
        pub ts: i64,
        pub title: String,
        pub body: String,
        pub links: Vec<String>,
        pub media: Vec<String>,
        /// نوع التفاعل إذا بيّن من الأيقونة
        pub kind: String,
        /// كان في نص واحد بس (بلا عنوان)
        single: bool,
    }

    impl Rec {
        /// للمنشورات: إذا في نص واحد بس فهو المنشور مش العنوان
        pub fn single_as_body(&self) -> Rec {
            let mut r = self.clone();
            if r.single {
                r.body = std::mem::take(&mut r.title);
            }
            r
        }
    }

    pub fn looks_like_comment(title: &str) -> bool {
        let t = title.to_lowercase();
        ["commented", "replied", "comment", "علّق", "علق", "رد", "تعليق"].iter().any(|w| t.contains(w))
    }

    /// العناصر بالصفحة. ما منعتمد على أسماء الـ class (بتتغير كل فترة):
    /// كل عنصر فيه تاريخ لحاله بعقدة، والعنصر هو أقرب أب للتاريخ فيه نص تاني.
    pub fn records(doc: &Doc, dir: &str, to_ts: &dyn Fn(NaiveDateTime) -> i64) -> Vec<Rec> {
        let n = doc.nodes.len();
        // عدد الحروف (بلا فراغات) بكل شجرة، من الآخر للأول لأن الأب دايماً قبل ابنه
        let mut tl = vec![0usize; n];
        for id in (1..n).rev() {
            let own: usize = doc.nodes[id]
                .kids
                .iter()
                .map(|k| match k {
                    Kid::Text(t) => t.chars().filter(|c| !c.is_whitespace()).count(),
                    Kid::El(_) => 0,
                })
                .sum();
            tl[id] += own;
            let p = doc.nodes[id].parent;
            if p != 0 || id != 0 {
                let v = tl[id];
                tl[p] += v;
            }
        }
        let skip = |id: usize| matches!(doc.nodes[id].tag.as_str(), "title" | "head" | "script" | "style");
        // عقد التاريخ: أعمق عقدة نصها قصير وبينقرأ كتاريخ
        let mut date: HashMap<usize, NaiveDateTime> = HashMap::new();
        for id in 1..n {
            if tl[id] == 0 || tl[id] > 64 || skip(id) || doc.is_under(id, 0) && skip(doc.nodes[id].parent) {
                continue;
            }
            let deeper = doc.nodes[id].kids.iter().any(|k| matches!(k, Kid::El(c) if tl[*c] == tl[id]));
            if deeper {
                continue;
            }
            let t = doc.text(id);
            // التاريخ سطر واحد لحاله (العنصر كامل فيه كذا سطر: عنوان، نص، تاريخ)
            if t.contains('\n') || t.chars().filter(|c| c.is_alphabetic()).count() > 30 {
                continue;
            }
            if let Some(d) = parse_date(&t) {
                date.insert(id, d);
            }
        }
        if date.is_empty() {
            return Vec::new();
        }
        let mut dates = vec![0usize; n];
        for &d in date.keys() {
            dates[d] += 1;
        }
        for id in (1..n).rev() {
            let v = dates[id];
            dates[doc.nodes[id].parent] += v;
        }
        let els = |a: usize| doc.nodes[a].kids.iter().filter_map(|k| if let Kid::El(c) = k { Some(*c) } else { None }).collect::<Vec<_>>();
        let is_list = |a: usize| {
            let kids = els(a);
            let with_dates = kids.iter().filter(|&&c| dates[c] > 0).count();
            let other_text = kids.iter().any(|&c| dates[c] == 0 && tl[c] > 0)
                || doc.nodes[a].kids.iter().any(|k| matches!(k, Kid::Text(t) if !t.trim().is_empty()));
            with_dates >= 2 && !other_text
        };
        let mut rec_of: HashMap<usize, usize> = HashMap::new();
        let mut ds: Vec<usize> = date.keys().copied().collect();
        ds.sort();
        for &d in &ds {
            let (mut child, mut a) = (d, doc.nodes[d].parent);
            let r = loop {
                if a == 0 {
                    break child;
                }
                if tl[a] > tl[d] {
                    break if is_list(a) { child } else { a };
                }
                child = a;
                a = doc.nodes[a].parent;
            };
            rec_of.insert(r, d); // آخر تاريخ بالعنصر هو تاريخه (التواريخ جوّا النص قبله)
        }
        let set: HashSet<usize> = rec_of.keys().copied().collect();
        let mut recs: Vec<usize> = set
            .iter()
            .copied()
            .filter(|&r| {
                let mut p = doc.nodes[r].parent;
                while p != 0 {
                    if set.contains(&p) {
                        return false;
                    }
                    p = doc.nodes[p].parent;
                }
                true
            })
            .collect();
        recs.sort();
        let mut out = Vec::new();
        for r in recs {
            let d = rec_of[&r];
            let mut pieces: Vec<(String, Option<usize>)> = Vec::new();
            for k in &doc.nodes[r].kids {
                match k {
                    Kid::Text(t) => {
                        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !t.is_empty() {
                            pieces.push((t, None));
                        }
                    }
                    Kid::El(c) if doc.is_under(d, *c) => {}
                    Kid::El(c) => {
                        let t = doc.text(*c);
                        let has_media = {
                            let (mut l, mut m, mut k) = (Vec::new(), Vec::new(), String::new());
                            doc.collect(*c, dir, &mut l, &mut m, &mut k);
                            !l.is_empty() || !m.is_empty() || !k.is_empty()
                        };
                        if !t.is_empty() || has_media {
                            pieces.push((t, Some(*c)));
                        }
                    }
                }
            }
            let mut rec = Rec { ts: to_ts(date[&d]), ..Default::default() };
            let texts: Vec<usize> = (0..pieces.len()).filter(|&i| !pieces[i].0.is_empty()).collect();
            rec.single = texts.len() == 1;
            if let Some(&first) = texts.first() {
                rec.title = pieces[first].0.clone();
            }
            rec.body = texts.iter().skip(1).map(|&i| pieces[i].0.as_str()).collect::<Vec<_>>().join("\n");
            for (i, (_, node)) in pieces.iter().enumerate() {
                let Some(node) = node else { continue };
                let mut ignore = Vec::new();
                let links = if texts.first() == Some(&i) && !rec.single { &mut ignore } else { &mut rec.links };
                doc.collect(*node, dir, links, &mut rec.media, &mut rec.kind);
            }
            out.push(rec);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Engine, Item, KIND_COMMENT, KIND_MESSAGE, KIND_POST, KIND_REACTION};
    use std::io::Write;

    fn utc(d: NaiveDateTime) -> i64 {
        d.and_utc().timestamp()
    }

    fn ts(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
        NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(h, mi, s).unwrap().and_utc().timestamp()
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fb-export-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in files {
            z.start_file(*name, opt).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn build(raw: &RawExport) -> Vec<Item> {
        let engine = Engine::new(include_str!("../resources/rules.json")).unwrap();
        engine.build(raw, &HashMap::new(), &|t| t.to_string()).unwrap()
    }

    fn open(files: &[(&str, &str)]) -> Result<Vec<Item>, String> {
        let dir = tmp(&format!("{:08x}", crate::engine::fnv_bytes(format!("{files:?}").as_bytes())));
        let p = dir.join("facebook-me-05_12_2024-AbC123.zip");
        make_zip(&p, files);
        let raw = read_export(&export_parts(&p), &utc)?;
        Ok(build(&raw))
    }

    fn summary(items: &[Item]) -> Vec<(String, i64, String)> {
        items.iter().map(|i| (i.kind.clone(), i.ts, i.text.clone())).collect()
    }

    // نفس البيانات بكل صيغة: منشور، كومنت، تفاعل، رسالتين (وحدة إلي)
    const POSTS: &str = r#"[{"timestamp":100,"title":"Me updated his status.","data":[{"post":"hello world"}],
        "attachments":[{"data":[{"media":{"uri":"P/media/a.jpg"}}]}]}]"#;
    const COMMENTS: &str = r#"{"comments_v2":[{"timestamp":200,"title":"Me commented on Ali's post.","data":[{"comment":{"comment":"nice"}}]}]}"#;
    const REACTIONS: &str = r#"[{"timestamp":300,"title":"Me reacted to Sara's post.","data":[{"reaction":{"reaction":"LIKE"}}]}]"#;
    const THREAD: &str = r#"{"title":"Ali","participants":[{"name":"Me"},{"name":"Ali"}],"messages":[
        {"sender_name":"Ali","timestamp_ms":401000,"content":"not mine"},
        {"sender_name":"Me","timestamp_ms":400000,"content":"salam","photos":[{"uri":"M/photos/x.jpg"}]}]}"#;

    fn expected() -> Vec<(String, i64, String)> {
        vec![
            (KIND_POST.into(), 100, "hello world".into()),
            (KIND_COMMENT.into(), 200, "nice".into()),
            (KIND_REACTION.into(), 300, String::new()),
            (KIND_MESSAGE.into(), 400, "salam".into()),
        ]
    }

    #[test]
    fn json_newest_layout() {
        let r = "your_facebook_activity/";
        let items = open(&[
            (&format!("{r}posts/your_posts__check_ins__photos_and_videos_1.json"), POSTS),
            (&format!("{r}comments_and_reactions/comments.json"), COMMENTS),
            (&format!("{r}comments_and_reactions/likes_and_reactions_1.json"), REACTIONS),
            (&format!("{r}messages/inbox/ali_123/message_1.json"), THREAD),
        ])
        .unwrap();
        assert_eq!(summary(&items), expected());
        assert_eq!(items[0].media, ["P/media/a.jpg"]);
        assert_eq!(items[3].media, ["M/photos/x.jpg"]);
    }

    #[test]
    fn json_2023_layout_inside_extra_folder() {
        let r = "facebook-me-2023/your_activity_across_facebook/";
        let items = open(&[
            (&format!("{r}posts/your_posts__check_ins__photos_and_videos_1.json"), POSTS),
            (&format!("{r}comments_and_reactions/comments.json"), COMMENTS),
            (&format!("{r}comments_and_reactions/likes_and_reactions_1.json"), REACTIONS),
            (&format!("{r}messages/inbox/ali_123/message_1.json"), THREAD),
        ])
        .unwrap();
        assert_eq!(summary(&items), expected());
    }

    #[test]
    fn json_old_top_level_layout() {
        // 2018-2020: posts/your_posts_1.json، comments/comments.json بمفتاح "comments"،
        // likes_and_reactions/posts_and_comments.json بمفتاح "reactions"، messages/inbox بالجذر، message.json
        let comments = COMMENTS.replace("comments_v2", "comments");
        let reactions = format!(r#"{{"reactions":{REACTIONS}}}"#);
        let posts = format!(r#"{{"status_updates":{POSTS}}}"#);
        let items = open(&[
            ("posts/your_posts_1.json", &posts),
            ("comments/comments.json", &comments),
            ("likes_and_reactions/posts_and_comments.json", &reactions),
            ("messages/inbox/ali_123/message.json", THREAD),
        ])
        .unwrap();
        assert_eq!(summary(&items), expected());
    }

    #[test]
    fn json_2021_layout() {
        let reactions = format!(r#"{{"reactions_v2":{REACTIONS}}}"#);
        let items = open(&[
            ("posts/your_posts_1.json", POSTS),
            ("comments_and_reactions/comments.json", COMMENTS),
            ("comments_and_reactions/posts_and_comments.json", &reactions),
            ("messages/inbox/ali_123/message_1.json", THREAD),
            ("messages/archived_threads/sara_9/message_1.json", r#"{"title":"Sara","participants":[{"name":"Me"},{"name":"Sara"}],"messages":[{"sender_name":"Me","timestamp_ms":500000,"content":"bye"}]}"#),
        ])
        .unwrap();
        let mut exp = expected();
        exp.push((KIND_MESSAGE.into(), 500, "bye".into()));
        assert_eq!(summary(&items), exp);
    }

    /// صفحات HTML بشكل 2023+ (_a6-g) والشكل القديم (pam _3-95)، بتواريخ إنكليزي
    fn html_page(title: &str, recs: &[(&str, &str, &str)], old: bool) -> String {
        let mut s = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>._a6-g{{color:red}}</style></head><body><div class=\"_4t5n\" role=\"main\">");
        for (t, body, date) in recs {
            if old {
                s += &format!(r#"<div class="pam _3-95 _2pi0 _2lej uiBoxWhite noborder"><div class="_3-96 _2pio _2lek _2lel">{t}</div><div class="_3-96 _2let"><div><div>{body}</div></div></div><div class="_3-94 _2lem">{date}</div></div>"#);
            } else {
                s += &format!(r#"<div class="_a6-g"><div class="_2ph_ _a6-h _a6-i">{t}</div><div class="_2ph_ _a6-p"><div><div>{body}</div></div></div><div class="_3-94 _a6-o"><a href="https://www.facebook.com/x"><div class="_a72d">{date}</div></a></div></div>"#);
            }
        }
        s + "</div></body></html>"
    }

    fn html_files(prefix: &str, old: bool, dates: [&str; 5]) -> Vec<(String, String)> {
        vec![
            (
                format!("{prefix}posts/your_posts__check_ins__photos_and_videos_1.html"),
                html_page(
                    "Your posts",
                    &[("Me updated his status.", r#"hello world<img src="../../your_facebook_activity/posts/media/a.jpg">"#, dates[0])],
                    old,
                ),
            ),
            (format!("{prefix}comments_and_reactions/comments.html"), html_page("Comments", &[("Me commented on Ali&#039;s post.", "nice", dates[1])], old)),
            (
                format!("{prefix}comments_and_reactions/likes_and_reactions_1.html"),
                html_page("Likes", &[("Me reacted to Sara&#039;s post.", r#"<img src="icons/like.png" alt="Like">"#, dates[2])], old),
            ),
            (
                format!("{prefix}messages/inbox/ali_123/message_1.html"),
                html_page("Ali", &[("Ali", "not mine", dates[3]), ("Me", "salam &amp; hi", dates[4])], old),
            ),
        ]
    }

    fn check_html(files: Vec<(String, String)>) {
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let items = open(&refs).unwrap();
        let got: Vec<(String, String, String, String)> =
            items.iter().map(|i| (i.kind.clone(), i.text.clone(), i.where_.clone(), i.note.clone())).collect();
        assert_eq!(
            got,
            [
                (KIND_POST.into(), "hello world".into(), String::new(), String::new()),
                (KIND_COMMENT.into(), "nice".into(), "Ali".into(), String::new()),
                (KIND_REACTION.into(), String::new(), "Sara".into(), "LIKE".into()),
                (KIND_MESSAGE.into(), "salam & hi".into(), "Ali".into(), String::new()),
            ]
            .map(|(a, b, c, d): (String, String, String, String)| (a, b, c, d)),
            "{items:#?}"
        );
        assert_eq!(items[0].ts, ts(2023, 12, 24, 22, 12, 31));
        assert_eq!(items[0].media, ["your_facebook_activity/posts/media/a.jpg"]);
        assert!(items[3].ts > items[2].ts);
    }

    #[test]
    fn html_new_layout() {
        check_html(html_files(
            "your_facebook_activity/",
            false,
            ["Dec 24, 2023 10:12:31 pm", "Dec 25, 2023 9:00:00 am", "Dec 26, 2023 12:30:00 pm", "Dec 27, 2023 1:00:00 pm", "Dec 27, 2023 12:59:00 pm"],
        ));
    }

    #[test]
    fn html_old_layout_arabic_dates() {
        // الشكل القديم + تواريخ بالعربي (أرقام هندية، صباحاً/مساءً، وأسماء أشهر شامية)
        check_html(html_files(
            "",
            true,
            ["٢٤ ديسمبر ٢٠٢٣ ١٠:١٢:٣١ م", "25 كانون الأول 2023، 9:00 ص", "26 كانون الأول 2023 الساعة 12:30 م", "27 ديسمبر، 2023 1:00 م", "٢٧/١٢/٢٠٢٣ ١٢:٥٩ م"],
        ));
    }

    #[test]
    fn dates_in_many_languages() {
        let want = NaiveDate::from_ymd_opt(2024, 1, 5).unwrap().and_hms_opt(15, 4, 0).unwrap();
        for s in [
            "Jan 05, 2024, 3:04 PM",
            "January 5, 2024 at 3:04:00 pm",
            "Friday, 5 January 2024 at 15:04",
            "5 janv. 2024 à 15:04",
            "05.01.2024, 15:04",
            "5. Januar 2024 um 15:04",
            "viernes, 5 de enero de 2024 15:04",
            "5 Ocak 2024 15:04",
            "5 января 2024 г., 15:04",
            "2024年1月5日 15:04",
            "٥ يناير ٢٠٢٤ ٣:٠٤ م",
            "5 كانون الثاني 2024 15:04",
            "‏05‏/01‏/2024 3:04 م",
        ] {
            assert_eq!(parse_date(s), Some(want), "{s}");
        }
        assert_eq!(parse_date("martes, 12 de marzo de 2024 10:00").unwrap().date(), NaiveDate::from_ymd_opt(2024, 3, 12).unwrap());
        assert_eq!(parse_date("hello world"), None);
        assert_eq!(parse_date("posted in 2024"), None, "بدون وقت ما منعتبره تاريخ");
    }

    #[test]
    fn split_export_parts_are_merged() {
        let dir = tmp("parts");
        let a = dir.join("facebook-me-05_12_2024-AbC123.zip");
        let b = dir.join("facebook-me-05_12_2024-XyZ789.zip");
        let other = dir.join("facebook-me-01_01_2023-Old999.zip");
        let same_day_other = dir.join("facebook-me-05_12_2024-Dup000.zip");
        make_zip(&a, &[("your_facebook_activity/posts/your_posts__check_ins__photos_and_videos_1.json", POSTS)]);
        make_zip(
            &b,
            &[
                ("your_facebook_activity/comments_and_reactions/comments.json", COMMENTS),
                ("your_facebook_activity/messages/inbox/ali_123/message_1.json", THREAD),
                ("your_facebook_activity/posts/media/a.jpg", "jpg"),
            ],
        );
        make_zip(&other, &[("your_facebook_activity/comments_and_reactions/comments.json", COMMENTS)]);
        // نفس اليوم بس تنزيل تاني (فيه نفس ملف المنشورات): ما منخلطه
        make_zip(&same_day_other, &[("your_facebook_activity/posts/your_posts__check_ins__photos_and_videos_1.json", POSTS)]);
        let parts = export_parts(&a);
        assert_eq!(parts, [a.clone(), b.clone()]);
        let items = build(&read_export(&parts, &utc).unwrap());
        assert_eq!(summary(&items).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), [KIND_POST, KIND_COMMENT, KIND_MESSAGE]);
        // فتح الجزء التاني بيلاقي الأول كمان
        assert_eq!(export_parts(&b).len(), 2);
        assert_eq!(part_key("test-fb (2).zip"), "test-fb");
        assert_eq!(part_key("Test-FB.zip"), "test-fb");
    }

    #[test]
    fn groups_profile_and_unknown_owner_language() {
        // عناوين بلغة تانية: الاسم من profile_information، ومنشورات المجموعات بتنضاف بدون تكرار
        let comments = r#"{"comments_v2":[{"timestamp":200,"title":"علّق Me على منشور Ali.","data":[{"comment":{"comment":"nice"}}]}]}"#;
        let groups = r#"{"group_comments_v2":[{"timestamp":200,"title":"x","data":[{"comment":{"comment":"nice"}}]},
            {"timestamp":250,"title":"y","data":[{"comment":{"comment":"in group"}}]}]}"#;
        let gposts = r#"{"group_posts_v2":[{"timestamp":260,"title":"z","data":[{"post":"group post"}]}]}"#;
        let items = open(&[
            ("your_facebook_activity/comments_and_reactions/comments.json", comments),
            ("your_facebook_activity/groups/your_comments_in_groups.json", groups),
            ("your_facebook_activity/groups/group_posts_and_comments.json", gposts),
            ("your_facebook_activity/messages/inbox/ali_123/message_1.json", THREAD),
            ("personal_information/profile_information/profile_information.json", r#"{"profile_v2":{"name":{"full_name":"Me"}}}"#),
        ])
        .unwrap();
        assert_eq!(
            summary(&items),
            [
                (KIND_COMMENT.to_string(), 200, "nice".to_string()),
                (KIND_COMMENT.to_string(), 250, "in group".to_string()),
                (KIND_POST.to_string(), 260, "group post".to_string()),
                (KIND_MESSAGE.to_string(), 400, "salam".to_string()),
            ]
        );
    }

    #[test]
    fn owner_from_message_participants() {
        // بدون كومنتات ولا ملف الحساب: صاحب الحساب هو الموجود بكل المحادثات
        let t2 = r#"{"title":"Sara","participants":[{"name":"Me"},{"name":"Sara"}],"messages":[{"sender_name":"Sara","timestamp_ms":600000,"content":"x"},{"sender_name":"Me","timestamp_ms":610000,"content":"y"}]}"#;
        let items = open(&[("messages/inbox/a/message_1.json", THREAD), ("messages/inbox/b/message_1.json", t2)]).unwrap();
        assert_eq!(items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["salam", "y"]);
    }

    #[test]
    fn messenger_camel_case_threads() {
        let t = r#"{"threadName":"Ali","participants":["Me","Ali"],"messages":[
            {"senderName":"Me","text":"hey","timestamp":1700000000000,"media":[{"uri":"m/1.jpg"}]},{"senderName":"Ali","text":"yo","timestamp":1700000001000}]}"#;
        let t2 = r#"{"threadName":"Sara","participants":["Me","Sara"],"messages":[{"senderName":"Me","text":"hi","timestamp":1700000100}]}"#;
        let items = open(&[("your_facebook_activity/messages/e2ee_cutover/ali/message_1.json", t), ("messages/inbox/s/message_1.json", t2)]).unwrap();
        assert_eq!(summary(&items), [(KIND_MESSAGE.to_string(), 1700000000, "hey".to_string()), (KIND_MESSAGE.to_string(), 1700000100, "hi".to_string())]);
        assert_eq!(items[0].where_, "Ali");
        assert_eq!(items[0].media, ["m/1.jpg"]);
    }

    #[test]
    fn clear_error_when_nothing_recognised() {
        let e = open(&[("your_instagram_activity/messages/inbox/a/message_1.json", THREAD)]).unwrap_err();
        assert!(e.contains("إنستغرام") && e.contains("your_instagram_activity/"), "{e}");
        let e = open(&[("random/notes.txt", "x"), ("random/data.json", "{}")]).unwrap_err();
        assert!(e.contains("random/") && e.contains("1 JSON") && e.contains("your_posts"), "{e}");
        let e = open(&[("facebook-part1.zip", "x")]).unwrap_err();
        assert!(e.contains("facebook-part1.zip"), "{e}");
        let e = open(&[("your_facebook_activity/posts/media/a.jpg", "x")]).unwrap_err();
        assert!(e.contains("مقسوم"), "{e}");
        let e = open(&[("your_facebook_activity/posts/your_posts_1.html", "<html><body><div>nothing here</div></body></html>")]).unwrap_err();
        assert!(e.contains("your_posts_1.html"), "{e}");
    }

    #[test]
    fn real_test_export_still_reads() {
        // test-fb.zip الحقيقي (إذا موجود): لازم يعطي نفس العدد متل قبل
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-fb.zip");
        if !p.exists() {
            return;
        }
        let raw = read_export(&[p], &utc).unwrap();
        assert_eq!(raw.posts.len(), 1);
        assert!(raw.comments.is_some());
        assert_eq!(raw.reactions_old.len(), 12);
        assert!(raw.reactions_new.is_some());
        let items = build(&raw);
        assert!(items.len() > 1000, "{}", items.len());
    }
}
