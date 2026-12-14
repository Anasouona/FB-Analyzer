//! البيانات بالذاكرة: الفلترة والترتيب والمساعد الذكي (Naive Bayes بيتعلّم من قراراتك).
//! نسخة Rust من منطق العارض، والواجهة بتطلب بس الصفحة يلي بتعرضها.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::engine::Item;

pub const PER_PAGE: usize = 50;
const UNTAGGED: &str = "بدون تصنيف";

pub struct Row {
    pub item: Item,
    feats: Vec<u32>,
    lc: String,
    month: String,
    rl: u8,
    p: f64,
    /// كان بتنزيل سابق وما عاد موجود: انحذف فعلاً من فيسبوك
    pub gone: bool,
    /// التنبيهات متل ما طلّعها المحرك (قبل "إنذار غلط")، لحتى يرجعوا بالتراجع
    orig: Vec<[String; 3]>,
}

/// "إنذار غلط": تنبيهات شالها المستخدم من عنصر معيّن، وكلمات قال إنها مش مسبة أبداً
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Feedback {
    /// [uid, اسم التنبيه]
    #[serde(default)]
    pub dismissed: Vec<[String; 2]>,
    /// كلمات مستثناة (بعد norm_risk)
    #[serde(default)]
    pub words: Vec<String>,
}

impl Feedback {
    /// بيطبّق الملاحظات على تنبيهات عنصر (السبام ما بيتأثر بالكلمات لأنه ملاحظة مش كلمات)
    pub fn apply(&self, uid: &str, orig: &[[String; 3]]) -> Vec<[String; 3]> {
        orig.iter()
            .filter(|c| !self.dismissed.iter().any(|d| d[0] == uid && d[1] == c[0]))
            .filter_map(|c| {
                if self.words.is_empty() {
                    return Some(c.clone());
                }
                let parts: Vec<&str> = c[2].split("، ").collect();
                let kept: Vec<&str> = parts.iter().copied().filter(|h| !self.words.iter().any(|w| w == h)).collect();
                match kept.len() {
                    0 => None,
                    n if n == parts.len() => Some(c.clone()),
                    _ => Some([c[0].clone(), c[1].clone(), kept.join("، ")]),
                }
            })
            .collect()
    }
}

pub struct Model {
    pub rows: Vec<Row>,
    vocab: Vec<String>,
    w: Vec<f64>,
    pub marks: HashMap<String, String>,
    ai: AiInfo,
    /// في تنزيل سابق منقارن معه (لمعرفة شو انحذف فعلاً)
    pub compared: bool,
    /// وضع التنظيف: عناصر قلت إنك حذفتها من فيسبوك (لسا ما نزّلت نسخة جديدة تأكّد)
    pub cleaned: HashSet<String>,
}

#[derive(Clone, Default, Serialize)]
pub struct AiInfo {
    pub ready: bool,
    pub pos: usize,
    pub neg: usize,
    pub hi: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Filter {
    pub q: String,
    pub kind: String,
    pub month: String,
    pub mark: String,
    pub sort: String,
    pub clf: String,
    pub risk: String,
    pub aimin: String,
    pub tags: Vec<String>,
    /// "" = الكل، left = لسا موجود (معلّم للحذف/الأرشيف)، done = انحذف فعلاً،
    /// queue = دور التنظيف (معلّم، لسا موجود، وما قلت إنك حذفته)
    pub progress: String,
    /// شخص أو صفحة بالضبط (حقل "وين")
    pub who: String,
    /// معلومات خاصة: "" = الكل، any = أي نوع، أو نوع معيّن (phone، email، location...)
    pub pii: String,
    pub page: usize,
}

/// شخص أو صفحة: كم عنصر، كم فيه مخالفة، وآخر تاريخ
#[derive(Serialize, Clone)]
pub struct Person {
    name: String,
    n: usize,
    risky: usize,
    high: usize,
    last: String,
}

#[derive(Serialize)]
pub struct PageRow<'a> {
    #[serde(flatten)]
    item: &'a Item,
    mark: Option<&'a str>,
    p: f64,
    rl: u8,
    gone: bool,
    cleaned: bool,
    why: Vec<[String; 2]>,
}

/// نصوص ملف الـ CSV باللغة المختارة (من الواجهة)
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CsvLabels {
    pub csv_head: Vec<String>,
    pub del: String,
    pub arc: String,
    pub keep: String,
    /// ترجمة التسميات العربية (النوع، المخالفات، المستويات)
    pub map: HashMap<String, String>,
}

impl CsvLabels {
    fn tr<'a>(&'a self, s: &'a str) -> &'a str {
        self.map.get(s).map(String::as_str).unwrap_or(s)
    }
}

