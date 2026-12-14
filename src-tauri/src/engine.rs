//! محرّك التحليل: نسخة Rust من build.py + classify.py + risk.py.
//! القواعد كلها جاية من rules.json، وهون بس منطق تطبيقها.

use std::collections::{HashMap, HashSet};

use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::privacy::{self, PhotoMeta};

/// بيتغيّر كل ما تغيّر منطق التحليل، ليبطل الكاش القديم
pub const ENGINE_VERSION: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub uid: String,
    pub kind: String,
    pub date: String,
    pub ts: i64,
    pub action: String,
    pub text: String,
    pub link: String,
    pub tags: Vec<String>,
    #[serde(rename = "where")]
    pub where_: String,
    pub risk: Vec<[String; 3]>,
    pub cl: String,
    pub clw: String,
    /// مسارات الصور/الفيديوهات جوّا تنزيل فيسبوك
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<String>,
    /// نوع التفاعل (LIKE، LOVE...) للتفاعلات
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// معلومات خاصة (privacy.rs): [النوع، مقتطف مخفي]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pii: Vec<[String; 2]>,
    /// معلومات الصور يلي فيسبوك محتفظ فيها (مكان، IP، جهاز)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geo: Vec<PhotoMeta>,
}

/// ملفات JSON الخام من ZIP فيسبوك
#[derive(Default)]
pub struct RawExport {
    pub posts: Vec<String>,
    pub comments: Option<String>,
    /// likes_and_reactions_N.json (الصيغة القديمة)
    pub reactions_old: Vec<String>,
    /// likes_and_reactions.json (الصيغة الجديدة)
    pub reactions_new: Option<String>,
    /// messages/*/message_N.json
    pub messages: Vec<String>,
    /// ملفات منشورات/كومنتات زيادة (المجموعات، كومنتات تانية): بتنضاف بدون تكرار
    pub extra: Vec<String>,
    /// profile_information.json: منه اسم صاحب الحساب إذا العناوين مش بالإنكليزي
    pub profile: Option<String>,
}

/// القائمة جوّا الملف: إما الملف نفسه قائمة، أو تحت أول مفتاح من keys، أو أول قائمة فيه
fn list_in(v: Value, keys: &[&str]) -> Vec<Value> {
    match v {
        Value::Array(a) => a,
        Value::Object(mut o) => {
            for k in keys {
                if let Some(Value::Array(a)) = o.remove(*k) {
                    return a;
                }
            }
            o.into_iter().find_map(|(_, x)| if let Value::Array(a) = x { Some(a) } else { None }).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// أول قيمة نصية لمفتاح من keys
fn str_of<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str)).unwrap_or("")
}

pub const KIND_POST: &str = "منشور";
pub const KIND_COMMENT: &str = "كومنت";
pub const KIND_MESSAGE: &str = "رسالة";
pub const KIND_REACTION: &str = "تفاعل";

// ===== شكل ملف rules.json =====
#[derive(Deserialize)]
struct RulesFile {
    tags: TagRules,
    #[serde(rename = "where")]
    where_: WhereRules,
    risk: RiskRules,
}
#[derive(Deserialize)]
struct TagRules {
    categories: Vec<Category>,
    mood: Mood,
    empty_post: String,
    empty_comment: String,
    short: Short,
}
#[derive(Deserialize)]
struct Category {
    name: String,
    pattern: String,
}
#[derive(Deserialize)]
struct Mood {
    name: String,
    actions: Vec<String>,
}
#[derive(Deserialize)]
struct Short {
    name: String,
    max_len: usize,
}
#[derive(Deserialize)]
struct WhereRules {
    pattern: String,
    strip: String,
    own_from: String,
    own_to: String,
}
#[derive(Deserialize)]
struct RiskRules {
    prefix: String,
    suffix: String,
    words: HashMap<String, Vec<String>>,
    you: String,
    person_name: String,
    phone: String,
    mail: String,
    not_person_where: Vec<String>,
    near_chars: usize,
    /// المدح لازم يكون قريب من اسم المنظمة (عدد حروف)
    praise_chars: usize,
    max_hits: usize,
    dup_min_len: usize,
    dup_min_count: usize,
    labels: HashMap<String, [String; 2]>,
    spam_note: String,
    /// لغات زيادة (عربيزي، إنكليزي، ألماني...): نفس الفئات بس بحدود كلمة غير
    #[serde(default)]
    langs: std::collections::BTreeMap<String, Lang>,
    /// السياق: نفي، كلام عن الحالك، مزح، اقتباس...
    #[serde(default)]
    context: ContextRules,
    /// كلمات بتطابق بالغلط (فخرا = فـ + خرا): ما بتنحسب
    #[serde(default)]
    except: HashSet<String>,
}

#[derive(Deserialize, Default)]
struct Lang {
    /// إذا فاضيين منستعمل حدود الكلمة العادية (أي حرف أو رقم)
    #[serde(default)]
    prefix: Option<String>,
    #[serde(default)]
    suffix: Option<String>,
    /// حروف بدل حروف: a=@/4، i=1/!، o=0، s=$، وحرف علة = *
    #[serde(default)]
    leet: bool,
    #[serde(default)]
    words: HashMap<String, Vec<String>>,
    #[serde(default)]
    you: Option<String>,
}

#[derive(Deserialize, Default)]
struct ContextRules {
    /// قبل الكلمة مباشرة: "مو حمار"، "not stupid"، "nicht dumm"
    #[serde(default)]
    negation: Option<String>,
    /// الكلام عن حالك: "انا غبي"، "I'm an idiot"، "ich bin blöd"
    #[serde(default)]
    self_ref: Option<String>,
    /// نقل كلام غيرك: "قال عني كذاب"، "called me a liar"
    #[serde(default)]
    quote: Option<String>,
    /// المسبة على شي مش شخص: "يلعن هالحياة"، "fuck this weather"
    #[serde(default)]
    not_person_after: Option<String>,
    /// ضحك ومزح: "ههههه"، 😂، lol
    #[serde(default)]
    laugh: Option<String>,
    /// الإهانة الخفيفة والاتهام لازم يكونوا قريبين من "انت/يا..." بهالمسافة (حروف)
    #[serde(default)]
    near_you: usize,
    /// أو رد قصير (حروف)
    #[serde(default)]
    short_reply: usize,
}

/// تعبير منتظم بنفس سلوك بايثون.
/// الشكل الشائع `(?<![X])...(?![Y])` (حدود كلمة) بيتحوّل لتعبير عادي سريع
/// `(?:^|[^X])(...)(?:$|[^Y])`، والباقي بيروح لـ fancy_regex (أبطأ بكتير مع الـ lookaround).
pub enum Matcher {
    /// حدود كلمة محوّلة: المطابقة الحقيقية بالمجموعة 1
    Bounded(regex::Regex),
    Plain(regex::Regex),
    Fancy(Regex),
}

