//! Texts of the setup program (Persian, logical order).

pub const WINDOW_TITLE: &str = "نصب Fruitcraft PC";
pub const UNINSTALL_WINDOW_TITLE: &str = "حذف Fruitcraft PC";
pub const BRAND_FOOT: &str = "Fruitcraft PC";

pub const STEPS: [&str; 4] = ["خوش‌آمد", "تنظیمات", "نصب", "پایان"];

pub fn tag(version: &str) -> String {
    format!("SETUP · VERSION {version}")
}

pub const WELCOME_TITLE: &str = "نصب فروت‌کرفت";
pub const WELCOME_TEXT: &str =
    "نسخهٔ کامپیوتر فروت‌کرفت با لانچر تازه. نصب فقط برای حساب کاربری خودت انجام می‌شود: بدون نیاز به دسترسی مدیر سیستم و بدون نوشتن چیزی بیرون از پوشه‌های خودت.";
pub const FEATURES: [(&str, &str); 3] = [
    (
        "بازی اصلی، روی صفحهٔ بزرگ",
        "تمام‌صفحه یا پنجرهٔ بزرگ و بی‌حاشیه، با آیکون خود فروت‌کرفت.",
    ),
    (
        "هر پروفایل، یک حساب جدا",
        "کد بازیابی هر حساب را ببین، کپی کن و از آن پشتیبان بگیر.",
    ),
    (
        "روی هر کامپیوتری",
        "اگر کارت گرافیک OpenGL 2.1 نداشته باشد، بازی با گرافیک ایمن اجرا می‌شود.",
    ),
];
pub const FOOTNOTE: &str = "لانچر با مجوز MIT · بازی و طراحی‌ها از TOD Studio";
pub const BTN_INSTALL: &str = "نصب";
pub const BTN_OPTIONS: &str = "تنظیمات";
pub const BTN_BACK: &str = "بازگشت";
pub const BTN_FINISH: &str = "پایان";
pub const BTN_CLOSE: &str = "بستن";
pub const BTN_CHANGE: &str = "تغییر…";
pub const BTN_REMOVE: &str = "حذف";
pub const BTN_CANCEL: &str = "انصراف";

pub const OPTIONS_TITLE: &str = "تنظیمات نصب";
pub const OPTIONS_TEXT: &str = "پوشهٔ نصب و میانبرها را انتخاب کن.";
pub const FOLDER: &str = "پوشهٔ نصب";
pub const DESKTOP: &str = "میانبر روی دسکتاپ";
pub const START_MENU: &str = "میانبر در منوی استارت";
pub fn space_note(mb: u64) -> String {
    format!(
        "فضای لازم: حدود {} مگابایت. اطلاعات بازی و حساب‌ها جدا از این پوشه نگه داشته می‌شوند.",
        persian_digits(mb)
    )
}

pub const INSTALLING_TITLE: &str = "در حال نصب…";
pub const INSTALLING_TEXT: &str = "فایل‌های بازی کپی می‌شوند. چند لحظه صبر کن.";
pub fn percent(p: u32) -> String {
    format!("{}٪", persian_digits((p / 10) as u64))
}

pub const FINISH_TITLE: &str = "نصب تمام شد";
pub fn finish_text(dir: &str) -> String {
    format!("فروت‌کرفت در این پوشه نصب شد:\n{dir}")
}
pub const LAUNCH_NOW: &str = "همین حالا فروت‌کرفت اجرا شود";

pub const ERROR_TITLE: &str = "نصب انجام نشد";
pub const NO_PACKAGE: &str =
    "فایل‌های بازی داخل این برنامهٔ نصب نیستند. فایل fruitcraft-setup.exe را دوباره دانلود کن.";
pub const CLOSE_GAME_FIRST: &str =
    "فروت‌کرفت (لانچر یا بازی) هنوز باز است. اول آن را ببند و دوباره امتحان کن.";
pub const NOT_INSTALLED: &str = "فروت‌کرفت در این پوشه نصب نیست:";

pub const UNINSTALL_TITLE: &str = "حذف فروت‌کرفت";
pub const UNINSTALL_TEXT: &str =
    "فایل‌های برنامه، میانبرها و ورودی «برنامه‌های نصب‌شده» حذف می‌شوند. ذخیره‌های بازی و حساب‌های پروفایل‌ها روی کامپیوتر می‌مانند.";
pub const UNINSTALLING_TITLE: &str = "در حال حذف…";
pub const UNINSTALL_DONE_TITLE: &str = "حذف شد";
pub const UNINSTALL_DONE_TEXT: &str =
    "فروت‌کرفت از این کامپیوتر حذف شد. ذخیره‌های بازی سر جایشان هستند.";
pub const UNINSTALL_FAILED_TITLE: &str = "حذف انجام نشد";

pub fn persian_digits(n: u64) -> String {
    n.to_string()
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from_u32(0x06F0 + d).unwrap_or(c),
            None => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn digits() {
        assert_eq!(super::persian_digits(250), "۲۵۰");
        assert_eq!(super::percent(1000), "۱۰۰٪");
        assert!(super::tag("0.2.2").ends_with("0.2.2"));
    }
}
