//! فحص الخصوصية: معلومات شخصية مكتوبة بالنصوص (تلفون، إيميل، IBAN، بطاقة، كلمة سر، هوية، عنوان)،
//! ومعلومات الصور يلي فيسبوك محتفظ فيها بالتنزيل (مكان GPS، IP الرفع، الجهاز). كله على الجهاز.

use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PHONE: &str = "phone";
pub const EMAIL: &str = "email";
pub const IBAN: &str = "iban";
pub const CARD: &str = "card";
pub const PASSWORD: &str = "password";
pub const ID_DOC: &str = "id";
pub const ADDRESS: &str = "address";
pub const LOCATION: &str = "location";
pub const IP: &str = "ip";

/// أكتر من هيك بالعنصر الواحد ما بيفيد
const MAX_HITS: usize = 6;

/// معلومات صورة أو فيديو من media_metadata بتنزيل فيسبوك
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PhotoMeta {
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ip: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub taken: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

struct Patterns {
    email: Regex,
    phone: Regex,
    iban: Regex,
    card: Regex,
    password: Regex,
    id_doc: Regex,
    address: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        email: Regex::new(r"[\p{L}\p{N}._%+\-]+@[\p{L}\p{N}\-]+(?:\.[\p{L}\p{N}\-]+)*\.[A-Za-z]{2,}").unwrap(),
        // دولي (+49 / 0049) أو محلي بيبلّش بـ 0؛ عدد الأرقام بينفحص بعدين
        phone: Regex::new(
            r"(?:\+|\b00)\d{1,3}[\s\-/.]?(?:\(?\d{1,5}\)?[\s\-/.]?){1,5}\d{2,}|\b0\d{2,4}[\s\-/.]?\d{3,4}[\s\-/.]?\d{2,5}\b",
        )
        .unwrap(),
        iban: Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,4})?\b").unwrap(),
        card: Regex::new(r"\b[3-6]\d{3}(?:[ \-]?\d{4}){2}[ \-]?\d{1,7}\b").unwrap(),
        password: Regex::new(
            r"(?i)(?:password|passwort|kennwort|\bpw\b|\bpass\b|كلم[ةه] (?:ال)?سر|كلم[ةه] المرور|الباسورد|باسورد|الباسوورد|الرمز السري)(?:[ \t]+(?:is|ist|هي|هو|تبعي|تبعك|تبعو))?(?:[ \t]*([:=])[ \t]*|[ \t]+)([^\s،,]{4,40})",
        )
        .unwrap(),
        id_doc: Regex::new(
            r"(?i)(?:passport|reisepass|personalausweis|ausweis(?:nummer)?|id[\- ]?(?:number|nr\.?|no\.?)|جواز (?:ال)?سفر|رقم (?:ال)?جواز|رقم (?:ال)?هوي[ةه]|الرقم الوطني|رقم وطني|البطاق[ةه] الشخصي[ةه])\s*(?:رقم|nr\.?|no\.?|number|:|#)?\s*[:#]?\s*([A-Z0-9]{6,12})",
        )
        .unwrap(),
        address: Regex::new(
            r"\b[A-ZÄÖÜ][\p{L}\-]*(?:straße|strasse|str\.|weg|allee|platz|gasse|ring|damm)\s+\d{1,4}\s?[a-zA-Z]?\b(?:,?\s*\d{5}\s+[A-ZÄÖÜ][\p{L}\-]+)?|\b[A-ZÄÖÜ][\p{L}\-]+\s(?:Straße|Strasse|Str\.|Weg|Allee|Platz|Gasse|Ring)\s+\d{1,4}\s?[a-zA-Z]?\b|(?:شارع|حار[ةه])\s+[^\s،.,]{2,}(?:\s+[^\s،.,]{2,}){0,2}\s*[،,\-]?\s*(?:بناء|بناي[ةه]|عمار[ةه]|طابق|بيت)\s*(?:رقم\s*)?\d+",
        )
        .unwrap(),
    })
}

fn digits(s: &str) -> Vec<u32> {
    s.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn luhn(d: &[u32]) -> bool {
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| if i % 2 == 1 { if x * 2 > 9 { x * 2 - 9 } else { x * 2 } } else { x })
        .sum();
    sum % 10 == 0
}

/// فحص IBAN الرسمي (mod 97)
fn iban_ok(s: &str) -> bool {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if !(15..=34).contains(&s.len()) {
        return false;
    }
    let (head, tail) = s.split_at(4);
    let mut rem: u64 = 0;
    for c in tail.chars().chain(head.chars()) {
        let v = match c {
            '0'..='9' => c as u64 - '0' as u64,
            'A'..='Z' => c as u64 - 'A' as u64 + 10,
            _ => return false,
        };
        rem = if v >= 10 { (rem * 100 + v) % 97 } else { (rem * 10 + v) % 97 };
    }
    rem == 1
}

