# بيعمل تنزيل فيسبوك وهمي بالكامل (أسماء مخترعة) للقطات الشاشة
param([string]$out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$rnd = New-Object Random 42
$me = 'Sami Haddad'
$root = 'your_facebook_activity'
$start = [DateTimeOffset]::new(2025, 1, 5, 0, 0, 0, [TimeSpan]::Zero).ToUnixTimeSeconds()
$span = 360 * 86400
function ts { param($i, $n) [int64]($start + $span * $i / $n + $rnd.Next(8 * 3600, 23 * 3600)) }

$files = @{}

# ===== الصور: رسومات بسيطة (سما، شمس، جبال) =====
$palettes = @(@('#2a78d6', '#9cc8f5', '#1baf7a'), @('#eb6834', '#f7c59f', '#6b3e26'), @('#1b2a49', '#5c7aa8', '#e8c547'),
    @('#0f766e', '#99f6e4', '#365314'), @('#7c3aed', '#f0abfc', '#1e1b4b'), @('#b45309', '#fde68a', '#78350f'))
$imgs = @()
for ($k = 0; $k -lt 6; $k++) {
    $p = $palettes[$k]
    $bmp = New-Object Drawing.Bitmap 640, 480
    $g = [Drawing.Graphics]::FromImage($bmp); $g.SmoothingMode = 'AntiAlias'
    $br = New-Object Drawing.Drawing2D.LinearGradientBrush ([Drawing.Point]::new(0, 0)), ([Drawing.Point]::new(0, 480)), ([Drawing.ColorTranslator]::FromHtml($p[0])), ([Drawing.ColorTranslator]::FromHtml($p[1]))
    $g.FillRectangle($br, 0, 0, 640, 480)
    $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(230, 255, 240, 200))), 430 + $k * 10, 60, 90, 90)
    $pts = @([Drawing.Point]::new(0, 480), [Drawing.Point]::new(0, 330))
    for ($x = 0; $x -le 640; $x += 80) { $pts += [Drawing.Point]::new($x, 300 + $rnd.Next(-70, 60)) }
    $pts += [Drawing.Point]::new(640, 480)
    $g.FillPolygon((New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml($p[2]))), $pts)
    $ms = New-Object IO.MemoryStream; $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $bmp.Dispose()
    $uri = "$root/posts/media/Demo_Album/photo_$($k + 1).jpg"
    $files[$uri] = $ms.ToArray(); $imgs += $uri
}
# أماكن عامة معروفة
$places = @(@(52.51628, 13.37770), @(50.94130, 6.95828), @(48.13743, 11.57549), @(53.54155, 9.98410))
function photo($uri, $gps, $t) {
    $ex = @{ upload_ip = "203.0.113.$($rnd.Next(10, 250))"; taken_timestamp = $t - 3600; camera_make = 'Google'; camera_model = 'Pixel 8' }
    if ($gps) { $ex.latitude = $gps[0]; $ex.longitude = $gps[1] }
    @{ media = @{ uri = $uri; creation_timestamp = $t; title = ''; media_metadata = @{ photo_metadata = @{ exif_data = @($ex) } } } }
}

# ===== المنشورات =====
$postTexts = @(
    'صباح الخير يا جماعة، يوم جديد وبداية جديدة ☀️',
    'أخيراً خلصت الامتحانات! شكراً لكل حدا دعمني 🙏',
    'رحلة حلوة كتير اليوم مع الأصدقاء',
    'مين بيعرف محل منيح لتصليح الموبايلات ببرلين؟ اتصلوا فيني على +49 176 55501234',
    'Heute war ein richtig schöner Tag am See.',
    'السياسيين كلهم كذابين وما حدا فيهم بيستاهل صوتنا، الحكومة الفاسدة لازم ترحل',
    'عيد ميلاد سعيد لأختي الغالية ❤️🎂',
    'ساكن هلق بـ Musterstraße 12, 10115 Berlin إذا حدا بدو يزورني',
    'تعلمت اليوم طبخة جديدة: مقلوبة 😋',
    'New job, new city. Wish me luck!',
    'يا حمار شو هالحكي؟ ما بتفهم شي',
    'Throwback to last summer 🌊',
    'الحمدلله على كل حال',
    'حدا بيعرف دورة ألماني B2 منيحة؟',
    'بيع وشراء دولار عن طريق شام كاش بأحسن سعر، راسلوني خاص',
    'Fußball am Wochenende? Wer ist dabei?',
    'كل سنة وانتو سالمين بمناسبة العيد 🌙',
    'ذكريات من الجامعة، اشتقتلكم يا شباب',
    'Coffee first, everything else later ☕',
    'حولولي على هالحساب DE89 3704 0044 0532 0130 00 ثمن التذكرة'
)
$posts = @()
for ($i = 0; $i -lt $postTexts.Count; $i++) {
    $t = ts $i $postTexts.Count
    $p = @{ timestamp = $t; title = "$me updated his status."; data = @(@{ post = $postTexts[$i]; update_timestamp = $t }) }
    if ($i -in 2, 4, 11, 17, 7, 9) {
        $n = [array]::IndexOf(@(2, 4, 11, 17, 7, 9), $i)
        $gps = if ($n -lt 4) { $places[$n] } else { $null }
        $p.title = "$me added a new photo."
        $p.attachments = @(@{ data = @(photo $imgs[$n] $gps $t) })
    }
    $posts += $p
}
$files["$root/posts/your_posts__check_ins__photos_and_videos_1.json"] = ConvertTo-Json @($posts) -Depth 12

