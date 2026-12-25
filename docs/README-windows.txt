================================================================
  Fruitcraft PC  -  Windows  -  v0.2.3
================================================================

نصب
  fruitcraft-v0.2.3-setup.exe را اجرا کن و «نصب» را بزن. نصب فقط برای
  کاربر خودت است و دسترسی مدیر لازم ندارد (پوشهٔ پیش‌فرض:
  %LOCALAPPDATA%\Programs\Fruitcraft PC). حذف: «برنامه‌های نصب‌شده»ی ویندوز.
  نسخهٔ zip (بدون نصب): کل پوشه را در یک پوشهٔ خالی استخراج کن و
  Fruitcraft.exe را اجرا کن.

لانچر
  پروفایل‌ها (سمت راست)   هر پروفایل یک حساب جدای بازی است؛ پروفایل تازه = حساب تازه.
  «بازی» (یا Enter)        بازی با پروفایل انتخاب‌شده.
  تعداد پروفایل‌ها محدودیت ندارد (ستون پروفایل‌ها با چرخ ماوس اسکرول می‌شود).
  حساب                     کارت حساب از داده‌های خود بازی: نام، سطح، کد بازیابی
                           (کپی)، دستاوردها؛ «قهرمان‌ها»، «کارت‌ها»، «ساختمان‌ها»
                           (ساختمان‌ها و منابع)، «دستاوردها» (همهٔ دستاوردها با
                           تصویر)؛ «مدیریت»: نام پروفایل، شناسهٔ دستگاه، پوشهٔ
                           ذخیره، پشتیبان‌گیری و بازیابی (*.fcbackup)، حذف.
                           کلیدهای ۱ تا ۵ زیرصفحه‌ها را باز می‌کنند.
  حذف پروفایل              آیکون سطل کنار هر پروفایل، کلیک راست (تغییر نام /
                           پشتیبان‌گیری / حذف) یا کلید Delete. گزینهٔ «حذف
                           اطلاعات ذخیره‌شده این پروفایل هم» فقط پوشهٔ ذخیرهٔ
                           همان پروفایل را پاک می‌کند. حذف آخرین پروفایل یک
                           «پروفایل ۱» تازه می‌سازد.
  تنظیمات                  عمومی: سرور، گرافیک. نمایش: پنجره‌ای (پیش‌فرض،
                           ۱۲۸۰×۷۲۰)، پنجره بدون حاشیه، تمام‌صفحه؛ اندازه‌های
                           آماده یا دلخواه؛ به خاطر سپردن اندازه و جای پنجره.
                           دیباگ: حالت دیباگ و کنسول زنده (پیش‌فرض خاموش).
  درباره                   ناشر ZHUFYER PLAY، توسعه‌دهنده ZHUFYER DEV، نسخه‌ها.

حالت دیباگ (debug.config)
  فایل debug.config کنار Fruitcraft.exe است و همهٔ گزینه‌هایش توضیح فارسی و
  انگلیسی دارند. enabled = 1 حالت دیباگ را روشن می‌کند؛ با console = 1 بازی
  داخل «میز کار دیباگ» باز می‌شود: چپ کنسول Lua (help برای راهنما)، وسط خود
  بازی، راست بازرس (درخواست‌ها، جدول داده‌ها، ابزارها). اجرای کد Lua فقط با
  lua_console = 1 و فقط در همین بازیِ روی این کامپیوتر؛ سمت سرور فقط‌خواندنی است.
  از ۰٫۲٫۵ درخواست‌ها و پاسخ‌های رمزشدهٔ بازی (edata) در بازرس به «متن ساده»
  (JSON خوانا، پیش‌فرض) و «خام» دیده می‌شوند؛ در کنسول: req، req <n>، last.
  لاگ: fruitcraft-debug.log. اطلاعات حساس پوشانده می‌شود (***).
  در بازی، F11 بین تمام‌صفحه و حالت انتخاب‌شده جابه‌جا می‌کند؛ Esc = دکمهٔ «برگشت»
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
Install: run fruitcraft-v0.2.3-setup.exe (per user, no admin rights;
uninstall from Windows "Installed apps"), or extract the zip into an empty
folder and start Fruitcraft.exe.
Every launcher profile is a separate game account (own save folder and
device id). The Account tab shows the account's recovery code and backs the
account up to / restores it from a .fcbackup file.
Settings: server (Iran / Auto / Global), graphics (Auto / Safe = software
OpenGL); Display: windowed (default, 1280x720 client area), borderless or
full screen, preset or custom size, remember size and position (F11 in the
game toggles full screen). Profiles are deleted from the row's trash icon,
the right-click menu or the Delete key (optionally with that profile's own
save). Requires Windows 10/11 64-bit.
Logs: fruitcraft.log and fruitcraft-engine.log next to Fruitcraft.exe
(or %LOCALAPPDATA%\Fruitcraft\logs when that folder is read-only).

Game (c) TOD Studio - personal, non-commercial port. Runtime: Solar2D
(see LICENSE-Solar2D.txt). Launcher font: Vazirmatn (SIL Open Font License,
OFL-Vazirmatn.txt). Source: https://github.com/zhufyer/fruitcraft-pc