#[derive(Serialize)]
pub struct Stats {
    all: usize,
    del: usize,
    arc: usize,
    keep: usize,
    cl_d: usize,
    cl_a: usize,
    risk2: usize,
    risk3: usize,
    /// انحذف/انأرشف فعلاً (مش موجود بالتنزيل الحالي)
    done: usize,
    /// معلّم للحذف/الأرشيف وبعده موجود
    todo: usize,
    /// من todo: قلت إنك حذفته (وضع التنظيف)
    cleaned: usize,
    /// في تنزيل سابق نقارن معه؟
    compared: bool,
    /// عناصر فيها معلومات خاصة (privacy.rs)
    pii: usize,
}

#[derive(Serialize, Default)]
pub struct MonthStat {
    m: String,
    post: usize,
    comment: usize,
    message: usize,
    reaction: usize,
    /// مخالفات متوسطة أو عالية
    risky: usize,
    /// معلّم للحذف أو الأرشيف
    del: usize,
}

#[derive(Serialize)]
pub struct Insights {
    months: Vec<MonthStat>,
    /// (الاسم، عدد التفاعلات معه، كم منها فيه مخالفة)
    people: Vec<(String, usize, usize)>,
    cats: Vec<(String, usize)>,
    hours: [usize; 24],
    reactions: Vec<(String, usize)>,
    /// مين بتتناقش معهم أكتر: أكتر ناس/صفحات فيها تنبيهات
    heated: Vec<Person>,
    /// أنواع المعلومات الخاصة: (النوع، كم عنصر)
    pii: Vec<(String, usize)>,
    /// صور فيها مكان أو IP (من الأحدث)
    places: Vec<Place>,
}

/// صورة بتكشف مكان أو IP: لصفحة الإحصائيات
#[derive(Serialize)]
pub struct Place {
    uid: String,
    date: String,
    uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    lat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lon: Option<f64>,
    ip: String,
    device: String,
}

#[derive(Serialize)]
pub struct Page<'a> {
    rows: Vec<PageRow<'a>>,
    total: usize,
    page: usize,
    pages: usize,
    stats: Stats,
    ai: AiInfo,
}

fn level(l: &str) -> u8 {
    match l {
        "عالي" => 3,
        "متوسط" => 2,
        "منخفض" => 1,
        _ => 0,
    }
}

/// norm() تبع العارض (فيه ٱ زيادة عن risk.py)
fn norm_ui(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            'ؤ' => 'و',
            'ئ' => 'ي',
            c => c,
        })
        .collect()
}

/// trim() تبع JS
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() && c != '\u{85}' || c == '\u{feff}')
}

const PREFIXES: [&str; 9] = ["وال", "بال", "فال", "كال", "لل", "ال", "و", "ف", "ب"];
fn stem(w: &str) -> &str {
    for p in PREFIXES {
        if let Some(rest) = w.strip_prefix(p) {
            if rest.chars().count() >= 3 {
                return rest;
            }
        }
    }
    w
}

fn is_word_char(c: char) -> bool {
    matches!(c, 'ء'..='ي' | 'a'..='z' | '0'..='9')
}