impl Matcher {
    fn find_all<'t>(&self, t: &'t str) -> Vec<(usize, &'t str)> {
        match self {
            Matcher::Fancy(re) => re.find_iter(t).filter_map(Result::ok).map(|m| (m.start(), m.as_str())).collect(),
            Matcher::Plain(re) => re.find_iter(t).map(|m| (m.start(), m.as_str())).collect(),
            Matcher::Bounded(re) => {
                let mut out = Vec::new();
                let mut at = 0;
                while at <= t.len() {
                    let Some(g) = re.captures_at(t, at).and_then(|c| c.get(1)) else { break };
                    out.push((g.start(), g.as_str()));
                    at = if g.end() > at { g.end() } else { at + t[at..].chars().next().map_or(1, char::len_utf8) };
                }
                out
            }
        }
    }

    fn is_match(&self, t: &str) -> bool {
        match self {
            Matcher::Fancy(re) => re.is_match(t).unwrap_or(false),
            Matcher::Plain(re) | Matcher::Bounded(re) => re.is_match(t),
        }
    }

    /// المجموعة 1 من أول مطابقة (للأنماط العادية بس)
    fn group1<'t>(&self, t: &'t str) -> Option<&'t str> {
        match self {
            Matcher::Fancy(re) => re.captures(t).ok().flatten().and_then(|c| c.get(1)).map(|m| m.as_str()),
            Matcher::Plain(re) => re.captures(t).and_then(|c| c.get(1)).map(|m| m.as_str()),
            Matcher::Bounded(_) => None,
        }
    }
}

/// كذا تعبير (لغة لكل واحد) كأنهن واحد
#[derive(Default)]
pub struct Multi(Vec<Matcher>);

impl Multi {
    fn find_all<'t>(&self, t: &'t str) -> Vec<(usize, &'t str)> {
        let mut v: Vec<(usize, &'t str)> = self.0.iter().flat_map(|m| m.find_all(t)).collect();
        v.sort_by_key(|x| x.0);
        v
    }
    fn is_match(&self, t: &str) -> bool {
        self.0.iter().any(|m| m.is_match(t))
    }
}

/// حرف بدل حرف (leet): f*ck، @ss، sh1t، $hit
fn leet_class(c: char) -> Option<&'static str> {
    Some(match c {
        'a' => "[a@4*]",
        'e' => "[e3*]",
        'i' => "[i1!*]",
        'o' => "[o0*]",
        'u' => "[u*]",
        's' => "[s$5]",
        _ => return None,
    })
}

