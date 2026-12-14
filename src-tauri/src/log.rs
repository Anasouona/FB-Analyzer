//! سجل أحداث بسيط بملف: بيساعد نعرف شو صار إذا في مشكلة.
//! الملف logs/fb-analyzer.log، ولما يكبر عن 1 ميغا بيصير .old ومنبلّش جديد.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_BYTES: u64 = 1024 * 1024;

static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();

pub fn init(dir: &Path) {
    let dir = dir.join("logs");
    let _ = fs::create_dir_all(&dir);
    let _ = FILE.set(Mutex::new(dir.join("fb-analyzer.log")));
    // أي انهيار بينكتب بالسجل قبل ما يسكّر البرنامج
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write("PANIC", &info.to_string());
        prev(info);
    }));
}

pub fn info(msg: &str) {
    write("INFO", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}

fn write(level: &str, msg: &str) {
    let Some(lock) = FILE.get() else { return };
    let Ok(path) = lock.lock() else { return };
    append(&path, level, msg);
}

fn append(path: &Path, level: &str, msg: &str) {
    if fs::metadata(path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(path, path.with_extension("log.old"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "{now} [{level}] {}", msg.replace('\n', " | "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_when_big() {
        let dir = std::env::temp_dir().join(format!("fb-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.log");
        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&path, "INFO", "سطر\nتاني");
        assert!(path.with_extension("log.old").exists(), "القديم انحفظ");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.ends_with("[INFO] سطر | تاني\n"), "{text}");
    }
}
