# بناء محلل فيسبوك: اختبارات ← بناء ← نسخ الـ exe ← اختصارات
# الاستعمال:  powershell -ExecutionPolicy Bypass -File build.ps1
$ErrorActionPreference = 'Stop'
$app = $PSScriptRoot
$exe = Join-Path $app 'FB-Analyzer.exe'

if (Get-Process FB-Analyzer -ErrorAction SilentlyContinue) {
    throw 'البرنامج مفتوح. سكّره وأعد المحاولة.'
}

Push-Location (Join-Path $app 'src-tauri')
try {
    Write-Host '== الاختبارات ==' -ForegroundColor Cyan
    cargo test --release
    if ($LASTEXITCODE) { throw 'في اختبار فشلان، ما رح ابني.' }

    Write-Host '== البناء ==' -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE) { throw 'فشل البناء.' }
} finally { Pop-Location }

Copy-Item (Join-Path $app 'src-tauri\target\release\fb-analyzer.exe') $exe -Force

# اختصار على سطح المكتب وبقائمة ابدأ (WScript ما بيقبل أسماء عربية، فمنسمّي بعدين)
$sh = New-Object -ComObject WScript.Shell
foreach ($dir in [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs')) {
    $tmp = Join-Path $dir 'fb-analyzer-tmp.lnk'
    $lnk = $sh.CreateShortcut($tmp)
    $lnk.TargetPath = $exe
    $lnk.WorkingDirectory = $app
    $lnk.IconLocation = "$exe,0"
    $lnk.Save()
    Move-Item $tmp (Join-Path $dir 'محلل فيسبوك.lnk') -Force
}

Write-Host "✓ جاهز: $exe" -ForegroundColor Green