/// بيخبّي النص الحساس: بيبيّن أوله وآخره بس
pub fn mask(kind: &str, s: &str) -> String {
    let s = s.trim();
    match kind {
        EMAIL => match s.split_once('@') {
            Some((user, dom)) => format!("{}•••@{dom}", user.chars().next().unwrap_or('•')),
            None => "•••".into(),
        },
        PASSWORD => format!("{}••••••", s.chars().next().unwrap_or('•')),
        ADDRESS => s.chars().map(|c| if c.is_ascii_digit() { '•' } else { c }).take(48).collect(),
        _ => {
            let alnum: Vec<usize> =
                s.char_indices().filter(|(_, c)| c.is_alphanumeric()).map(|(i, _)| i).collect();
            let n = alnum.len();
            s.char_indices()
                .map(|(i, c)| match alnum.iter().position(|&x| x == i) {
                    Some(k) if k >= 2 && k + 2 < n => '•',
                    _ => c,
                })
                .collect()
        }
    }
}

/// بيدوّر بالنص على المعلومات الشخصية. النتيجة: [النوع، المقتطف بعد ما يتخبّى]
pub fn scan(text: &str) -> Vec<[String; 2]> {
    let mut out: Vec<[String; 2]> = Vec::new();
    if text.len() < 6 {
        return out;
    }
    let p = patterns();
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut push = |kind: &str, start: usize, end: usize, shown: &str, out: &mut Vec<[String; 2]>| {
        if taken.iter().any(|&(a, b)| start < b && a < end) {
            return;
        }
        taken.push((start, end));
        let m = mask(kind, shown);
        if !out.iter().any(|x| x[0] == kind && x[1] == m) {
            out.push([kind.to_string(), m]);
        }
    };
    let has_digits = text.chars().filter(char::is_ascii_digit).count() >= 6;
    let lower = text.to_lowercase();
    // كلمة السر والهوية أول، لأن الرقم جوّاتهن ممكن يبيّن كأنه تلفون
    for c in p.password.captures_iter(text) {
        let (whole, tok) = (c.get(0).unwrap(), c.get(2).unwrap());
        // لازم يبيّن إنها كلمة سر فعلاً: فيها رقم، أو جاية بعد ":" أو "=" (مش "كلمة السر تبعك منيحة" ولا "باسوردات SQLite")
        let t = tok.as_str();
        let sep = c.get(1).is_some();
        if t.chars().any(|ch| ch.is_ascii_alphanumeric()) && (sep || t.chars().any(|ch| ch.is_ascii_digit())) {
            push(PASSWORD, whole.start(), whole.end(), tok.as_str(), &mut out);
        }
    }
    if has_digits {
        for c in p.id_doc.captures_iter(text) {
            let (whole, tok) = (c.get(0).unwrap(), c.get(1).unwrap());
            if tok.as_str().chars().any(|ch| ch.is_ascii_digit()) {
                push(ID_DOC, whole.start(), whole.end(), tok.as_str(), &mut out);
            }
        }
        for m in p.iban.find_iter(text) {
            if iban_ok(m.as_str()) {
                push(IBAN, m.start(), m.end(), m.as_str(), &mut out);
            }
        }
        for m in p.card.find_iter(text) {
            let d = digits(m.as_str());
            if (13..=19).contains(&d.len()) && luhn(&d) && d.iter().any(|&x| x != d[0]) {
                push(CARD, m.start(), m.end(), m.as_str(), &mut out);
            }
        }
        for m in p.phone.find_iter(text) {
            let n = digits(m.as_str()).len();
            if (9..=15).contains(&n) {
                push(PHONE, m.start(), m.end(), m.as_str(), &mut out);
            }
        }
    }
    if text.contains('@') {
        for m in p.email.find_iter(text) {
            push(EMAIL, m.start(), m.end(), m.as_str(), &mut out);
        }
    }
    let street = ["str", "weg", "allee", "platz", "gasse", "ring", "damm", "شارع", "حار"];
    if street.iter().any(|w| lower.contains(w)) {
        for m in p.address.find_iter(text) {
            push(ADDRESS, m.start(), m.end(), m.as_str(), &mut out);
        }
    }
    out.truncate(MAX_HITS);
    out
}

fn num(v: Option<&Value>) -> Option<f64> {
    let x = match v? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    (x.is_finite() && x != 0.0).then_some(x)
}

/// معلومات الصور/الفيديوهات المرفقة: attachments[].data[].media.media_metadata.*.exif_data[]
pub fn photo_meta(v: &Value) -> Vec<PhotoMeta> {
    let mut out = Vec::new();
    for a in v.get("attachments").and_then(Value::as_array).into_iter().flatten() {
        for d in a.get("data").and_then(Value::as_array).into_iter().flatten() {
            let Some(media) = d.get("media") else { continue };
            let uri = media.get("uri").and_then(Value::as_str).unwrap_or("").to_string();
            let meta = media.get("media_metadata");
            let exif = ["photo_metadata", "video_metadata"]
                .iter()
                .filter_map(|k| meta.and_then(|m| m.get(*k)).and_then(|m| m.get("exif_data")).and_then(Value::as_array))
                .flatten();
            let mut pm = PhotoMeta { uri, ..Default::default() };
            for e in exif {
                pm.lat = pm.lat.or(num(e.get("latitude")));
                pm.lon = pm.lon.or(num(e.get("longitude")));
                if pm.ip.is_empty() {
                    pm.ip = e.get("upload_ip").and_then(Value::as_str).unwrap_or("").to_string();
                }
                if pm.device.is_empty() {
                    let make = e.get("camera_make").and_then(Value::as_str).unwrap_or("").trim();
                    let model = e.get("camera_model").and_then(Value::as_str).unwrap_or("").trim();
                    pm.device = if model.starts_with(make) { model.to_string() } else { format!("{make} {model}").trim().to_string() };
                }
                if pm.taken == 0 {
                    pm.taken = e.get("taken_timestamp").and_then(Value::as_i64).unwrap_or(0);
                }
            }
            if pm.lat.is_some() || !pm.ip.is_empty() || !pm.device.is_empty() {
                out.push(pm);
            }
        }
    }
    out
}

