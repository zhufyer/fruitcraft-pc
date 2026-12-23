================================================================
  Fruitcraft PC  -  Windows  -  v0.2.1
================================================================

اجرا
  1. کل این پوشه را در یک پوشهٔ خالی (جایی که اجازهٔ نوشتن داری) استخراج کن.
  2. Fruitcraft.exe را اجرا کن.
  3. پروفایل را انتخاب کن، نام را بنویس، سرور را انتخاب کن و «شروع» (یا Enter) را بزن.

سرور
  ایران    iran.fruitcraft.ir    (داخل ایران، بدون فیلترشکن)
  خودکار   انتخاب خود بازی؛ اگر جواب ندهد، سرور دیگر
  جهانی    global.fruitcraft.co  (خارج از ایران یا با فیلترشکن)

اگر مشکلی بود این دو فایل را بفرست (کنار Fruitcraft.exe، یا در
%LOCALAPPDATA%\Fruitcraft\logs):
  fruitcraft.log          لانچر
  fruitcraft-engine.log   خود بازی

گرافیک (دکمهٔ زیر سرور)
  گرافیک: خودکار  کارت گرافیک بررسی می‌شود؛ اگر OpenGL 2.1 نداشت، خودش ایمن را می‌زند
  گرافیک: ایمن    همیشه با گرافیک نرم‌افزاری (Mesa llvmpipe، کندتر ولی بدون درایور)

پوشه‌های engine، engine-softgl و data را جابه‌جا یا حذف نکن.

----------------------------------------------------------------
Run: extract everything into an empty folder and start Fruitcraft.exe.
Pick a profile and a server (Iran / Auto / Global), press Start or Enter.
Logs: fruitcraft.log and fruitcraft-engine.log next to Fruitcraft.exe
(or %LOCALAPPDATA%\Fruitcraft\logs when that folder is read-only).
Graphics: "Auto" checks the driver and falls back to software OpenGL
(Mesa llvmpipe in engine-softgl) when it lacks OpenGL 2.1; "Safe" always
uses software OpenGL. Requires Windows 10/11 64-bit.

Game (c) TOD Studio - personal, non-commercial port. Runtime: Solar2D
(see LICENSE-Solar2D.txt). Source: https://github.com/zhufyer/fruitcraft-pc
