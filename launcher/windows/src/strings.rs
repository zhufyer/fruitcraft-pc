//! Every user-visible text of the launcher (Persian, logical order: Windows
//! shapes and orders it with DT_RTLREADING / MB_RTLREADING).

pub const APP: &str = "Fruitcraft";

pub const SUBTITLE: &str = "انتخاب پروفایل و شروع بازی";
pub const EMPTY: &str = "خالی";
pub const START: &str = "شروع";
pub const CREATE: &str = "ساخت پروفایل";
pub const QUIT: &str = "خروج";
pub const NAME_LABEL: &str = "نام:";
pub const SERVER_LABEL: &str = "سرور:";
pub const SERVER_IRAN: &str = "ایران";
pub const SERVER_AUTO: &str = "خودکار";
pub const SERVER_GLOBAL: &str = "جهانی";
pub const GRAPHICS_AUTO: &str = "گرافیک: خودکار";
pub const GRAPHICS_SOFTWARE: &str = "گرافیک: ایمن";
pub const STATUS_SOFTWARE_GL: &str =
    "کارت گرافیک این کامپیوتر OpenGL 2.1 ندارد؛ بازی با گرافیک ایمن (نرم‌افزاری) اجرا می‌شود…";
pub const HINT: &str = "Enter: شروع    Esc: خروج    چپ و راست: انتخاب پروفایل";

pub const STATUS_PROBING: &str = "در حال بررسی اتصال به سرور…";
pub const STATUS_STARTING: &str = "در حال اجرای بازی…";
pub const STATUS_ENDED: &str = "بازی بسته شد. برای بازی دوباره «شروع» را بزن.";

pub const BTN_OK: &str = "باشه";
pub const BTN_CANCEL: &str = "انصراف";
pub const BTN_RUN_ANYWAY: &str = "اجرا";
pub const BTN_BACK: &str = "بازگشت";

pub fn profile_title(n: usize) -> String {
    format!("پروفایل {}", persian_digits(n))
}

pub fn persian_digits(n: usize) -> String {
    n.to_string()
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from_u32(0x06F0 + d).unwrap_or(c),
            None => c,
        })
        .collect()
}

pub fn server_unreachable(host: &str) -> String {
    format!(
        "سرور بازی ({host}) جواب نداد.\n\n\
         بدون اتصال به سرور، بازی در صفحهٔ بارگذاری می‌ماند.\n\
         اینترنت را بررسی کن؛ اگر در ایران هستی «ایران» و اگر خارج از ایران یا با فیلترشکن هستی «جهانی» را انتخاب کن.\n\n\
         باز هم اجرا شود؟"
    )
}

pub const ALL_PROFILES_EXIST: &str =
    "هر چهار پروفایل ساخته شده‌اند.\n\nیکی را انتخاب کن؛ برای تغییر نامش، نام تازه را بنویس و «شروع» را بزن.";

pub fn game_crashed(code: i64, log_dir: &str) -> String {
    format!(
        "بازی غیرمنتظره بسته شد (کد {code}).\n\n\
         اگر در لاگ از کارت گرافیک یا OpenGL حرفی هست، درایور گرافیک را به‌روز کن.\n\n\
         فایل‌های fruitcraft.log و fruitcraft-engine.log را برای پشتیبانی بفرست:\n{log_dir}"
    )
}

pub fn game_hung(log_dir: &str) -> String {
    format!(
        "پنجرهٔ بازی بیش از ۳۰ ثانیه پاسخ نداده است.\n\n\
         معمولاً یعنی بازی به سرورش وصل نشده (سرور دیگری را در لانچر امتحان کن) \
         یا کارت گرافیک صحنه را نکشیده.\n\n\
         فایل‌های fruitcraft.log و fruitcraft-engine.log در این پوشه‌اند:\n{log_dir}"
    )
}

pub fn engine_start_failed(err: &str) -> String {
    format!("موتور بازی اجرا نشد:\n{err}\n\nکل پوشه را از فایل zip دوباره استخراج کن.")
}

pub fn install_broken(detail: &str) -> String {
    format!(
        "فایل‌های بازی کامل نیستند:\n{detail}\n\n\
         فایل zip را در یک پوشهٔ خالی استخراج کن و Fruitcraft.exe را از همان‌جا اجرا کن."
    )
}

pub fn graphics_unsupported(log_dir: &str) -> String {
    format!(
        "بازی به OpenGL 2.1 نیاز دارد و نه درایور کارت گرافیک و نه گرافیک ایمن (نرم‌افزاری) آن را راه نینداخت.\n\n\
         درایور کارت گرافیک را از سایت سازنده‌اش (Intel / AMD / NVIDIA) نصب کن.\n\n\
         فایل‌های fruitcraft.log و fruitcraft-engine.log در این پوشه‌اند:\n{log_dir}"
    )
}

pub const ALREADY_RUNNING: &str = "لانچر Fruitcraft همین حالا باز است.";

pub fn internal_error(detail: &str) -> String {
    format!("خطای داخلی لانچر:\n{detail}\n\nفایل fruitcraft.log را برای پشتیبانی بفرست.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits() {
        assert_eq!(persian_digits(1234), "۱۲۳۴");
        assert_eq!(profile_title(3), "پروفایل ۳");
    }
}
