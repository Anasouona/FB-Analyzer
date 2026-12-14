<div align="center">

<img src="src-tauri/icons/icon.png" width="88" alt="">

# FB Analyzer · محلل فيسبوك

**Review and clean up your Facebook history: fully offline, on your own computer.**

Windows · Arabic / English / German · Light & dark · MIT

[English](#english) · [العربية](#العربية)

<img src="docs/screenshots/review-en-dark.png" width="860" alt="FB Analyzer: review screen">

</div>

---

## English

Facebook lets you download everything you ever posted as a ZIP file. That file is huge and hard to read.
FB Analyzer opens it and turns it into a review queue: you go through your posts, comments, messages and
reactions, decide what to **delete**, **archive** or **keep**, and track what you have actually removed.

### Features

- **Reads every Facebook export format:** JSON and HTML, single or split ZIPs, old and new folder layouts.
- **Risk scan:** flags insults, political and religious content, scams and other topics, with severity levels.
  You can edit every rule in the app.
- **Personal info scan:** finds phone numbers, emails, IBANs (checksum-verified), card numbers (Luhn-verified),
  passwords, ID/passport numbers and street addresses you wrote. Matches are shown partly masked.
- **Photo location scan:** Facebook keeps GPS coordinates, upload IP address and camera model for many photos
  inside the export. The app lists every photo that reveals where you were.
- **Learning assistant:** learns from your own decisions and ranks the rest by how likely you are to delete them.
- **Progress tracking:** open a newer export and the app marks what has really disappeared from Facebook.
- **Insights:** activity over time, the people you argue with most, active hours, topics.
- **Undo for everything** (Ctrl+Z), daily backups, CSV export, optional password lock (AES-256).
- **Keyboard first:** <kbd>D</kbd> delete · <kbd>A</kbd> archive · <kbd>K</kbd> keep · <kbd>↑</kbd>/<kbd>↓</kbd> move · <kbd>/</kbd> search.

### Screenshots

<sub>All screenshots use an invented demo account: names, numbers and places are not real.</sub>

| Insights | Photos that reveal where you were |
|---|---|
| <img src="docs/screenshots/insights-en-dark.png" alt="Insights"> | <img src="docs/screenshots/photos-ar.png" alt="Photo locations"> |
| **Personal info, masked** | **About** |
| <img src="docs/screenshots/privacy-ar.png" alt="Personal info scan"> | <img src="docs/screenshots/about-en-dark.png" alt="About"> |

### Privacy

The app **never connects to the internet**. The window is locked by a strict Content-Security-Policy, WebView2's
background services are disabled, and all fonts and icons are bundled. Your data stays in
`%APPDATA%\com.anas.fbanalyzer\`. See [SECURITY.md](SECURITY.md).

### Install

Download `FB-Analyzer_x.y.z_x64-setup.exe` from the [Releases](../../releases) page and run it.
No admin rights needed. Windows 10/11 (WebView2 is already part of Windows 11).

Then, on Facebook: *Settings → Your information → Download your information*, choose **JSON**, wait for
the e-mail, download the ZIP and open it in the app.

### Build from source

Requirements: [Rust](https://rustup.rs) (stable, MSVC) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
cd src-tauri
cargo test --release     # tests
cargo build --release    # target\release\fb-analyzer.exe
```

Installer:

```powershell
cargo install tauri-cli --version "^2" --locked
cd src-tauri
cargo tauri build        # target\release\bundle\nsis\*.exe
```

`build.ps1` runs the tests, builds the exe and creates desktop and Start-menu shortcuts.

No export of your own yet? Generate a fake one (invented account, posts, photos with GPS) and open it in the app:

```powershell
powershell -ExecutionPolicy Bypass -File docs\make-demo.ps1 -out demo.zip
```

### Project layout

| Path | What |
|---|---|
| `src-tauri/src/engine.rs` | Reads Facebook exports, applies the rules |
| `src-tauri/src/export.rs` | Detects and normalises every export format |
| `src-tauri/src/privacy.rs` | Personal-info and photo-metadata scan |
| `src-tauri/src/model.rs` | Filters, sorting, statistics, learning assistant |
| `src-tauri/src/store.rs` | SQLite store, undo, cache, backups |
| `src-tauri/src/crypto.rs` | Optional lock (AES-256 + HMAC, PBKDF2) |
| `src-tauri/resources/rules.json` | All classification and risk rules |
| `ui/` | The interface (plain HTML/CSS/JS, no framework) |

### Personal starting decisions (optional)

If you put a `decisions.json` in `%APPDATA%\com.anas.fbanalyzer\`, the app uses it as starting suggestions
("Anas logic") the first time it opens an export. The format is
`{ "<item key>": ["D" | "A", "<reason>"] }`. The file is personal and is never part of the repository.

### License

[MIT](LICENSE) © 2026 [Anas Aoun Alsoud](https://www.anasaounalsoud.eu/), Information Security Expert.

---

<div dir="rtl">

## العربية

فيسبوك بيسمحلك تنزّل كل شي نشرته بحياتك بملف ZIP، بس الملف ضخم وصعب ينقرا.
محلل فيسبوك بيفتحه وبيحوّله لقائمة مراجعة: بتمرق على منشوراتك وكومنتاتك ورسائلك وتفاعلاتك، بتقرر شو **تحذف**
أو **تأرشف** أو **تخلّي**، وبتتابع شو انحذف فعلاً من فيسبوك.

### الميزات

- **بيقرا كل صيغ تنزيل فيسبوك:** JSON وHTML، ملف واحد أو مقسوم، الترتيب القديم والجديد.
- **فحص المخاطر:** مسبات، سياسة، دين، احتيال وغيرها، مع درجة الخطورة. وكل القواعد بتتعدّل من البرنامج.
- **فحص المعلومات الحساسة:** أرقام تلفون، إيميلات، IBAN (مع فحص صحة الرقم)، بطاقات بنكية، كلمات سر،
  أرقام هوية وجواز، وعناوين سكن. بتنعرض مخفية جزئياً.
- **فحص أماكن الصور:** فيسبوك محتفظ بإحداثيات GPS وعنوان الـ IP ونوع الجهاز لكتير صور جوّا التنزيل.
  البرنامج بيعرضلك كل صورة بتكشف وين كنت.
- **مساعد بيتعلّم** من قراراتك وبيرتّب الباقي حسب احتمال إنك تحذفه.
- **متابعة الحذف:** افتح تنزيل أحدث والبرنامج بيعلّم شو اختفى فعلاً من فيسبوك.
- **إحصائيات:** نشاطك مع الوقت، مين بتتناقش معهم أكتر، ساعات النشاط، المواضيع.
- **تراجع عن أي شي** (Ctrl+Z)، نسخ احتياطية يومية، تصدير CSV، وقفل بكلمة سر (AES-256).

### صور من البرنامج

<sub>كل الصور من حساب تجريبي: الأسماء والأرقام والأماكن مش حقيقية.</sub>

<img src="docs/screenshots/review-ar.png" alt="المراجعة">

<img src="docs/screenshots/insights-ar.png" alt="الإحصائيات">

### الخصوصية

البرنامج **ما بيتصل بالإنترنت أبداً**. كل بياناتك بتضل بـ `%APPDATA%\com.anas.fbanalyzer\`.

### التنصيب

نزّل `FB-Analyzer_x.y.z_x64-setup.exe` من صفحة [Releases](../../releases) وشغّله (ما بيحتاج صلاحيات مدير).

بعدين من فيسبوك: *الإعدادات ← معلوماتك ← تنزيل معلوماتك*، اختار **JSON**، استنى الإيميل، نزّل الـ ZIP وافتحه بالبرنامج.

### الرخصة

[MIT](LICENSE) © 2026 [Anas Aoun Alsoud](https://www.anasaounalsoud.eu/)، خبير أمن المعلومات.

</div>