/// كلمة القائمة بتتحمّل المطّ (حمااار، stuuupid): النص بينضغط لحرفين بالكتير، وكل حرف بالكلمة بيقبل حرف أو حرفين.
/// الفراغ بيقبل أي عدد فراغات. وبالإنكليزي/الألماني الحروف البديلة.
fn tolerant(p: &str, leet: bool) -> String {
    let cs: Vec<char> = p.chars().collect();
    let mut out = String::with_capacity(p.len() * 3);
    let mut i = 0;
    let mut class = false;
    while i < cs.len() {
        let c = cs[i];
        if c == '\\' {
            out.push(c);
            if let Some(&n) = cs.get(i + 1) {
                out.push(n);
                i += 2;
                if (n == 'p' || n == 'P') && cs.get(i) == Some(&'{') {
                    while i < cs.len() {
                        out.push(cs[i]);
                        i += 1;
                        if cs[i - 1] == '}' {
                            break;
                        }
                    }
                }
                continue;
            }
            i += 1;
            continue;
        }
        if class {
            out.push(c);
            class = c != ']';
            i += 1;
            continue;
        }
        match c {
            '[' => {
                class = true;
                out.push(c);
            }
            '(' if cs.get(i + 1) == Some(&'?') => {
                out.push_str("(?");
                i += 2;
                while i < cs.len() {
                    out.push(cs[i]);
                    i += 1;
                    if matches!(cs[i - 1], ':' | ')' | '=' | '!') {
                        break;
                    }
                }
                continue;
            }
            ' ' => out.push_str("\\s+"),
            c if c.is_alphabetic() => {
                let quantified = matches!(cs.get(i + 1), Some('?' | '*' | '+' | '{'));
                let one = match leet.then(|| leet_class(c)).flatten() {
                    Some(k) => k.to_string(),
                    None => c.to_string(),
                };
                out.push_str(&one);
                if !quantified {
                    out.push_str("{1,2}");
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// حدود الكلمة: `(?<![X])` بالأول و`(?![Y])` بالآخر، وما في lookaround بالنص
fn word_bounds(p: &str) -> Option<(&str, &str, &str)> {
    let rest = p.strip_prefix("(?<![")?;
    let (lb, rest) = rest.split_once("])")?;
    let i = rest.rfind("(?![")?;
    let (core, la) = (&rest[..i], rest[i + 4..].strip_suffix("])")?);
    if core.contains("(?<") || core.contains("(?=") || core.contains("(?!") || lb.contains(']') || la.contains(']') {
        return None;
    }
    Some((lb, core, la))
}

/// \w تبع بايثون = حرف أو رقم أو _ (بدون علامات التشكيل)
fn compile(pattern: &str, ignore_case: bool) -> Result<Matcher, String> {
    let p = pattern.replace("\\w", "[\\p{L}\\p{N}_]");
    let flags = if ignore_case { "(?i)" } else { "" };
    let bad = |e: String| format!("قاعدة غلط بـ rules.json: {e}\n{pattern}");
    if let Some((lb, core, la)) = word_bounds(&p) {
        let fast = format!("{flags}(?:^|[^{lb}])({core})(?:$|[^{la}])");
        if let Ok(re) = regex::Regex::new(&fast) {
            return Ok(Matcher::Bounded(re));
        }
    }
    if !p.contains("(?<") && !p.contains("(?=") && !p.contains("(?!") {
        return regex::Regex::new(&format!("{flags}{p}")).map(Matcher::Plain).map_err(|e| bad(e.to_string()));
    }
    Regex::new(&format!("{flags}{p}")).map(Matcher::Fancy).map_err(|e| bad(e.to_string()))
}

/// قواعد السياق بعد ما انبنت
struct Ctx {
    negation: Option<Matcher>,
    self_ref: Option<Matcher>,
    quote: Option<Matcher>,
    not_person_after: Option<Matcher>,
    laugh: Option<Matcher>,
    near_you: usize,
    short_reply: usize,
}

/// آخر n حرف قبل i، وأول n حرف بعد j
fn before(t: &str, i: usize, n: usize) -> &str {
    let s = t[..i].char_indices().rev().nth(n.saturating_sub(1)).map_or(0, |x| x.0);
    &t[s..i]
}
fn after(t: &str, j: usize, n: usize) -> &str {
    let e = t[j..].char_indices().nth(n).map_or(t.len(), |x| j + x.0);
    &t[j..e]
}

pub struct Engine {
    cats: Vec<(String, Matcher)>,
    mood: Mood,
    empty_post: String,
    empty_comment: String,
    short: Short,
    where_re: Matcher,
    where_strip: Vec<char>,
    own_from: String,
    own_to: String,
    words: HashMap<String, Multi>,
    you: Multi,
    ctx: Ctx,
    person_name: Matcher,
    phone: Matcher,
    mail: Matcher,
    owner_re: Matcher,
    risk: RiskRules,
    /// بصمة القواعد: إذا تغيّرت، منعيد التحليل
    pub fingerprint: String,
}

impl Engine {
    pub fn new(rules_json: &str) -> Result<Engine, String> {
        let r: RulesFile = serde_json::from_str(rules_json).map_err(|e| format!("rules.json مش صالح: {e}"))?;
        let cats = r
            .tags
            .categories
            .iter()
            .map(|c| Ok((c.name.clone(), compile(&c.pattern, true)?)))
            .collect::<Result<Vec<_>, String>>()?;
        // كل لغة بحدود كلمتها؛ اللغات يلي إلها نفس الحدود بتنجمع بتعبير واحد (أسرع)
        let latin = ("(?<![\\p{L}\\p{N}])".to_string(), "(?![\\p{L}\\p{N}])".to_string());
        let mut groups: Vec<((String, String, bool), HashMap<String, Vec<String>>)> = Vec::new();
        let mut put = |key: (String, String, bool), words: &HashMap<String, Vec<String>>| {
            let i = match groups.iter().position(|g| g.0 == key) {
                Some(i) => i,
                None => {
                    groups.push((key, HashMap::new()));
                    groups.len() - 1
                }
            };
            for (k, list) in words {
                groups[i].1.entry(k.clone()).or_default().extend(list.iter().cloned());
            }
        };
        put((r.risk.prefix.clone(), r.risk.suffix.clone(), false), &r.risk.words);
        for l in r.risk.langs.values() {
            let pre = l.prefix.clone().unwrap_or_else(|| latin.0.clone());
            let suf = l.suffix.clone().unwrap_or_else(|| latin.1.clone());
            put((pre, suf, l.leet), &l.words);
        }
        let mut words: HashMap<String, Multi> = HashMap::new();
        for ((pre, suf, leet), lists) in &groups {
            for (k, list) in lists {
                if list.is_empty() {
                    continue;
                }
                let alts: Vec<String> = list.iter().map(|w| tolerant(w, *leet)).collect();
                let p = format!("{pre}(?:{}){suf}", alts.join("|"));
                words.entry(k.clone()).or_default().0.push(compile(&p, false)?);
            }
        }
        let mut you = Multi(vec![compile(&r.risk.you, false)?]);
        for l in r.risk.langs.values() {
            if let Some(y) = &l.you {
                you.0.push(compile(y, false)?);
            }
        }
        let c = &r.risk.context;
        let opt = |p: &Option<String>| p.as_deref().filter(|p| !p.is_empty()).map(|p| compile(p, true)).transpose();
        let ctx = Ctx {
            negation: opt(&c.negation)?,
            self_ref: opt(&c.self_ref)?,
            quote: opt(&c.quote)?,
            not_person_after: opt(&c.not_person_after)?,
            laugh: opt(&c.laugh)?,
            near_you: c.near_you,
            short_reply: c.short_reply,
        };
        for key in ["groups", "dehum", "slur", "violence", "sexual", "degrading", "mild", "political", "accuse", "private", "orgs", "praise", "public", "news"] {
            if !words.contains_key(key) {
                return Err(format!("rules.json: ناقصة قائمة الكلمات \"{key}\""));
            }
        }
        for key in [
            "hate", "slur", "violence", "violence_news", "sexual_person", "sexual", "degrading_person", "degrading_public", "degrading",
            "mild", "political", "defamation", "contact", "private", "orgs_praise", "spam",
        ] {
            if !r.risk.labels.contains_key(key) {
                return Err(format!("rules.json: ناقص الاسم \"{key}\" بـ labels"));
            }
        }
        Ok(Engine {
            cats,
            where_re: compile(&r.where_.pattern, false)?,
            where_strip: r.where_.strip.chars().collect(),
            own_from: r.where_.own_from,
            own_to: r.where_.own_to,
            words,
            you,
            ctx,
            person_name: compile(&r.risk.person_name, false)?,
            phone: compile(&r.risk.phone, false)?,
            mail: compile(&r.risk.mail, false)?,
            owner_re: compile("^(.+?) (?:commented on|replied to) ", false)?,
            mood: r.tags.mood,
            empty_post: r.tags.empty_post,
            empty_comment: r.tags.empty_comment,
            short: r.tags.short,
            risk: r.risk,
            fingerprint: format!("{:08x}", fnv_bytes(rules_json.as_bytes())),
        })
    }

    /// من ZIP الخام لقائمة العناصر الكاملة (مرتبة حسب الوقت)
    pub fn build(
        &self,
        raw: &RawExport,
        decisions: &HashMap<String, (String, String)>,
        date_fmt: &dyn Fn(i64) -> String,
    ) -> Result<Vec<Item>, String> {
        let mut items = self.rows_from(raw, date_fmt)?;
        for it in items.iter_mut() {
            self.classify(it);
        }
        self.risk_all(&mut items);
        for it in items.iter_mut() {
            it.pii = privacy::scan(&it.text);
            privacy::photo_flags(&it.geo, &mut it.pii);
        }
        let mut seen: HashMap<String, u32> = HashMap::new();
        for it in items.iter_mut() {
            let key = match it.kind.as_str() {
                KIND_POST => format!("P{}:{:08x}", it.ts, fnv_utf16(&it.text)),
                KIND_COMMENT => format!("C{}:{:08x}", it.ts, fnv_utf16(&it.text)),
                KIND_MESSAGE => format!("M{}:{:08x}", it.ts, fnv_utf16(&format!("{}|{}", it.where_, it.text))),
                _ => format!("R{}:{:08x}", it.ts, fnv_utf16(&format!("{}|{}|{}", it.action, it.where_, it.note))),
            };
            if let Some((cl, clw)) = decisions.get(&key) {
                it.cl = cl.clone();
                it.clw = clw.clone();
            }
            let n = seen.entry(key.clone()).or_insert(0);
            *n += 1;
            it.uid = if *n > 1 { format!("{key}#{n}") } else { key };
        }
        Ok(items)
    }

    // ===== build.py =====
    fn owner_name(&self, comments: &[Value]) -> String {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for c in comments {
            let title = fx(c.get("title").and_then(Value::as_str).unwrap_or(""));
            if let Some(name) = self.owner_re.group1(&title) {
                match counts.iter_mut().find(|(n, _)| n == name) {
                    Some(e) => e.1 += 1,
                    None => counts.push((name.to_string(), 1)),
                }
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1));
        counts.into_iter().next().map(|c| c.0).unwrap_or_default()
    }

    /// اسم صاحب الحساب لما العناوين مش بالإنكليزي: من ملف الحساب، أو الشخص الموجود بأكتر المحادثات
    fn owner_fallback(profile: Option<&str>, threads: &[Value]) -> String {
        if let Some(p) = profile.and_then(|s| serde_json::from_str::<Value>(s).ok()) {
            if let Some(n) = find_key(&p, "full_name") {
                return fx(&n);
            }
        }
        let mut count: HashMap<String, usize> = HashMap::new();
        for t in threads {
            let names: HashSet<String> = t
                .get("participants")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().or_else(|| p.get("name").and_then(Value::as_str)))
                .map(fx)
                .collect();
            for n in names {
                *count.entry(n).or_insert(0) += 1;
            }
        }
        let mut v: Vec<(String, usize)> = count.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        match v.as_slice() {
            [(n, c), rest @ ..] if *c >= 2 && rest.first().map_or(true, |r| r.1 < *c) => n.clone(),
            _ => String::new(),
        }
    }

    fn rows_from(&self, raw: &RawExport, date_fmt: &dyn Fn(i64) -> String) -> Result<Vec<Item>, String> {
        let mut posts: Vec<Value> = Vec::new();
        for s in &raw.posts {
            let v: Value = serde_json::from_str(s).map_err(|e| format!("ملف المنشورات تالف: {e}"))?;
            posts.extend(list_in(v, &["status_updates", "posts_v2", "posts"]));
        }
        let comments: Vec<Value> = match &raw.comments {
            Some(s) => {
                let v: Value = serde_json::from_str(s).map_err(|e| format!("ملف الكومنتات تالف: {e}"))?;
                list_in(v, &["comments_v2", "comments"])
            }
            None => Vec::new(),
        };
        // المجموعات وغيرها: كل عنصر منشور أو كومنت حسب محتواه
        let mut extra: Vec<Value> = Vec::new();
        for s in &raw.extra {
            let v: Value = serde_json::from_str(s).map_err(|e| format!("ملف المجموعات تالف: {e}"))?;
            extra.extend(list_in(v, &["group_posts_v2", "group_comments_v2", "comments_v2", "comments"]));
        }
        let threads: Vec<Value> = raw
            .messages
            .iter()
            .map(|f| serde_json::from_str(f).map_err(|e| format!("ملف رسائل تالف: {e}")))
            .collect::<Result<_, _>>()?;
        let mut me = self.owner_name(&comments);
        if me.is_empty() {
            me = self.owner_name(&extra);
        }
        if me.is_empty() {
            me = Self::owner_fallback(raw.profile.as_deref(), &threads);
        }
        let cut = |t: String| if me.is_empty() { t } else { t.replace(&me, "") };
        let arr = |v: &Value, k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let post_row = |p: &Value| {
            let text = arr(p, "data")
                .iter()
                .filter_map(|x| x.get("post").and_then(Value::as_str))
                .map(fx)
                .collect::<Vec<_>>()
                .join(" ");
            let mut urls = Vec::new();
            for a in arr(p, "attachments") {
                for x in arr(&a, "data") {
                    if let Some(u) = x.get("external_context").and_then(|e| e.get("url")).and_then(Value::as_str) {
                        if !u.is_empty() {
                            urls.push(u.to_string());
                        }
                    }
                }
            }
            let ts = p.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
            let mut it = new_item(KIND_POST, ts, date_fmt(ts), py_strip(&cut(fx(&s(p, "title")))), text, urls.join(" "));
            it.media = attachment_media(p);
            it.geo = privacy::photo_meta(p);
            it
        };
        let comment_row = |c: &Value| {
            let text = arr(c, "data")
                .iter()
                .filter_map(|x| x.get("comment"))
                .map(|x| fx(x.get("comment").and_then(Value::as_str).unwrap_or("")))
                .collect::<Vec<_>>()
                .join(" ");
            let ts = c.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
            let mut it = new_item(KIND_COMMENT, ts, date_fmt(ts), py_strip(&cut(fx(&s(c, "title")))), text, String::new());
            it.media = attachment_media(c);
            it.geo = privacy::photo_meta(c);
            it
        };
        let mut rows: Vec<Item> = posts.iter().map(post_row).collect();
        rows.extend(comments.iter().map(comment_row));
        // المجموعات: نفس الكومنت ممكن يكون كمان بـ comments.json، فمنضيف الجديد بس
        if !extra.is_empty() {
            let key = |i: &Item| (i.kind.clone(), i.ts, i.text.clone());
            let mut have: HashSet<(String, i64, String)> = rows.iter().map(key).collect();
            for e in &extra {
                let is_comment = arr(e, "data").iter().any(|x| x.get("comment").is_some());
                let it = if is_comment { comment_row(e) } else { post_row(e) };
                if have.insert(key(&it)) {
                    rows.push(it);
                }
            }
        }

        // اللايكات والتفاعلات: صيغتين بالتنزيل، وممكن نفس التفاعل يكون بالتنتين
        let reaction_row = |r: &Value| {
            let ts = r.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
            if r.get("label_values").is_none() {
                let kind = arr(r, "data")
                    .iter()
                    .find_map(|d| d.get("reaction").and_then(|x| x.get("reaction")).and_then(Value::as_str).map(fx))
                    .unwrap_or_default();
                let mut it = new_item(KIND_REACTION, ts, date_fmt(ts), py_strip(&cut(fx(&s(r, "title")))), String::new(), String::new());
                it.note = kind;
                return it;
            }
            let (mut kind, mut url, mut owner) = (String::new(), String::new(), String::new());
            for lv in arr(r, "label_values") {
                match lv.get("label").and_then(Value::as_str) {
                    Some("Reaction") => kind = fx(&s(&lv, "value")),
                    Some("URL") => url = s(&lv, "href"),
                    _ if lv.get("title").and_then(Value::as_str) == Some("Owner") => {
                        owner = find_label(&lv, "Name").map(|n| fx(&n)).unwrap_or_default()
                    }
                    _ => {}
                }
            }
            let mut it = new_item(KIND_REACTION, ts, date_fmt(ts), String::new(), String::new(), url);
            it.where_ = owner;
            it.note = kind;
            it
        };
        // نفس التفاعل بالصيغتين: منخلّي الأول (لحتى ما يتغيّر الـ uid والقرارات)، بس منكمّله
        // بالرابط وصاحب البوست من الصيغة الجديدة (القديمة ما فيها رابط)
        let mut seen: HashMap<(i64, String), usize> = HashMap::new();
        let files = raw.reactions_old.iter().chain(raw.reactions_new.iter());
        for f in files {
            let v: Value = serde_json::from_str(f).map_err(|e| format!("ملف التفاعلات تالف: {e}"))?;
            for r in list_in(v, &["reactions_v2", "reactions"]) {
                let it = reaction_row(&r);
                match seen.get(&(it.ts, it.note.to_lowercase())) {
                    Some(&i) => {
                        let old = &mut rows[i];
                        if old.link.is_empty() {
                            old.link = it.link;
                        }
                        if old.where_.is_empty() {
                            old.where_ = it.where_;
                        }
                    }
                    None => {
                        seen.insert((it.ts, it.note.to_lowercase()), rows.len());
                        rows.push(it);
                    }
                }
            }
        }

        // رسائل الماسنجر: بس يلي إنت كاتبها.
        // الصيغة العادية (sender_name، timestamp_ms، content) وصيغة الماسنجر المشفّر (senderName، timestamp، text)
        for v in &threads {
            let title = fx(str_of(v, &["title", "threadName"]));
            for m in arr(v, "messages") {
                let sender = fx(str_of(&m, &["sender_name", "senderName"]));
                if !me.is_empty() && sender != me {
                    continue;
                }
                let ts = match m.get("timestamp_ms").and_then(Value::as_i64) {
                    Some(ms) => ms / 1000,
                    // timestamp بالثواني أو بالميلي ثانية
                    None => m.get("timestamp").and_then(Value::as_i64).map_or(0, |t| if t > 100_000_000_000 { t / 1000 } else { t }),
                };
                let link = m.get("share").map(|x| s(x, "link")).unwrap_or_default();
                let mut it = new_item(KIND_MESSAGE, ts, date_fmt(ts), String::new(), fx(str_of(&m, &["content", "text"])), link);
                it.where_ = title.clone();
                it.media = ["photos", "videos", "gifs", "audio_files", "media"]
                    .iter()
                    .flat_map(|k| arr(&m, k))
                    .filter_map(|x| x.get("uri").and_then(Value::as_str).map(String::from))
                    .collect();
                rows.push(it);
            }
        }
        rows.sort_by_key(|r| r.ts);
        Ok(rows)
    }

    // ===== classify.py =====
    fn classify(&self, r: &mut Item) {
        let mut tags: Vec<String> =
            self.cats.iter().filter(|(_, re)| re.is_match(&r.text)).map(|(n, _)| n.clone()).collect();
        if self.mood.actions.iter().any(|a| r.action.contains(a.as_str())) {
            tags.push(self.mood.name.clone());
        }
        let t = py_strip(&r.text);
        let post_like = r.kind == KIND_POST || r.kind == KIND_COMMENT;
        if t.is_empty() {
            if post_like {
                tags.push(if r.kind == KIND_POST { self.empty_post.clone() } else { self.empty_comment.clone() });
            }
        } else if t.chars().count() < self.short.max_len {
            tags.push(self.short.name.clone());
        }
        r.tags = tags;
        // الرسائل والتفاعلات الجديدة جاية ومعها "وين"
        if r.where_.is_empty() {
            r.where_ = match self.where_re.group1(&r.action) {
                Some(m) => strip_chars(m, &self.where_strip).replace(&self.own_from, &self.own_to),
                None => String::new(),
            };
        }
    }

    // ===== risk.py =====
    fn risk_all(&self, rows: &mut [Item]) {
        let rk = &self.risk;
        let mut dup: HashMap<String, usize> = HashMap::new();
        // التكرار (سبام) منحسبه بين المنشورات والكومنتات بس
        let post_like = |r: &Item| r.kind == KIND_POST || r.kind == KIND_COMMENT;
        for r in rows.iter().filter(|r| post_like(r)) {
            if r.text.chars().count() > rk.dup_min_len {
                *dup.entry(py_strip(&norm_risk(&r.text))).or_insert(0) += 1;
            }
        }
        let w = |k: &str| &self.words[k];
        let label = |k: &str| &rk.labels[k];
        for r in rows.iter_mut() {
            let t = norm_risk(&r.text);
            let mut risk: Vec<[String; 3]> = Vec::new();
            let mut add = |key: &str, hits: Vec<&str>| {
                let set: HashSet<String> = hits.into_iter().map(py_strip).filter(|h| !rk.except.contains(h)).collect();
                let mut v: Vec<String> = set.into_iter().collect();
                v.sort();
                v.truncate(rk.max_hits);
                if !v.is_empty() {
                    let l = label(key);
                    risk.push([l[0].clone(), l[1].clone(), v.join("، ")]);
                }
            };
            // ===== على طريقة معايير مجتمع ميتا: كل تنبيه = سياسة + سياق =====

            let cx = &self.ctx;
            let m = |o: &Option<Matcher>, s: &str| o.as_ref().is_some_and(|x| x.is_match(s));
            // "مو حمار" / "انا غبي": مش إهانة لحدا
            let insult = |h: &(usize, &str)| !m(&cx.negation, before(&t, h.0, 30)) && !m(&cx.self_ref, before(&t, h.0, 30));
            // "يلعن هالحياة": مسبة عالوضع مش على شخص
            let at_thing = |h: &(usize, &str)| m(&cx.not_person_after, after(&t, h.0 + h.1.len(), 30));
            let degrading: Vec<(usize, &str)> = w("degrading").find_all(&t).into_iter().filter(insult).collect();
            let sexual = w("sexual").find_all(&t);
            // خطاب كراهية: فئة محمية + كلمة تجريد من الإنسانية أو إهانة قريبة منها
            let g = w("groups").find_all(&t);
            if !g.is_empty() {
                let mut attacks = w("dehum").find_all(&t);
                attacks.extend(degrading.iter().copied());
                add("hate", near_hits(&t, &g, &attacks, rk.near_chars));
            }
            add("slur", texts(w("slur").find_all(&t)));
            // العنف: تهديد أو دعوة. بسياق خبر (عاجل، بيان، مصادر...) أخف
            let news = w("news").is_match(&t);
            add(if news { "violence_news" } else { "violence" }, texts(w("violence").find_all(&t)));
            // الهدف: شخص عادي (رد على حدا، أو كلام موجّه "انت/يا/عليك")، أو شخصية عامة/جهة
            let direct = self.you.is_match(&t) || self.person_name.is_match(&r.text);
            let reply = (r.kind == KIND_COMMENT || r.kind == KIND_MESSAGE)
                && !r.where_.is_empty()
                && !rk.not_person_where.contains(&r.where_);
            let public = !direct && w("public").is_match(&t);
            let person = direct || (reply && !public);
            let joking = m(&cx.laugh, &r.text);
            // لكل كلمة لحالها: هل هي موجّهة لشخص؟
            // رد على حدا أو منشن باسمه، أو "انت/يا/you/du" قريبة منها (مش أي مكان بمنشور طويل)
            let yous = self.you.find_all(&t);
            let cp = |i: usize| t[..i].chars().count();
            let near = |h: &(usize, &str)| {
                let at = cp(h.0);
                yous.iter().any(|y| cp(y.0).abs_diff(at) <= cx.near_you)
            };
            // شخصية عامة/جهة قريبة من الكلمة ("يلعن روحك يا حافظ"): الإهانة إلها مش لشخص عادي
            let publics = w("public").find_all(&t);
            let at_public = |h: &(usize, &str)| {
                let at = cp(h.0);
                publics.iter().any(|p| cp(p.0).abs_diff(at) <= cx.near_you)
            };
            let tagged = self.person_name.is_match(&r.text);
            let short = r.text.chars().count() <= cx.short_reply;
            let aimed = |h: &(usize, &str)| {
                if cx.near_you == 0 {
                    return person;
                }
                // المنشن ("Ali Hassan  ...") بيوجّه أول الكلام أو الكومنت القصير بس
                let tag = tagged && (short || cp(h.0) <= 40);
                near(h) || (!at_public(h) && (tag || (reply && !public)))
            };
            // الإهانة الخفيفة والاتهام أضعف، فبدهن توجيه أوضح
            let aimed_strong = |h: &(usize, &str)| {
                if cx.near_you == 0 {
                    return person;
                }
                near(h) || ((tagged || reply) && short)
            };
            // المسبات على "الحياة/الوضع" بتنحسب عامة
            let (sex_person, sex_other): (Vec<_>, Vec<_>) = sexual.into_iter().partition(|h| aimed(h) && !at_thing(h));
            add("sexual_person", texts(sex_person));
            add("sexual", texts(sex_other));
            let (deg_person, deg_other): (Vec<_>, Vec<_>) = degrading.into_iter().partition(|h| aimed(h) && !at_thing(h));
            add("degrading_person", texts(deg_person));
            let (deg_public, deg_other): (Vec<_>, Vec<_>) = deg_other.into_iter().partition(|h| public || at_public(h));
            add("degrading_public", texts(deg_public));
            add("degrading", texts(deg_other));
            if !joking {
                add("mild", texts(w("mild").find_all(&t).into_iter().filter(|h| insult(h) && aimed_strong(h)).collect()));
            }
            let quoted = |h: &(usize, &str)| m(&cx.quote, before(&t, h.0, 30));
            add(
                "defamation",
                texts(w("accuse").find_all(&t).into_iter().filter(|h| insult(h) && aimed_strong(h) && !quoted(h)).collect()),
            );
            // "انت شبيح" لشخص بعينه أقوى من وصف سياسي عام (إذا القواعد فيها التسمية)
            let (pol_person, pol_other): (Vec<_>, Vec<_>) = w("political")
                .find_all(&t)
                .into_iter()
                .partition(|h| rk.labels.contains_key("political_person") && insult(h) && aimed_strong(h) && !at_public(h));
            if !pol_person.is_empty() {
                add("political_person", texts(pol_person));
            }
            add("political", texts(pol_other));
            // الرقم بدو 7 أرقام عالأقل والإيميل بدو @: منتخطّى التعبير البطيء إذا مش موجودين
            let mut contact =
                if r.text.chars().filter(|c| c.is_numeric()).count() >= 7 {
                    texts(self.phone.find_all(&r.text))
                } else {
                    Vec::new()
                };
            if r.text.contains('@') {
                contact.extend(texts(self.mail.find_all(&r.text)));
            }
            add("contact", contact);
            add("private", texts(w("private").find_all(&t)));
            // ذكر منظمة مسموح؛ المدح أو الدعم القريب منها مش مسموح
            let orgs = w("orgs").find_all(&t);
            if !orgs.is_empty() {
                add("orgs_praise", near_hits(&t, &orgs, &w("praise").find_all(&t), rk.praise_chars));
            }
            let k = py_strip(&t);
            if post_like(r) && r.text.chars().count() > rk.dup_min_len {
                if let Some(&n) = dup.get(&k) {
                    if n >= rk.dup_min_count {
                        let l = label("spam");
                        risk.push([l[0].clone(), l[1].clone(), rk.spam_note.replace("{n}", &n.to_string())]);
                    }
                }
            }
            r.risk = risk;
        }
    }
}

fn new_item(kind: &str, ts: i64, date: String, action: String, text: String, link: String) -> Item {
    Item {
        uid: String::new(),
        kind: kind.into(),
        date,
        ts,
        action,
        text,
        link,
        tags: Vec::new(),
        where_: String::new(),
        risk: Vec::new(),
        cl: "K".into(),
        clw: String::new(),
        media: Vec::new(),
        note: String::new(),
        pii: Vec::new(),
        geo: Vec::new(),
    }
}

/// الصور/الفيديوهات المرفقة (attachments[].data[].media.uri)
fn attachment_media(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for a in v.get("attachments").and_then(Value::as_array).into_iter().flatten() {
        for d in a.get("data").and_then(Value::as_array).into_iter().flatten() {
            if let Some(u) = d.get("media").and_then(|m| m.get("uri")).and_then(Value::as_str) {
                out.push(u.to_string());
            }
        }
    }
    out
}

/// بيدوّر على {"label": label, "value": ...} بأي عمق (صيغة التفاعلات الجديدة)
fn find_label(v: &Value, label: &str) -> Option<String> {
    match v {
        Value::Object(o) => {
            if o.get("label").and_then(Value::as_str) == Some(label) {
                return o.get("value").and_then(Value::as_str).map(String::from);
            }
            o.values().find_map(|x| find_label(x, label))
        }
        Value::Array(a) => a.iter().find_map(|x| find_label(x, label)),
        _ => None,
    }
}

/// أول قيمة نصية لمفتاح key بأي عمق
fn find_key(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(o) => {
            if let Some(s) = o.get(key).and_then(Value::as_str) {
                return Some(s.to_string());
            }
            o.values().find_map(|x| find_key(x, key))
        }
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// الكلمات من القائمتين يلي بعدهن عن بعض أقل من within حرف
fn near_hits<'t>(t: &str, a: &[(usize, &'t str)], b: &[(usize, &'t str)], within: usize) -> Vec<&'t str> {
    let cp = |i: usize| t[..i].chars().count() as i64;
    let mut out = Vec::new();
    for x in a {
        for y in b {
            if (cp(x.0) - cp(y.0)).abs() < within as i64 {
                out.push(x.1);
                out.push(y.1);
            }
        }
    }
    out
}

fn texts(v: Vec<(usize, &str)>) -> Vec<&str> {
    v.into_iter().map(|x| x.1).collect()
}

/// النص المشوّه (UTF-8 مقروء كـ latin1) بيرجع عربي
pub fn fx(s: &str) -> String {
    if s.chars().any(|c| c as u32 > 255) {
        return s.to_string();
    }
    String::from_utf8(s.chars().map(|c| c as u8).collect()).unwrap_or_else(|_| s.to_string())
}

/// str.isspace() تبع بايثون
fn py_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\x1c'..='\x1f' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
        | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}
pub fn py_strip(s: &str) -> String {
    s.trim_matches(py_space).to_string()
}
fn strip_chars(s: &str, chars: &[char]) -> String {
    s.trim_matches(|c| chars.contains(&c)).to_string()
}

/// norm() تبع risk.py، وفوقها:
/// - الألماني: ä→ae، ö→oe، ü→ue، ß→ss
/// - المطّ: أكتر من حرفين متل بعض بيصيروا حرفين (حمااااار ← حماار، stuuupid ← stuupid)
/// - الحروف المفرّقة: "ح م ا ر" و "ح.م.ا.ر" و "f.u.c.k" ← كلمة وحدة
pub fn norm_risk(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.to_lowercase().chars() {
        match c {
            '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}' | '\u{200c}' | '\u{200d}' => {}
            'أ' | 'إ' | 'آ' => s.push('ا'),
            'ة' => s.push('ه'),
            'ى' | 'ئ' => s.push('ي'),
            'ؤ' => s.push('و'),
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'ß' => s.push_str("ss"),
            c => s.push(c),
        }
    }
    // المطّ
    let mut out = String::with_capacity(s.len());
    let (mut prev, mut run) = ('\0', 0);
    for c in s.chars() {
        run = if c == prev { run + 1 } else { 1 };
        prev = c;
        if run <= 2 || !c.is_alphabetic() {
            out.push(c);
        }
    }
    join_split_letters(&out)
}

/// 3 حروف مفردة أو أكتر ورا بعض، مفصولين بفراغ أو . - _ * · ← كلمة وحدة
fn join_split_letters(s: &str) -> String {
    let sep = |c: char| matches!(c, ' ' | '.' | '-' | '_' | '*' | '·' | '•' | '/');
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        let alone = |k: usize| cs[k].is_alphabetic() && (k == 0 || !cs[k - 1].is_alphanumeric()) && cs.get(k + 1).is_none_or(|n| !n.is_alphanumeric());
        if alone(i) {
            // كم حرف مفرد ورا بعض
            let mut letters = vec![i];
            let mut k = i + 1;
            loop {
                let mut j = k;
                while j < cs.len() && sep(cs[j]) && j - k < 3 {
                    j += 1;
                }
                if j > k && j < cs.len() && alone(j) {
                    letters.push(j);
                    k = j + 1;
                } else {
                    break;
                }
            }
            if letters.len() >= 3 {
                out.extend(letters.iter().map(|&k| cs[k]));
                i = letters.last().unwrap() + 1;
                continue;
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

pub fn fnv_bytes(b: &[u8]) -> u32 {
    b.iter().fold(0x811c9dc5u32, |x, &c| (x ^ c as u32).wrapping_mul(0x01000193))
}
/// نفس بصمة JS (على وحدات UTF-16)، لتضل مفاتيح القرارات القديمة صالحة
pub fn fnv_utf16(s: &str) -> u32 {
    s.encode_utf16().fold(0x811c9dc5u32, |x, c| (x ^ c as u32).wrapping_mul(0x01000193))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    pub fn decisions() -> HashMap<String, (String, String)> {
        let m: HashMap<String, [String; 2]> =
            std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/private/decisions.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        m.into_iter().map(|(k, v)| (k, (v[0].clone(), v[1].clone()))).collect()
    }

    /// العناصر المتوقعة من العارض الأصلي (عارض-فيسبوك.html) يلي طلع من سكربتات البايثون
    pub fn golden() -> Option<(Vec<Item>, Vec<Value>)> {
        let base = project().join("json/your_facebook_activity");
        let html = std::fs::read_to_string(project().join("عارض-فيسبوك.html")).ok()?;
        let raw = RawExport {
            posts: vec![std::fs::read_to_string(base.join("posts/your_posts__check_ins__photos_and_videos_1.json")).ok()?],
            comments: Some(std::fs::read_to_string(base.join("comments_and_reactions/comments.json")).ok()?),
            ..Default::default()
        };
        let i = html.find("const DATA=")? + "const DATA=".len();
        let j = i + html[i..].find(";\nconst KEY=")?;
        let expected: Vec<Value> = serde_json::from_str(&html[i..j]).unwrap();
        let engine = Engine::new(include_str!("../resources/rules.json")).unwrap();
        // العارض الأصلي انبنى على توقيت UTC
        let utc = |ts: i64| chrono::DateTime::from_timestamp(ts, 0).unwrap().format("%Y-%m-%d %H:%M").to_string();
        let t = std::time::Instant::now();
        let items = engine.build(&raw, &decisions(), &utc).unwrap();
        eprintln!("تحليل {} عنصر: {:?}", items.len(), t.elapsed());
        Some((items, expected))
    }

    #[test]
    fn golden_matches_python_pipeline() {
        let Some((got, expected)) = golden() else {
            eprintln!("ملفات البيانات مش موجودة، تخطّيت الاختبار");
            return;
        };
        assert_eq!(got.len(), expected.len(), "عدد العناصر");
        let mut bad = 0;
        for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
            let mut gv = serde_json::to_value(g).unwrap();
            // التنبيهات (risk) تغيّرت عن البايثون عن قصد (قواعد ميتا)، وإلها اختبار جودة لحالها
            for k in ["uid", "media", "note", "risk", "pii", "geo"] {
                gv.as_object_mut().unwrap().remove(k);
            }
            let mut e = e.clone();
            e.as_object_mut().unwrap().remove("risk");
            if gv != e {
                bad += 1;
                if bad <= 5 {
                    eprintln!("#{i}\n got {gv}\n exp {e}");
                }
            }
        }
        assert_eq!(bad, 0, "عناصر مختلفة عن البايثون");
        let ids: HashSet<_> = got.iter().map(|g| &g.uid).collect();
        assert_eq!(ids.len(), got.len(), "المعرّفات لازم تكون فريدة");
    }

    /// جودة التنبيهات: منقارنها مع المراجعة اليدوية للـ 1,161 عنصر (pool.json):
    /// يلي قال عنهن "احذف/أرشف" هنّ المشكلة الحقيقية، والباقي "خليه".
    #[test]
    fn risk_flags_match_manual_review() {
        let Some((items, _)) = golden() else { return };
        let Ok(pool) = std::fs::read_to_string(project().join("pool.json")) else { return };
        let pool: HashSet<usize> = serde_json::from_str::<Vec<usize>>(&pool).unwrap().into_iter().collect();
        let lv = |l: &str| match l {
            "عالي" => 3,
            "متوسط" => 2,
            "منخفض" => 1,
            _ => 0,
        };
        let rl = |it: &Item| it.risk.iter().map(|c| lv(&c[1])).max().unwrap_or(0);
        let bad = |i: usize| items[i].cl != "K";
        let mut per: Vec<(String, usize, usize)> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            let seen: HashSet<&String> = it.risk.iter().map(|c| &c[0]).collect();
            for c in seen {
                let key = format!("{} | {}", it.risk.iter().find(|x| &x[0] == c).unwrap()[1], c);
                match per.iter_mut().find(|p| p.0 == key) {
                    Some(p) => {
                        p.1 += 1;
                        p.2 += pool.contains(&i) as usize * bad(i) as usize;
                    }
                    None => per.push((key, 1, pool.contains(&i) as usize * bad(i) as usize)),
                }
            }
        }
        per.sort_by(|a, b| b.1.cmp(&a.1));
        for p in &per {
            eprintln!("{:>4} علّم، {:>4} منهن المراجعة قالت احذف ({:>3.0}%)  {}", p.1, p.2, p.2 as f64 * 100.0 / p.1 as f64, p.0);
        }
        // منقيس بس على يلي انراجع (pool). "احذف" (D) = إساءة حقيقية، "أرشف" (A) = غالباً سمعة/سياسة
        let reviewed = |i: &usize| pool.contains(i);
        let is_d = |i: usize| items[i].cl == "D";
        let total_d = pool.iter().filter(|&&i| is_d(i)).count();
        if let Ok(p) = std::env::var("RISK_DUMP") {
            let rows: Vec<Value> = items.iter().enumerate().map(|(i, it)| serde_json::json!({"i": i, "cl": it.cl, "pool": pool.contains(&i), "risk": it.risk, "text": it.text.chars().take(140).collect::<String>(), "where": it.where_})).collect();
            std::fs::write(p, serde_json::to_string(&rows).unwrap()).unwrap();
        }
        let total_bad = pool.iter().filter(|&&i| bad(i)).count();
        let mut result = (0.0, 0.0);
        for t in [2, 3] {
            let flagged: Vec<usize> = (0..items.len()).filter(|&i| rl(&items[i]) >= t).collect();
            let rev: Vec<usize> = flagged.iter().copied().filter(reviewed).collect();
            let precision = rev.iter().filter(|&&i| bad(i)).count() as f64 / rev.len().max(1) as f64;
            let recall_d = rev.iter().filter(|&&i| is_d(i)).count() as f64 / total_d as f64;
            let recall_bad = rev.iter().filter(|&&i| bad(i)).count() as f64 / total_bad as f64;
            eprintln!(
                "مستوى ≥{t}: {} تنبيه ({} منهن انراجعوا): دقة {:.0}%، بيلقط {:.0}% من 'احذف' و{:.0}% من 'احذف+أرشف'",
                flagged.len(),
                rev.len(),
                precision * 100.0,
                recall_d * 100.0,
                recall_bad * 100.0
            );
            if t == 2 {
                result = (precision, recall_d);
            }
        }
        assert!(result.0 >= 0.68, "دقة التنبيهات نزلت: {:.2}", result.0);
        assert!(result.1 >= 0.82, "صار يفوّت كتير من الإساءات الحقيقية: {:.2}", result.1);
    }
    #[test]
    fn messages_and_reactions() {
        let engine = Engine::new(include_str!("../resources/rules.json")).unwrap();
        let raw = RawExport {
            comments: Some(r#"{"comments_v2":[{"timestamp":10,"title":"Me commented on Ali's post.","data":[{"comment":{"comment":"hi"}}]}]}"#.into()),
            messages: vec![r#"{"title":"Ali","messages":[
                {"sender_name":"Me","timestamp_ms":20000,"content":"Ø³Ù\u0084Ø§Ù\u0085 Ù\u008aØ§ Ø­Ù\u0085Ø§Ø±","photos":[{"uri":"m/p.jpg"}]},
                {"sender_name":"Ali","timestamp_ms":21000,"content":"not mine"}]}"#.into()],
            reactions_old: vec![r#"[{"timestamp":30,"data":[{"reaction":{"reaction":"LOVE","actor":"Me"}}],"title":"Me reacted to Sara's post."}]"#.into()],
            reactions_new: Some(r#"[{"timestamp":30,"label_values":[{"label":"Reaction","value":"Love"},{"label":"URL","href":"https://www.facebook.com/p/1"}]},
                {"timestamp":40,"label_values":[{"label":"Reaction","value":"Like"},{"label":"URL","href":"https://x"},
                 {"dict":[{"dict":[{"label":"Name","value":"Page"}]}],"title":"Owner"}]}]"#.into()),
            ..Default::default()
        };
        let items = engine.build(&raw, &HashMap::new(), &|ts| ts.to_string()).unwrap();
        let kinds: Vec<&str> = items.iter().map(|i| i.kind.as_str()).collect();
        assert_eq!(kinds, [KIND_COMMENT, KIND_MESSAGE, KIND_REACTION, KIND_REACTION], "رسالة وحدة إلي، وتفاعل مكرر بينحسب مرة");
        let msg = &items[1];
        assert_eq!(msg.text, "سلام يا حمار");
        assert_eq!(msg.where_, "Ali");
        assert_eq!(msg.media, ["m/p.jpg"]);
        assert!(msg.risk.iter().any(|r| r[0] == "إهانة مهينة لشخص"), "الرسالة لشخص، فالإهانة موجهة: {:?}", msg.risk);
        assert_eq!((items[2].note.as_str(), items[2].where_.as_str()), ("LOVE", "Sara"));
        assert_eq!(items[2].link, "https://www.facebook.com/p/1", "الرابط من الصيغة الجديدة بينضاف للتفاعل المكرر");
        assert_eq!((items[3].note.as_str(), items[3].where_.as_str(), items[3].link.as_str()), ("Like", "Page", "https://x"));
        assert!(items.iter().all(|i| !i.uid.is_empty()));
    }

    /// أسماء التنبيهات لنص واحد (كومنت بدون رد)
    fn flags(text: &str) -> Vec<String> {
        static E: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
        let e = E.get_or_init(|| Engine::new(include_str!("../resources/rules.json")).unwrap());
        let mut items = [new_item(KIND_COMMENT, 0, String::new(), String::new(), text.into(), String::new())];
        e.risk_all(&mut items);
        items[0].risk.iter().map(|r| r[0].clone()).collect()
    }

    const PERSON: &str = "إهانة مهينة لشخص";
    const SEX_PERSON: &str = "إهانة جنسية أو بذيئة لشخص";
    const SEX: &str = "ألفاظ بذيئة";
    const MILD: &str = "إهانة خفيفة لشخص";
    const VIOLENCE: &str = "تحريض على العنف أو تهديد";
    const HATE: &str = "خطاب كراهية ضد فئة محمية";

    fn has(text: &str, label: &str) -> bool {
        flags(text).iter().any(|f| f == label)
    }

    #[test]
    fn risk_arabic_dialects_and_tricks() {
        assert!(has("انت حمار", PERSON));
        assert!(has("انت حماااااار", PERSON), "مطّ");
        assert!(has("انت ح م ا ر", PERSON), "حروف مفرّقة");
        assert!(has("انت ح.م.ا.ر", PERSON), "حروف بنقط");
        assert!(has("يا خول", SEX_PERSON), "مصري");
        assert!(has("انت متناك", SEX_PERSON), "مصري");
        assert!(has("يا خبل", MILD), "خليجي");
        assert!(has("انت مكلخ", MILD), "مغربي");
        assert!(has("رح اقتلك", VIOLENCE));
        assert!(has("الاكراد حشرات", HATE));
    }

    #[test]
    fn risk_context_reduces_false_alarms() {
        assert!(!has("انت مو حمار", PERSON), "نفي");
        assert!(!has("انا حمار يا اخي", PERSON), "عن حالي");
        assert!(!has("يلعن هالحياة يا رجل", PERSON), "مسبة عالحياة مش على شخص");
        // كلمة بآخر منشور طويل، و"يا" بأوله: مش موجّهة
        let long = format!("يا جماعة {} والوضع صار خرا", "الكهربا مقطوعة من الصبح والمي كمان ".repeat(3));
        assert!(!has(&long, PERSON), "{:?}", flags(&long));
        assert!(!has("بشار الاسد حمار", PERSON), "شخصية عامة");
        assert!(!has("نشرنا فخرا بالانجاز", PERSON), "فخرا مش فـ+خرا");
    }

    #[test]
    fn risk_arabizi() {
        assert!(has("enta 7mar", PERSON));
        assert!(has("ya kalb", PERSON));
        assert!(has("kosomak ya 7mar", SEX_PERSON));
        assert!(has("ra7 e2tlak", VIOLENCE));
        assert!(has("enta ghabi", MILD));
    }

    #[test]
    fn risk_english() {
        assert!(has("you are an idiot", MILD));
        assert!(has("u r a stuuupid loser", MILD), "مطّ");
        assert!(has("you're a f*cking idiot", SEX_PERSON), "leet");
        assert!(has("shut up you a$$hole", PERSON), "leet");
        assert!(has("I will kill you", VIOLENCE));
        assert!(has("muslims are animals", HATE));
        assert!(!has("you are not stupid", MILD), "نفي");
        assert!(!has("I'm so stupid lol you know", MILD), "عن حالي");
        let life = flags("you know what, fuck this life");
        assert!(!life.contains(&SEX_PERSON.to_string()) && life.contains(&SEX.to_string()), "{life:?}");
        assert!(flags("thank you so much, see you tomorrow").is_empty());
    }

    #[test]
    fn risk_german() {
        assert!(has("du bist ein Arschloch", PERSON));
        assert!(has("du Hurensohn", SEX_PERSON));
        assert!(has("du bist dumm", MILD));
        assert!(has("ich bring dich um", VIOLENCE));
        assert!(has("Ausländer sind Ratten", HATE), "ä ← ae");
        assert!(!has("du bist nicht dumm", MILD), "نفي");
        assert!(flags("Danke dir, bis morgen!").is_empty());
    }

    #[test]
    fn tolerant_patterns_and_normalisation() {
        assert_eq!(tolerant("ab", false), "a{1,2}b{1,2}");
        assert_eq!(tolerant("ab?\\w*", false), "a{1,2}b?\\w*");
        assert_eq!(tolerant("(?:as) s", true), "(?:[a@4*]{1,2}[s$5]{1,2})\\s+[s$5]{1,2}");
        assert_eq!(tolerant("[^a]x{2}", false), "[^a]x{2}");
        assert_eq!(norm_risk("حماااااار"), "حماار");
        assert_eq!(norm_risk("ح م ا ر يا"), "حمار يا");
        assert_eq!(norm_risk("Blöde Straße"), "bloede strasse");
        assert_eq!(norm_risk("و من"), "و من", "حرفين مفردين ما بيلزقوا");
    }

    #[test]
    fn mojibake_is_fixed() {
        assert_eq!(fx("Ø³Ù\u{84}Ø§Ù\u{85}"), "سلام");
        assert_eq!(fx("سلام"), "سلام");
    }
}