# ===== الكومنتات =====
$friends = 'Lina Kassem', 'Omar Nasser', 'Maya Saleh', 'Karim Daher', 'Nour Haddad', 'Julia Becker', 'Tom Wagner', 'Rami Khoury', 'Dana Aziz', 'Hadi Mansour'
$pages = 'أخبار اليوم', 'Berlin Tipps', 'مطبخ ستي', 'Tech Daily'
$commentTexts = @(
    'مبروك من كل قلبي 🎉', 'الله يوفقك', 'هههههه والله صح', 'Sounds great!', 'ابعتلي التفاصيل خاص',
    'شو هالغباء؟ انت حمار ولا شو', 'Danke dir!', 'وين هاد المكان؟ حلو كتير', 'متفق معك 100%', 'لا والله مش هيك القصة',
    'الحكومة لازم تستقيل، ما في أمل بهالبلد', 'إيميلي sami.haddad@example.com ابعتلي الملف', 'نشالله بنشوفك قريب', 'Nice pic 😍', 'الصورة بتجنن',
    'تسلم ايدك', 'هاد الكلام غلط وانت عم تكذب', 'رقمي 0176 5550 1234 احكيني', 'Bin dabei!', 'يعطيك العافية'
)
$comments = @()
for ($i = 0; $i -lt 90; $i++) {
    $t = ts $i 90
    $who = if ($i % 5 -eq 4) { $pages[$i % $pages.Count] } else { $friends[$rnd.Next($friends.Count)] }
    $txt = $commentTexts[$i % $commentTexts.Count]
    $comments += @{ timestamp = $t; title = "$me commented on $who's post."; data = @(@{ comment = @{ timestamp = $t; comment = $txt; author = $me } }) }
}
$files["$root/comments_and_reactions/comments.json"] = ConvertTo-Json @{ comments_v2 = @($comments) } -Depth 12

# ===== التفاعلات =====
$kinds = 'LIKE', 'LIKE', 'LIKE', 'LOVE', 'LOVE', 'HAHA', 'WOW', 'SAD', 'CARE', 'ANGER'
$reacts = @()
for ($i = 0; $i -lt 260; $i++) {
    $t = ts $i 260
    $who = if ($i % 3 -eq 0) { $pages[$rnd.Next($pages.Count)] } else { $friends[$rnd.Next($friends.Count)] }
    $reacts += @{ timestamp = $t; title = "$me reacted to $who's post."; data = @(@{ reaction = @{ reaction = $kinds[$rnd.Next($kinds.Count)]; actor = $me } }) }
}
$files["$root/comments_and_reactions/likes_and_reactions_1.json"] = ConvertTo-Json @($reacts) -Depth 12

# ===== الرسائل =====
$threads = @{
    'Lina Kassem' = @('كيفك؟ صرلنا زمان ما حكينا', 'بكرا منلتقى الساعة 6؟', 'تمام، بشوفك هونيك', 'Happy birthday!! 🎂')
    'Omar Nasser' = @('ابعتلي صور الرحلة', 'كلمة السر للواي فاي: Gast2025!', 'شكراً كتير', 'يلا منحكي بعدين')
    'Julia Becker' = @('Hast du morgen Zeit?', 'Super, bis dann!', 'Danke für gestern', 'Schönes Wochenende!')
}
$tn = 0
foreach ($name in $threads.Keys) {
    $msgs = @(); $j = 0
    foreach ($m in $threads[$name]) {
        $t = (ts ($j * 3 + $tn) 14) * 1000
        $msgs += @{ sender_name = $me; timestamp_ms = $t; content = $m }
        $msgs += @{ sender_name = $name; timestamp_ms = $t + 60000; content = 'OK 👍' }
        $j++
    }
    $slug = ($name.ToLower() -replace ' ', '') + "_$($tn + 100)"
    $files["$root/messages/inbox/$slug/message_1.json"] = ConvertTo-Json @{ title = $name; participants = @(@{ name = $me }, @{ name = $name }); messages = @($msgs) } -Depth 12
    $tn++
}
$files['personal_information/profile_information/profile_information.json'] = ConvertTo-Json @{ profile_v2 = @{ name = @{ full_name = $me } } } -Depth 5

# ===== ZIP =====
if (Test-Path $out) { Remove-Item $out -Force }
$fs = [IO.File]::Open($out, 'Create'); $zip = New-Object IO.Compression.ZipArchive $fs, ([IO.Compression.ZipArchiveMode]::Create)
foreach ($k in $files.Keys) {
    $e = $zip.CreateEntry($k); $s = $e.Open()
    $b = if ($files[$k] -is [byte[]]) { $files[$k] } else { (New-Object Text.UTF8Encoding $false).GetBytes($files[$k]) }
    $s.Write($b, 0, $b.Length); $s.Dispose()
}
$zip.Dispose(); $fs.Dispose()
"$out  $((Get-Item $out).Length) bytes, $($files.Count) files"
