# Security policy

FB Analyzer handles one of the most personal files a person owns: their full Facebook history.
It is built so that this file never leaves the computer.

## What the app guarantees

- **No network at runtime.** The window's Content-Security-Policy allows only the app's own
  local protocols (`ipc:`, `http://ipc.localhost`, `http://media.localhost`). WebView2 is started
  with its background services (updates, telemetry, Safe Browsing) disabled and its proxy pointed
  at a dead address, so nothing can reach the internet.
- **No fonts, scripts or images from the web.** Everything the window shows is bundled in the binary.
- **Local storage only.** Decisions, settings and the analysis cache live in
  `%APPDATA%\com.anas.fbanalyzer\`. The optional lock encrypts the analysed text in that database
  (AES-256, key from PBKDF2-SHA256).
- **Facebook links open only on request.** The single exception to "no network" is the
  "Open on Facebook" button, which hands a `https://facebook.com/...` link to your default browser.

## Reporting a vulnerability

Please **do not** open a public issue for security problems.
Use GitHub's private vulnerability reporting (the repository's *Security* tab → *Report a vulnerability*),
or contact the author through https://www.anasaounalsoud.eu/.

Include the version (shown in Settings → About), what you did, and what happened.
You can expect a first reply within a few days.
