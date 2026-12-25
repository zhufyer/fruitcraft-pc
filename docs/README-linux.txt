================================================================
  Fruitcraft PC  -  Linux  -  v0.2.3
================================================================

پیش‌نیازها
  Debian / Ubuntu:
    sudo apt install python3 python3-tk python3-pil python3-pil.imagetk wine
  Fedora:
    sudo dnf install python3-tkinter python3-pillow-tk wine
  Arch:
    sudo pacman -S tk python-pillow wine
  (اختیاری: xdotool برای نام‌گذاری پنجرهٔ بازی)

اجرا
  ./Fruitcraft        (یا: python3 fruitcraft.py)
  اگر اجرا نشد:  chmod +x Fruitcraft fruitcraft.py

* اولین اجرای هر پروفایل، محیط Wine آن را می‌سازد (۱ تا ۳ دقیقه).
* هر پروفایل محیط Wine جدا دارد:  ~/.local/share/Fruitcraft/profiles/pN/
* انتخاب سرور:  ~/.config/fruitcraft/server.txt
* لاگ‌ها:  fruitcraft.log و fruitcraft-engine.log کنار همین فایل
  (یا ~/.local/state/fruitcraft اگر این پوشه قابل نوشتن نباشد)

نکته: Tk متن فارسیِ داخل کادر «نام:» را هنگام تایپ بدون اتصال حروف نشان
می‌دهد؛ روی کارت‌ها نام درست و چسبیده نمایش داده می‌شود.

----------------------------------------------------------------
Install python3, Tk, Pillow (with ImageTk) and Wine, then run ./Fruitcraft.
The game is the Windows Solar2D build running through Wine (x86-64 Linux);
each profile has its own Wine prefix. Logs: fruitcraft.log and
fruitcraft-engine.log next to this file.

Game (c) TOD Studio - personal, non-commercial port. Runtime: Solar2D
(see LICENSE-Solar2D.txt). Source: https://github.com/zhufyer/fruitcraft-pc
