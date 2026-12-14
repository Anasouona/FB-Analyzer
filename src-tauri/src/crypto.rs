//! تشفير نصوص التحليل المحفوظة بالقاعدة (قفل البرنامج بكلمة سر).
//!
//! المفتاح من كلمة السر: PBKDF2-HMAC-SHA256 (ملح عشوائي، 600 ألف دورة) → 64 بايت:
//! 32 لـ AES-256 و32 لـ HMAC-SHA256.
//! كل نص: AES-256-CTR بـ nonce عشوائي (16 بايت)، وبعدين HMAC على (nonce + النص المشفّر)
//! (encrypt-then-MAC). أي تعديل أو كلمة سر غلط بيبيّن بالـ HMAC قبل فك التشفير.

use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes256;
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const ITERATIONS: u32 = 600_000;
const PREFIX: &str = "E1:";
const CHECK: &[u8] = b"fb-analyzer lock v1";

#[derive(Clone)]
pub struct Key {
    enc: [u8; 32],
    mac: [u8; 32],
}

impl Drop for Key {
    fn drop(&mut self) {
        self.enc.fill(0);
        self.mac.fill(0);
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("ما قدرت جيب أرقام عشوائية من النظام");
    b
}

pub fn derive(password: &str, salt: &[u8], iterations: u32) -> Key {
    let mut out = [0u8; 64];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut out);
    let mut k = Key { enc: [0; 32], mac: [0; 32] };
    k.enc.copy_from_slice(&out[..32]);
    k.mac.copy_from_slice(&out[32..]);
    out.fill(0);
    k
}

fn hmac(key: &Key) -> Hmac<Sha256> {
    <Hmac<Sha256> as Mac>::new_from_slice(&key.mac).expect("HMAC بيقبل أي طول مفتاح")
}

/// بصمة للتأكد من كلمة السر (بدون ما نخزّن كلمة السر أو المفتاح)
pub fn check_tag(key: &Key) -> String {
    let mut m = hmac(key);
    m.update(CHECK);
    hex(&m.finalize().into_bytes())
}

pub fn check_ok(key: &Key, tag: &str) -> bool {
    let Some(want) = unhex(tag) else { return false };
    let mut m = hmac(key);
    m.update(CHECK);
    m.verify_slice(&want).is_ok()
}

fn ctr(key: &Key, nonce: &[u8; 16], data: &mut [u8]) {
    let c = Aes256::new(GenericArray::from_slice(&key.enc));
    let mut n = u128::from_be_bytes(*nonce);
    for chunk in data.chunks_mut(16) {
        let mut b = GenericArray::from(n.to_be_bytes());
        c.encrypt_block(&mut b);
        chunk.iter_mut().zip(b.iter()).for_each(|(x, k)| *x ^= k);
        n = n.wrapping_add(1);
    }
}

pub fn is_sealed(s: &str) -> bool {
    s.starts_with(PREFIX)
}

pub fn seal(key: &Key, plain: &str) -> String {
    let nonce: [u8; 16] = random();
    let mut data = plain.as_bytes().to_vec();
    ctr(key, &nonce, &mut data);
    let mut m = hmac(key);
    m.update(&nonce);
    m.update(&data);
    let tag = m.finalize().into_bytes();
    let mut out = Vec::with_capacity(16 + data.len() + 32);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&data);
    out.extend_from_slice(&tag);
    format!("{PREFIX}{}", hex(&out))
}

/// None: مش مشفّر بهالمفتاح، أو تالف
pub fn open(key: &Key, sealed: &str) -> Option<String> {
    let raw = unhex(sealed.strip_prefix(PREFIX)?)?;
    if raw.len() < 48 {
        return None;
    }
    let (nonce, rest) = raw.split_at(16);
    let (data, tag) = rest.split_at(rest.len() - 32);
    let mut m = hmac(key);
    m.update(nonce);
    m.update(data);
    m.verify_slice(tag).ok()?;
    let mut data = data.to_vec();
    ctr(key, nonce.try_into().ok()?, &mut data);
    String::from_utf8(data).ok()
}

pub fn hex(b: &[u8]) -> String {
    const D: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push(D[(x >> 4) as usize] as char);
        s.push(D[(x & 15) as usize] as char);
    }
    s
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let v = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    s.as_bytes().chunks(2).map(|p| Some(v(p[0])? << 4 | v(p[1])?)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_and_wrong_password() {
        let salt: [u8; 16] = random();
        let k = derive("كلمة سر", &salt, 1000);
        let s = seal(&k, "نص عربي طويل شوي ✓ with English");
        assert!(is_sealed(&s));
        assert!(!s.contains("عربي"));
        assert_eq!(open(&k, &s).as_deref(), Some("نص عربي طويل شوي ✓ with English"));
        assert_ne!(seal(&k, "x"), seal(&k, "x"), "كل مرة nonce جديد");
        let bad = derive("غلط", &salt, 1000);
        assert_eq!(open(&bad, &s), None);
        assert!(check_ok(&k, &check_tag(&k)));
        assert!(!check_ok(&bad, &check_tag(&k)));
        // تعديل بايت واحد بيبطّل الـ HMAC
        let mut t = s.clone().into_bytes();
        let i = t.len() - 70;
        t[i] = if t[i] == b'0' { b'1' } else { b'0' };
        assert_eq!(open(&k, &String::from_utf8(t).unwrap()), None);
        assert_eq!(open(&k, ""), None);
    }

    /// متجه اختبار رسمي لـ AES-256 (FIPS-197 C.3) ليتأكد إنو الكتلة صح
    #[test]
    fn aes256_known_vector() {
        let key: Vec<u8> = (0u8..32).collect();
        let c = Aes256::new(GenericArray::from_slice(&key));
        let mut b = GenericArray::clone_from_slice(&unhex("00112233445566778899aabbccddeeff").unwrap());
        c.encrypt_block(&mut b);
        assert_eq!(hex(&b), "8ea2b7ca516745bfeafc49904b496089");
    }
}