/// تنبيهات الصور (مكان، IP) بتنضاف لتنبيهات النص
pub fn photo_flags(geo: &[PhotoMeta], pii: &mut Vec<[String; 2]>) {
    if let Some(g) = geo.iter().find(|g| g.lat.is_some() && g.lon.is_some()) {
        pii.push([LOCATION.into(), format!("{:.3}, {:.3}", g.lat.unwrap(), g.lon.unwrap())]);
    }
    if let Some(g) = geo.iter().find(|g| !g.ip.is_empty()) {
        pii.push([IP.into(), g.ip.clone()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(t: &str) -> Vec<String> {
        scan(t).into_iter().map(|x| x[0].clone()).collect()
    }

    #[test]
    fn finds_personal_info() {
        assert_eq!(kinds("اتصل فيني على +49 176 12345678 بعد الضهر"), [PHONE]);
        assert_eq!(kinds("رقمي 0933 123 456"), [PHONE]);
        assert_eq!(kinds("write me: test.user@example.com"), [EMAIL]);
        assert_eq!(kinds("حوّل على DE89 3704 0044 0532 0130 00 الله يخليك"), [IBAN]);
        assert_eq!(kinds("card 4111 1111 1111 1111 exp 12/27"), [CARD]);
        assert_eq!(kinds("كلمة السر تبعي Abc12345 لا تقلها لحدا"), [PASSWORD]);
        assert_eq!(kinds("Passwort: Sommer!Wind"), [PASSWORD]);
        assert_eq!(kinds("Reisepass Nr. C01X00T47"), [ID_DOC]);
        assert_eq!(kinds("Ich wohne in der Hauptstraße 12, 10115 Berlin"), [ADDRESS]);
        assert_eq!(kinds("ساكن بشارع بغداد، بناء رقم 12"), [ADDRESS]);
    }

    #[test]
    fn ignores_ordinary_numbers() {
        for t in [
            "سنة 2023 كان في 15000 شخص بالمظاهرة",
            "التاريخ 2024-05-01 الساعة 10:30",
            "IBAN DE00 1234 5678 9012 3456 78 غلط",
            "4111 1111 1111 1112 مش بطاقة",
            "كلمة السر تبعك منيحة",
            "شارع الحمرا حلو كتير",
            "SQLite لتكون قاعدة بيانات بل باسوردات`nWerkzeug لتشفير كلمات المرور",
            "password manager بيحفظ كل شي",
        ] {
            assert!(scan(t).is_empty(), "{t}: {:?}", scan(t));
        }
    }

    #[test]
    fn masks_the_middle() {
        assert_eq!(mask(PHONE, "+49 176 12345678"), "+49 ••• ••••••78");
        assert_eq!(mask(EMAIL, "test.user@example.com"), "t•••@example.com");
        assert_eq!(mask(PASSWORD, "Abc12345"), "A••••••");
        assert!(scan("كلمة السر Abc12345")[0][1].starts_with('A'));
    }

    #[test]
    fn reads_photo_metadata() {
        let v: Value = serde_json::from_str(
            r#"{"attachments":[{"data":[{"media":{"uri":"p/1.jpg","media_metadata":{"photo_metadata":{"exif_data":[
                {"upload_ip":"91.12.34.56","taken_timestamp":1600000000,"latitude":52.5200,"longitude":13.4050,"camera_make":"Apple","camera_model":"iPhone 12"}]}}}},
                {"media":{"uri":"p/2.jpg","media_metadata":{"photo_metadata":{"exif_data":[{"iso":100}]}}}}]}]}"#,
        )
        .unwrap();
        let g = photo_meta(&v);
        assert_eq!(g.len(), 1, "الصورة بدون معلومات ما بتنحسب");
        assert_eq!(g[0].uri, "p/1.jpg");
        assert_eq!((g[0].lat, g[0].lon), (Some(52.52), Some(13.405)));
        assert_eq!(g[0].device, "Apple iPhone 12");
        let mut pii = Vec::new();
        photo_flags(&g, &mut pii);
        assert_eq!(pii, [[LOCATION.to_string(), "52.520, 13.405".into()], [IP.to_string(), "91.12.34.56".into()]]);
    }
}