/// الميزات يلي بيتعلّم منها المساعد (نفس feats() بالعارض)
fn features(it: &Item) -> Vec<String> {
    let n = norm_ui(&it.text);
    let mut words: Vec<&str> = Vec::new();
    let mut start = None;
    for (i, c) in n.char_indices().chain(std::iter::once((n.len(), ' '))) {
        match (is_word_char(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if n[s..i].chars().count() >= 2 {
                    words.push(&n[s..i]);
                }
                start = None;
            }
            _ => {}
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |f: String| {
        if seen.insert(f.clone()) {
            out.push(f);
        }
    };
    let st: Vec<&str> = words.iter().map(|w| stem(w)).collect();
    for (i, x) in st.iter().enumerate() {
        push(x.to_string());
        if i > 0 {
            push(format!("{}_{}", st[i - 1], x));
        }
    }
    if !it.where_.is_empty() && it.where_ != "على شي إلك" && it.where_ != "a comment" {
        push(format!("@{}", it.where_));
    }
    for t in &it.tags {
        push(format!("#{t}"));
    }
    for c in &it.risk {
        push(format!("!{}", c[0]));
    }
    push(format!("${}", it.kind));
    if js_trim(&it.text).is_empty() {
        push("$empty".into());
    }
    let shout = it.text.chars().fold((0, false), |(run, hit), c| {
        let run = if matches!(c, '!' | '؟' | '?') { run + 1 } else { 0 };
        (run, hit || run >= 2)
    });
    if shout.1 {
        push("$shout".into());
    }
    out
}

const STOP: [&str; 33] = [
    "من", "في", "على", "عن", "مع", "اذا", "ان", "انو", "كل", "كان", "هو", "هي", "هاد", "هذا", "هذه", "يلي", "اللي", "ما", "لا",
    "بس", "او", "ولا", "حتى", "بعد", "قبل", "الي", "الى", "عم", "شي", "هيك", "لان", "كمان", "داخل",
];

impl Model {
    #[cfg(test)]
    pub fn new(items: Vec<Item>, marks: HashMap<String, String>) -> Model {
        Model::with_gone(items, Vec::new(), marks)
    }

    /// `items` من التنزيل الحالي، و`gone` يلي انحذفوا فعلاً (من تنزيلات سابقة)
    pub fn with_gone(items: Vec<Item>, gone: Vec<Item>, marks: HashMap<String, String>) -> Model {
        let mut index: HashMap<String, u32> = HashMap::new();
        let mut vocab: Vec<String> = Vec::new();
        let rows = items
            .into_iter()
            .map(|i| (i, false))
            .chain(gone.into_iter().map(|i| (i, true)))
            .map(|(item, gone)| {
                let feats = features(&item)
                    .into_iter()
                    .map(|f| {
                        *index.entry(f.clone()).or_insert_with(|| {
                            vocab.push(f);
                            (vocab.len() - 1) as u32
                        })
                    })
                    .collect();
                Row {
                    // البحث بيتجاهل التشكيل والهمزات والتاء المربوطة...
                    lc: norm_ui(&format!("{} {} {} {}", item.text, item.where_, item.action, item.note)),
                    month: item.date.chars().take(7).collect(),
                    rl: item.risk.iter().map(|c| level(&c[1])).max().unwrap_or(0),
                    p: 0.0,
                    feats,
                    orig: item.risk.clone(),
                    item,
                    gone,
                }
            })
            .collect();
        let mut m = Model {
            rows,
            w: vec![0.0; vocab.len()],
            vocab,
            marks,
            ai: AiInfo::default(),
            compared: false,
            cleaned: HashSet::new(),
        };
        m.train();
        m
    }

    /// "إنذار غلط": بيرجّع حساب التنبيهات من النسخة الأصلية حسب ملاحظات المستخدم
    pub fn apply_feedback(&mut self, fb: &Feedback) {
        for r in &mut self.rows {
            r.item.risk = fb.apply(&r.item.uid, &r.orig);
            r.rl = r.item.risk.iter().map(|c| level(&c[1])).max().unwrap_or(0);
        }
    }

    /// كم تنبيه شالته الملاحظات (للإعدادات)
    pub fn hidden_alerts(&self) -> usize {
        self.rows.iter().map(|r| r.orig.len().saturating_sub(r.item.risk.len())).sum()
    }

    /// المساعد بيتعلّم من القرارات (لازم 5 حذف/أرشيف و5 نخليه على الأقل)
    pub fn train(&mut self) {
        let v = self.vocab.len();
        let (mut cp, mut cn) = (vec![0u32; v], vec![0u32; v]);
        let (mut pos, mut neg) = (0usize, 0usize);
        for r in &self.rows {
            match self.marks.get(&r.item.uid).map(String::as_str) {
                Some("del" | "arc") => {
                    pos += 1;
                    r.feats.iter().for_each(|&f| cp[f as usize] += 1);
                }
                Some("keep") => {
                    neg += 1;
                    r.feats.iter().for_each(|&f| cn[f as usize] += 1);
                }
                _ => {}
            }
        }
        self.ai = AiInfo { ready: false, pos, neg, hi: 0 };
        if pos < 5 || neg < 5 {
            return;
        }
        let (pf, nf) = (pos as f64 + 2.0, neg as f64 + 2.0);
        for x in 0..v {
            self.w[x] = if cp[x] == 0 && cn[x] == 0 {
                0.0
            } else {
                let p = (cp[x] as f64 + 1.0) / pf;
                let n = (cn[x] as f64 + 1.0) / nf;
                (p / n).ln().clamp(-2.0, 2.0)
            };
        }
        let prior = (pos as f64 / neg as f64).ln() * 0.5;
        let mut hi = 0;
        for r in self.rows.iter_mut() {
            let z = prior + r.feats.iter().map(|&f| self.w[f as usize]).sum::<f64>();
            r.p = 1.0 / (1.0 + (-z / f64::max(4.0, 1.5 * (r.feats.len() as f64).sqrt())).exp());
            if r.p >= 0.75 && !self.marks.contains_key(&r.item.uid) {
                hi += 1;
            }
        }
        self.ai.ready = true;
        self.ai.hi = hi;
    }

    /// "ليش" المساعد شايفه للحذف: أقوى 4 ميزات، كـ [نوع، قيمة] والواجهة بتترجمها
    /// (at = مكتوب عند، tag = موضوع، risk = مخالفة، kind = نوع، flag = empty/shout، word = كلمة)
    fn why(&self, r: &Row) -> Vec<[String; 2]> {
        let mut f: Vec<(&str, f64)> = r
            .feats
            .iter()
            .map(|&i| (self.vocab[i as usize].as_str(), self.w[i as usize]))
            .filter(|(x, w)| {
                *w > 0.7
                    && !STOP.contains(x)
                    && (x.starts_with(['@', '#', '!', '$']) || x.encode_utf16().count() >= 3)
            })
            .collect();
        f.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        f.into_iter()
            .take(4)
            .map(|(x, _)| {
                let rest: String = x.chars().skip(1).collect();
                let kind = match x.chars().next() {
                    Some('@') => "at",
                    Some('#') => "tag",
                    Some('!') => "risk",
                    Some('$') if x == "$empty" || x == "$shout" => "flag",
                    Some('$') => "kind",
                    _ => return ["word".to_string(), x.replacen('_', " ", 1)],
                };
                [kind.to_string(), rest]
            })
            .collect()
    }

    fn mark(&self, r: &Row) -> Option<&str> {
        self.marks.get(&r.item.uid).map(String::as_str)
    }

    /// نفس filter() بالعارض: بترجع أرقام الصفوف بالترتيب المطلوب
    pub fn select(&self, f: &Filter) -> Vec<usize> {
        let q = norm_ui(f.q.trim());
        let tags: Vec<&str> = f.tags.iter().map(String::as_str).collect();
        let risk: u8 = f.risk.parse().unwrap_or(0);
        let aimin: Option<f64> = if self.ai.ready { f.aimin.parse().ok() } else { None };
        // بدون قرارات مبدئية (منطق Anas) فلتر التصنيف ما إلو معنى: منتجاهله بدل ما تطلع القائمة فاضية
        let clf = if self.rows.iter().any(|r| r.item.cl != "K") { f.clf.as_str() } else { "" };
        let mut cur: Vec<usize> = (0..self.rows.len())
            .filter(|&i| {
                let r = &self.rows[i];
                let it = &r.item;
                (f.kind.is_empty() || it.kind == f.kind)
                    && (f.month.is_empty() || r.month == f.month)
                    && (q.is_empty() || r.lc.contains(&q))
                    && (tags.is_empty()
                        || tags.iter().any(|t| if *t == UNTAGGED { it.tags.is_empty() } else { it.tags.iter().any(|x| x == t) }))
                    && (clf.is_empty() || clf.contains(it.cl.as_str()))
                    && (f.who.is_empty() || it.where_ == f.who)
                    && (risk == 0 || r.rl >= risk)
                    && match f.pii.as_str() {
                        "" => true,
                        "any" => !it.pii.is_empty(),
                        k => it.pii.iter().any(|p| p[0] == k),
                    }
                    && match f.mark.as_str() {
                        "" => true,
                        "none" => self.mark(r).is_none(),
                        m => self.mark(r) == Some(m),
                    }
                    && match f.progress.as_str() {
                        "left" => !r.gone && matches!(self.mark(r), Some("del" | "arc")),
                        "done" => r.gone,
                        "queue" => {
                            !r.gone && matches!(self.mark(r), Some("del" | "arc")) && !self.cleaned.contains(&it.uid)
                        }
                        _ => true,
                    }
                    && match aimin {
                        Some(v) if v > 0.0 => r.p * 100.0 >= v,
                        Some(v) => r.p * 100.0 <= -v,
                        None => true,
                    }
            })
            .collect();
        let rows = &self.rows;
        match f.sort.as_str() {
            "old" => cur.sort_by(|&a, &b| rows[a].item.ts.cmp(&rows[b].item.ts)),
            "risk" => cur.sort_by(|&a, &b| {
                let (a, b) = (&rows[a], &rows[b]);
                b.rl.cmp(&a.rl).then(b.item.risk.len().cmp(&a.item.risk.len())).then(b.item.ts.cmp(&a.item.ts))
            }),
            "ai" if self.ai.ready => cur.sort_by(|&a, &b| rows[b].p.partial_cmp(&rows[a].p).unwrap()),
            "unsure" if self.ai.ready => {
                cur.retain(|&i| self.mark(&rows[i]).is_none());
                cur.sort_by(|&a, &b| (rows[a].p - 0.5).abs().partial_cmp(&(rows[b].p - 0.5).abs()).unwrap());
            }
            _ => cur.sort_by(|&a, &b| rows[b].item.ts.cmp(&rows[a].item.ts)),
        }
        cur
    }

    pub fn page(&self, f: &Filter) -> Page<'_> {
        let cur = self.select(f);
        let pages = cur.len().div_ceil(PER_PAGE).max(1);
        let page = f.page.min(pages - 1);
        let rows = cur
            .iter()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .map(|&i| {
                let r = &self.rows[i];
                PageRow {
                    item: &r.item,
                    mark: self.mark(r),
                    p: r.p,
                    rl: r.rl,
                    gone: r.gone,
                    cleaned: self.cleaned.contains(&r.item.uid),
                    why: if self.ai.ready && r.p >= 0.5 { self.why(r) } else { Vec::new() },
                }
            })
            .collect();
        Page { rows, total: cur.len(), page, pages, stats: self.stats(), ai: self.ai.clone() }
    }

    fn stats(&self) -> Stats {
        let mut s = Stats {
            all: self.rows.len(),
            del: 0,
            arc: 0,
            keep: 0,
            cl_d: 0,
            cl_a: 0,
            risk2: 0,
            risk3: 0,
            done: 0,
            todo: 0,
            cleaned: 0,
            compared: self.compared,
            pii: 0,
        };
        for r in &self.rows {
            match self.mark(r) {
                Some("del") => s.del += 1,
                Some("arc") => s.arc += 1,
                Some("keep") => s.keep += 1,
                _ => {}
            }
            match r.item.cl.as_str() {
                "D" => s.cl_d += 1,
                "A" => s.cl_a += 1,
                _ => {}
            }
            if r.rl >= 2 {
                s.risk2 += 1;
            }
            if r.rl == 3 {
                s.risk3 += 1;
            }
            if !r.item.pii.is_empty() {
                s.pii += 1;
            }
            if r.gone {
                s.done += 1;
            } else if matches!(self.mark(r), Some("del" | "arc")) {
                s.todo += 1;
                if self.cleaned.contains(&r.item.uid) {
                    s.cleaned += 1;
                }
            }
        }
        s
    }

    /// كل الأشخاص والصفحات (حقل "وين")، من الأكتر للأقل. `heated`: بس يلي فيهم تنبيهات، مرتبين حسبها
    pub fn people(&self, heated: bool) -> Vec<Person> {
        let mut map: HashMap<&str, Person> = HashMap::new();
        for r in &self.rows {
            let w = r.item.where_.as_str();
            // "على شي إلك post" و"a post" مش أشخاص
            if w.is_empty() || w.starts_with("على شي إلك") || w.starts_with("a ") || w.starts_with("an ") {
                continue;
            }
            let p = map.entry(w).or_insert_with(|| Person { name: w.to_string(), n: 0, risky: 0, high: 0, last: String::new() });
            p.n += 1;
            if r.rl >= 2 {
                p.risky += 1;
                if r.rl == 3 {
                    p.high += 1;
                }
            }
            if r.item.date > p.last {
                p.last = r.item.date.clone();
            }
        }
        let mut v: Vec<Person> = map.into_values().filter(|p| !heated || p.risky > 0).collect();
        if heated {
            v.sort_by(|a, b| b.risky.cmp(&a.risky).then(b.high.cmp(&a.high)).then(b.n.cmp(&a.n)).then(a.name.cmp(&b.name)));
        } else {
            v.sort_by(|a, b| b.n.cmp(&a.n).then(a.name.cmp(&b.name)));
        }
        v
    }

    /// أرقام صفحة الإحصائيات (على كل البيانات، بدون فلاتر)
    pub fn insights(&self) -> Insights {
        let mut months: Vec<MonthStat> = Vec::new();
        let mut people: HashMap<&str, (usize, usize)> = HashMap::new();
        let mut cats: HashMap<&str, usize> = HashMap::new();
        let mut reactions: HashMap<&str, usize> = HashMap::new();
        let mut hours = [0usize; 24];
        let mut pii: HashMap<&str, usize> = HashMap::new();
        let mut places: Vec<Place> = Vec::new();
        let mut sorted: Vec<&Row> = self.rows.iter().collect();
        sorted.sort_by(|a, b| a.month.cmp(&b.month));
        for r in sorted {
            if months.last().map(|m| m.m != r.month).unwrap_or(true) {
                months.push(MonthStat { m: r.month.clone(), ..Default::default() });
            }
            let m = months.last_mut().unwrap();
            let it = &r.item;
            match it.kind.as_str() {
                crate::engine::KIND_POST => m.post += 1,
                crate::engine::KIND_COMMENT => m.comment += 1,
                crate::engine::KIND_MESSAGE => m.message += 1,
                _ => m.reaction += 1,
            }
            if r.rl >= 2 {
                m.risky += 1;
            }
            if matches!(self.mark(r), Some("del" | "arc")) {
                m.del += 1;
            }
            if it.kind != crate::engine::KIND_REACTION {
                if let Some(h) = it.date.get(11..13).and_then(|h| h.parse::<usize>().ok()) {
                    hours[h % 24] += 1;
                }
            }
            // "على شي إلك post" و"a post" مش أشخاص
            let w = it.where_.as_str();
            if !w.is_empty() && !w.starts_with("على شي إلك") && !w.starts_with("a ") && !w.starts_with("an ") {
                let e = people.entry(&it.where_).or_default();
                e.0 += 1;
                if r.rl >= 2 {
                    e.1 += 1;
                }
            }
            let mut seen = HashSet::new();
            for c in &it.risk {
                if seen.insert(&c[0]) {
                    *cats.entry(&c[0]).or_default() += 1;
                }
            }
            if !it.note.is_empty() {
                *reactions.entry(&it.note).or_default() += 1;
            }
            let mut kinds = HashSet::new();
            for p in &it.pii {
                if kinds.insert(&p[0]) {
                    *pii.entry(&p[0]).or_default() += 1;
                }
            }
            for g in it.geo.iter().filter(|g| g.lat.is_some() || !g.ip.is_empty()) {
                places.push(Place {
                    uid: it.uid.clone(),
                    date: it.date.clone(),
                    uri: g.uri.clone(),
                    lat: g.lat,
                    lon: g.lon,
                    ip: g.ip.clone(),
                    device: g.device.clone(),
                });
            }
        }
        places.reverse();
        places.truncate(5000);
        let top = |m: HashMap<&str, usize>, n: usize| {
            let mut v: Vec<(String, usize)> = m.into_iter().map(|(k, c)| (k.to_string(), c)).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            v.truncate(n);
            v
        };
        let mut ppl: Vec<(String, usize, usize)> = people.into_iter().map(|(k, (n, r))| (k.to_string(), n, r)).collect();
        ppl.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        ppl.truncate(12);
        let mut heated = self.people(true);
        heated.truncate(15);
        Insights { months, people: ppl, cats: top(cats, 12), hours, reactions: top(reactions, 10), heated, pii: top(pii, 12), places }
    }

    pub fn months(&self) -> Vec<String> {
        let mut m: Vec<String> = self.rows.iter().map(|r| r.month.clone()).collect::<HashSet<_>>().into_iter().collect();
        m.sort();
        m
    }

    /// عدد كل تصنيف، من الأكثر للأقل
    pub fn tag_counts(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for r in &self.rows {
            let tags: Vec<&str> =
                if r.item.tags.is_empty() { vec![UNTAGGED] } else { r.item.tags.iter().map(String::as_str).collect() };
            for t in tags {
                match out.iter_mut().find(|(n, _)| n == t) {
                    Some(e) => e.1 += 1,
                    None => out.push((t.to_string(), 1)),
                }
            }
        }
        out.sort_by(|a, b| b.1.cmp(&a.1));
        out
    }

    /// منطق Anas كقرارات (للعناصر يلي ما إلها قرار بس)
    pub fn logic_changes(&self) -> Vec<(String, Option<String>)> {
        self.rows
            .iter()
            .filter(|r| r.item.cl != "K" && self.mark(r).is_none())
            .map(|r| (r.item.uid.clone(), Some(if r.item.cl == "D" { "del" } else { "arc" }.to_string())))
            .collect()
    }

    pub fn csv(&self, l: &CsvLabels) -> String {
        let label = |m: &str| match m {
            "del" => l.del.as_str(),
            "arc" => l.arc.as_str(),
            _ => l.keep.as_str(),
        };
        let mut rows: Vec<&Row> = self.rows.iter().filter(|r| self.mark(r).is_some()).collect();
        rows.sort_by_key(|r| r.item.ts);
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut lines = vec![l.csv_head.iter().map(|s| q(s)).collect::<Vec<_>>().join(",")];
        for r in rows {
            let it = &r.item;
            let risk = it.risk.iter().map(|c| format!("{}: {}", l.tr(&c[1]), l.tr(&c[0]))).collect::<Vec<_>>().join(" | ");
            lines.push(
                [label(self.mark(r).unwrap()), l.tr(&it.kind), &it.date, l.tr(&it.where_), &it.clw, &risk, &it.text]
                    .iter()
                    .map(|s| q(s))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        format!("\u{feff}{}", lines.join("\r\n"))
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// المساعد لازم يعطي نفس الاحتمالات يلي كان يعطيها العارض الأصلي (JS)
    #[test]
    fn assistant_matches_original_viewer() {
        let Some((mut items, expected)) = crate::engine::tests::golden() else { return };
        // المساعد بيتعلّم من التنبيهات كمان؛ منستعمل تنبيهات العارض الأصلي لنختبر الخوارزمية نفسها
        for (it, e) in items.iter_mut().zip(&expected) {
            it.risk = serde_json::from_value(e["risk"].clone()).unwrap();
        }
        let fx: Value = serde_json::from_str(include_str!("../testdata/nb_reference.json")).unwrap();
        let every = fx["keep_every"].as_u64().unwrap() as usize;
        let marks: HashMap<String, String> = items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| match it.cl.as_str() {
                "D" => Some((it.uid.clone(), "del".into())),
                "A" => Some((it.uid.clone(), "arc".into())),
                _ if i % every == 0 => Some((it.uid.clone(), "keep".into())),
                _ => None,
            })
            .collect();
        let m = Model::new(items, marks);
        let p: Vec<f64> = m.rows.iter().map(|r| r.p).collect();
        assert_eq!(p.len() as u64, fx["count"].as_u64().unwrap());
        for s in fx["sample"].as_array().unwrap() {
            let (i, want) = (s[0].as_u64().unwrap() as usize, s[1].as_f64().unwrap());
            assert!((p[i] - want).abs() < 1e-9, "#{i}: {} بدل {want}", p[i]);
        }
        let (sum, want) = (p.iter().sum::<f64>(), fx["sum"].as_f64().unwrap());
        assert!((sum - want).abs() < 1e-6, "المجموع {sum} بدل {want}");
        assert_eq!(p.iter().filter(|&&x| x >= 0.75).count() as u64, fx["hi75"].as_u64().unwrap());
        assert_eq!(p.iter().filter(|&&x| x <= 0.25).count() as u64, fx["lo25"].as_u64().unwrap());
    }

    #[test]
    fn filters_and_undo_flow() {
        let Some((items, _)) = crate::engine::tests::golden() else { return };
        let m = Model::new(items, HashMap::new());
        let all = m.select(&Filter::default());
        assert_eq!(all.len(), m.rows.len());
        assert!(all.windows(2).all(|w| m.rows[w[0]].item.ts >= m.rows[w[1]].item.ts), "الأحدث أولاً");
        let posts = m.select(&Filter { kind: "منشور".into(), ..Default::default() });
        assert!(posts.iter().all(|&i| m.rows[i].item.kind == "منشور"));
        let cl = m.select(&Filter { clf: "DA".into(), ..Default::default() });
        assert_eq!(cl.len(), m.logic_changes().len());
        let risky = m.select(&Filter { risk: "3".into(), sort: "risk".into(), ..Default::default() });
        assert!(risky.iter().all(|&i| m.rows[i].rl == 3));
        let page = m.page(&Filter { page: 9999, ..Default::default() });
        assert_eq!(page.page, page.pages - 1, "الصفحة بتنحصر بآخر صفحة");
    }

    #[test]
    fn person_filter_cleanup_queue_and_heated() {
        let hi = || vec![["مسبة".to_string(), "عالي".to_string(), "x".to_string()]];
        let it = |uid: &str, who: &str, risk: Vec<[String; 3]>, date: &str| Item {
            uid: uid.into(),
            where_: who.into(),
            risk,
            date: date.into(),
            ts: date[5..7].parse::<i64>().unwrap() * 100 + date[8..10].parse::<i64>().unwrap(),
            ..Default::default()
        };
        let marks: HashMap<String, String> =
            [("1", "del"), ("2", "del"), ("3", "arc"), ("4", "keep")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut m = Model::new(
            vec![
                it("1", "سامي", hi(), "2026-01-01 10:00"),
                it("2", "سامي", hi(), "2026-03-01 10:00"),
                it("3", "صفحة أخبار", Vec::new(), "2026-02-01 10:00"),
                it("4", "سامي", Vec::new(), "2026-01-05 10:00"),
                it("5", "على شي إلك post", hi(), "2026-01-01 10:00"),
            ],
            marks,
        );
        // فلتر الشخص
        assert_eq!(m.select(&Filter { who: "سامي".into(), ..Default::default() }).len(), 3);
        // دور التنظيف: المعلّم للحذف/الأرشيف، الأخطر أول
        let q = |m: &Model| m.select(&Filter { progress: "queue".into(), sort: "risk".into(), ..Default::default() });
        let first: Vec<&str> = q(&m).iter().map(|&i| m.rows[i].item.uid.as_str()).collect();
        assert_eq!(first, ["2", "1", "3"]);
        m.cleaned.insert("2".into());
        assert_eq!(q(&m).len(), 2, "يلي حذفته بيطلع من الدور");
        assert_eq!(m.stats().cleaned, 1);
        // مين بتتناقش معهم: بس يلي فيهم تنبيهات، و"على شي إلك" مش شخص
        let h = m.people(true);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].name.as_str(), h[0].n, h[0].risky, h[0].high), ("سامي", 3, 2, 2));
        assert_eq!(h[0].last, "2026-03-01 10:00");
        assert_eq!(m.people(false).len(), 2);
    }

    #[test]
    fn false_alarm_feedback_and_undo() {
        let s = |a: &str, b: &str, c: &str| [a.to_string(), b.to_string(), c.to_string()];
        let it = |uid: &str, risk: Vec<[String; 3]>| Item { uid: uid.into(), date: "2026-01-01 10:00".into(), risk, ..Default::default() };
        let mut m = Model::new(
            vec![
                it("1", vec![s("مسبة", "عالي", "حمار، كلب"), s("تحقير", "متوسط", "زبالة")]),
                it("2", vec![s("مسبة", "عالي", "حمار")]),
                it("3", vec![s("سبام", "منخفض", "مكرر 5 مرات، تقريباً")]),
            ],
            HashMap::new(),
        );
        let lv = |m: &Model, i: usize| m.rows[i].rl;
        assert_eq!((lv(&m, 0), lv(&m, 1)), (3, 3));
        // الكلمة "حمار" مش مسبة: بتنشال من العنصرين، وعنصر 2 ما بيضل فيه تنبيه
        let mut fb = Feedback { words: vec!["حمار".into()], ..Default::default() };
        m.apply_feedback(&fb);
        assert_eq!(m.rows[0].item.risk[0][2], "كلب");
        assert!(m.rows[1].item.risk.is_empty());
        assert_eq!(lv(&m, 1), 0);
        assert_eq!(m.rows[2].item.risk.len(), 1, "السبام ما بيتأثر");
        // شيل تنبيه المسبة عن عنصر 1 بس
        fb.dismissed.push(["1".into(), "مسبة".into()]);
        m.apply_feedback(&fb);
        assert_eq!(m.rows[0].item.risk.len(), 1);
        assert_eq!(lv(&m, 0), 2);
        assert_eq!(m.hidden_alerts(), 2);
        // تراجع كامل: كلشي بيرجع متل ما كان
        m.apply_feedback(&Feedback::default());
        assert_eq!(m.rows[0].item.risk[0][2], "حمار، كلب");
        assert_eq!((lv(&m, 0), lv(&m, 1), m.hidden_alerts()), (3, 3, 0));
        // بيرجع يتقرا من JSON قديم ناقص حقول
        let old: Feedback = serde_json::from_str(r#"{"words":["x"]}"#).unwrap();
        assert!(old.dismissed.is_empty());
    }

    #[test]
    fn arabic_search_ignores_spelling_variants() {
        let it = |uid: &str, text: &str| Item { uid: uid.into(), text: text.into(), date: "2026-01-01 10:00".into(), ..Default::default() };
        let m = Model::new(vec![it("1", "إسرائيل"), it("2", "مدرسةٌ كبيرة"), it("3", "شي تاني")], HashMap::new());
        let find = |q: &str| m.select(&Filter { q: q.into(), ..Default::default() }).len();
        assert_eq!(find("اسرائيل"), 1);
        assert_eq!(find("مدرسه"), 1, "التاء المربوطة والتشكيل");
        assert_eq!(find("كبيره"), 1);
        assert_eq!(find("مش موجود"), 0);
    }

    #[test]
    fn progress_filter_and_stats() {
        let it = |uid: &str| Item { uid: uid.into(), date: "2026-01-01 10:00".into(), ..Default::default() };
        let marks: HashMap<String, String> =
            [("a", "del"), ("b", "del"), ("c", "keep")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut m = Model::with_gone(vec![it("b"), it("c")], vec![it("a")], marks);
        m.compared = true;
        let ids = |p: &str| m.select(&Filter { progress: p.into(), ..Default::default() }).len();
        assert_eq!((ids(""), ids("left"), ids("done")), (3, 1, 1));
        let s = serde_json::to_value(m.page(&Filter::default())).unwrap();
        assert_eq!((s["stats"]["done"].as_u64(), s["stats"]["todo"].as_u64()), (Some(1), Some(1)));
        let ins = serde_json::to_value(m.insights()).unwrap();
        assert_eq!(ins["months"][0]["m"], "2026-01");
        let own = |w: &str| Item { uid: w.into(), where_: w.into(), date: "2026-01-01 10:00".into(), ..Default::default() };
        let m = Model::new(vec![own("على شي إلك post"), own("a post"), own("Ali"), own("Ali")], HashMap::new());
        let ins = serde_json::to_value(m.insights()).unwrap();
        assert_eq!(ins["people"], serde_json::json!([["Ali", 2, 0]]), "بس الأشخاص الحقيقيين");
    }
}
