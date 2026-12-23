================================================================
  Fruitcraft PC  -  Windows  -  v0.2.2
================================================================

نصب
  fruitcraft-v0.2.2-setup.exe را اجرا کن و «نصب» را بزن. نصب فقط برای
  کاربر خودت است و دسترسی مدیر لازم ندارد (پوشهٔ پیش‌فرض:
  %LOCALAPPDATA%\Programs\Fruitcraft PC). حذف: «برنامه‌های نصب‌شده»ی ویندوز.
  نسخهٔ zip (بدون نصب): کل پوشه را در یک پوشهٔ خالی استخراج کن و
  Fruitcraft.exe را اجرا کن.

لانچر
  پروفایل‌ها (سمت راست)   هر پروفایل یک حساب جدای بازی است؛ پروفایل تازه = حساب تازه.
  «بازی» (یا Enter)        بازی با پروفایل انتخاب‌شده.
  حساب                     نام پروفایل، کد بازیابی حساب (کپی)، شناسهٔ دستگاه،
                           پوشهٔ ذخیره، پشتیبان‌گیری و بازیابی (*.fcbackup)، حذف.
  تنظیمات                  سرور، گرافیک، حالت نمایش (تمام‌صفحه / پنجرهٔ بزرگ)،
                           اندازهٔ پنجره.
  در بازی، F11 بین تمام‌صفحه و پنجرهٔ بزرگ جابه‌جا می‌کند؛ Esc = دکمهٔ «برگشت»
  بازی؛ Alt+F4 بازی را می‌بندد.

سرور
  ایران    iran.fruitcraft.ir    (داخل ایران، بدون فیلترشکن)
  خودکار   انتخاب خود بازی؛ اگر جواب ندهد، سرور دیگر
  جهانی    global.fruitcraft.co  (خارج از ایران یا با فیلترشکن)

گرافیک
  خودکار  کارت گرافیک بررسی می‌شود؛ اگر OpenGL 2.1 نداشت، خودش ایمن را می‌زند
  ایمن    همیشه با گرافیک نرم‌افزاری (Mesa llvmpipe، کندتر ولی بدون درایور)

اگر مشکلی بود این دو فایل را بفرست (کنار Fruitcraft.exe، یا در
%LOCALAPPDATA%\Fruitcraft\logs) - دکمهٔ «پوشهٔ لاگ‌ها» در تنظیمات:
  fruitcraft.log          لانچر
  fruitcraft-engine.log   خود بازی

پوشه‌های engine، engine-softgl و data را جابه‌جا یا حذف نکن.

----------------------------------------------------------------
Install: run fruitcraft-v0.2.2-setup.exe (per user, no admin rights;
uninstall from Windows "Installed apps"), or extract the zip into an empty
folder and start Fruitcraft.exe.
Every launcher profile is a separate game account (own save folder and
device id). The Account tab shows the account's recovery code and backs the
account up to / restores it from a .fcbackup file.
Settings: server (Iran / Auto / Global), graphics (Auto / Safe = software
OpenGL), display (borderless full screen / large borderless window, F11 in
the game switches) and window size. Requires Windows 10/11 64-bit.
Logs: fruitcraft.log and fruitcraft-engine.log next to Fruitcraft.exe
(or %LOCALAPPDATA%\Fruitcraft\logs when that folder is read-only).

Game (c) TOD Studio - personal, non-commercial port. Runtime: Solar2D
(see LICENSE-Solar2D.txt). Launcher font: Vazirmatn (SIL Open Font License,
OFL-Vazirmatn.txt). Source: https://github.com/zhufyer/fruitcraft-pc
