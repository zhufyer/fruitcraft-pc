//! Every user-visible text of the launcher (Persian, logical order: Windows
//! shapes and orders it with DT_RTLREADING / MB_RTLREADING).

pub const APP: &str = "Fruitcraft";
pub const BRAND: &str = "فروت‌کرفت";

pub const TAB_HOME: &str = "خانه";
pub const TAB_ACCOUNT: &str = "حساب";
pub const TAB_SETTINGS: &str = "تنظیمات";

pub const NEW_PROFILE: &str = "+  پروفایل تازه";
pub const PROFILE_SUB_NEW: &str = "حساب تازه";
pub const PROFILE_SUB_READY: &str = "کد بازیابی دارد";
pub const PROFILE_SUB_PLAYED: &str = "حساب جدا";

pub const PLAY: &str = "بازی";
pub const PLAYING: &str = "در حال اجرا…";
pub const CHECKING: &str = "در حال بررسی…";

pub const HERO_TITLE: &str = "نبرد میوه‌ها، حالا روی کامپیوتر";
pub const HERO_TEXT: &str =
    "همان بازی اصلی فروت‌کرفت، بدون تغییر؛ پنجره‌ای، بدون حاشیه یا تمام‌صفحه و در هر اندازه. هر پروفایل یک حساب جدای بازی است.";
pub const NEWS: [(&str, &str); 3] = [
    (
        "پنجرهٔ بازی به انتخاب تو",
        "پنجره‌ای، بدون حاشیه یا تمام‌صفحه؛ اندازهٔ آماده یا دلخواه و جای پنجره به خاطر سپرده می‌شود. F11 تمام‌صفحه.",
    ),
    (
        "ساختمان‌ها و دستاوردها",
        "ساختمان‌ها، منابع و همهٔ دستاوردهای هر حساب با تصاویر خود بازی؛ حذف امن پروفایل با سطل، کلیک راست یا Delete.",
    ),
    (
        "میز کار دیباگ",
        "کنسول Lua، خود بازی و بازرس؛ درخواست و پاسخ‌های رمزشدهٔ بازی به متن ساده (JSON خوانا) و خام؛ فقط در حالت دیباگ.",
    ),
];

pub const NAME_LABEL: &str = "نام پروفایل";
pub const SAVE_NAME: &str = "ذخیرهٔ نام";
pub const DEVICE_ID: &str = "شناسهٔ دستگاه این حساب";
pub const DEVICE_NONE: &str = "بعد از اولین اجرای بازی ساخته می‌شود.";
pub const SAVE_FOLDER: &str = "پوشهٔ ذخیرهٔ بازی";
pub const SAVE_FOLDER_NONE: &str = "هنوز ساخته نشده.";
pub const COPY: &str = "کپی";
pub const OPEN: &str = "باز کردن";
pub const BACKUP: &str = "پشتیبان‌گیری";
pub const RESTORE: &str = "بازیابی از پشتیبان";
pub const DELETE: &str = "حذف پروفایل";
pub const COPIED: &str = "کپی شد.";
pub const NAME_SAVED: &str = "نام ذخیره شد.";
pub const PENDING_RESTORE: &str = "پشتیبان آماده است و در اجرای بعدی بازی وارد می‌شود.";

pub const SETTINGS_TITLE: &str = "تنظیمات";
pub const SET_SERVER: &str = "سرور بازی";
pub const SET_SERVER_SUB: &str = "خودکار: بر اساس ساعت کامپیوتر و پاسخ سرورها";
pub const SERVER_IRAN: &str = "ایران";
pub const SERVER_AUTO: &str = "خودکار";
pub const SERVER_GLOBAL: &str = "جهانی";
pub const SET_GRAPHICS: &str = "گرافیک";
pub const SET_GRAPHICS_SUB: &str = "ایمن: اجرای نرم‌افزاری برای کارت گرافیک قدیمی";
pub const GRAPHICS_AUTO: &str = "خودکار";
pub const GRAPHICS_SAFE: &str = "ایمن";
pub const SET_WINDOW: &str = "حالت نمایش بازی";
pub const SET_WINDOW_SUB: &str = "پیش‌فرض پنجره‌ای؛ F11 در بازی تمام‌صفحه را روشن و خاموش می‌کند";
pub const WINDOW_FULL: &str = "تمام‌صفحه";
pub const WINDOW_WINDOWED: &str = "پنجره‌ای";
pub const WINDOW_BORDERLESS: &str = "پنجره بدون حاشیه";
pub const SET_SCALE: &str = "اندازهٔ پنجرهٔ بازی";
pub const SET_SCALE_SUB: &str = "اندازهٔ داخل پنجره؛ اگر جا نشود بزرگ‌ترین اندازه‌ای که جا می‌شود";
pub const RES_CUSTOM: &str = "دلخواه";
pub const SET_CUSTOM: &str = "اندازهٔ دلخواه (عرض × ارتفاع)";
pub const SET_CUSTOM_SUB: &str = "حداکثر به اندازهٔ صفحه؛ تصویر ۱۶:۹ با حاشیه";
pub const APPLY: &str = "اعمال";
pub const SIZE_SAVED: &str = "اندازهٔ پنجره ذخیره شد.";
pub const SIZE_BAD: &str = "اندازه را مثل 1440x810 بنویس.";
pub const SET_REMEMBER: &str = "اندازه و جای پنجره را به خاطر بسپار";
pub const SET_REMEMBER_SUB: &str =
    "اندازهٔ پنجره را با کشیدن لبه‌ها عوض کن؛ دفعهٔ بعد همان‌جا باز می‌شود";
pub const DISP_NOTE: &str =
    "F11 در بازی: تمام‌صفحه ↔ حالت انتخاب‌شده. در حالت پنجره‌ای پنجره را می‌شود جابه‌جا و بزرگ و کوچک کرد؛ تصویر بازی ۱۶:۹ می‌ماند.";
pub const SET_DISPLAY: &str = "نمایش";

pub fn resolution(w: u32, h: u32) -> String {
    format!("{w}×{h}")
}
pub const OPEN_LOGS: &str = "پوشهٔ لاگ‌ها";

pub fn about(version: &str) -> String {
    format!(
        "Fruitcraft PC نسخهٔ {} · پورت غیررسمی برای کامپیوتر؛ بازی، طراحی و سرورها متعلق به TOD Studio",
        persian_number(version)
    )
}

pub fn summary(server: &str, graphics: &str, window: &str) -> String {
    format!("سرور {server}  ·  گرافیک {graphics}  ·  {window}")
}

pub const STATUS_READY: &str = "آماده";
pub const STATUS_PROBING: &str = "در حال بررسی اتصال به سرور…";
pub const STATUS_STARTING: &str = "بازی در حال اجراست…";
pub const STATUS_SOFTWARE_GL: &str =
    "کارت گرافیک این کامپیوتر OpenGL 2.1 ندارد؛ بازی با گرافیک ایمن اجرا می‌شود…";
pub const STATUS_ENDED: &str = "بازی بسته شد.";

pub const BTN_OK: &str = "باشه";
pub const BTN_CANCEL: &str = "انصراف";
pub const BTN_RUN_ANYWAY: &str = "اجرا";
pub const BTN_BACK: &str = "بازگشت";
pub const BTN_DELETE: &str = "حذف";
pub const BTN_RESTORE: &str = "بازیابی";

pub fn profile_title(n: usize) -> String {
    format!("پروفایل {}", persian_digits(n))
}

pub fn persian_digits(n: usize) -> String {
    persian_number(&n.to_string())
}

/// ASCII digits to Persian digits, '.' to the Persian decimal separator.
pub fn persian_number(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '.' => '٫',
            c => match c.to_digit(10) {
                Some(d) => char::from_u32(0x06F0 + d).unwrap_or(c),
                None => c,
            },
        })
        .collect()
}

pub fn profile_count(n: usize) -> String {
    format!("{} پروفایل", persian_digits(n))
}

pub fn server_unreachable(host: &str) -> String {
    format!(
        "سرور بازی ({host}) جواب نداد.\n\n\
         بدون اتصال به سرور، بازی در صفحهٔ بارگذاری می‌ماند.\n\
         اینترنت را بررسی کن؛ اگر در ایران هستی «ایران» و اگر خارج از ایران یا با فیلترشکن هستی «جهانی» را انتخاب کن.\n\n\
         باز هم اجرا شود؟"
    )
}

pub const ALL_PROFILES_EXIST: &str = "پروفایل تازه ساخته نشد.";

pub fn confirm_restore(name: &str, key: Option<&str>) -> String {
    let key = key
        .map(|k| format!("\nکد بازیابی: {k}"))
        .unwrap_or_default();
    format!(
        "یک پروفایل تازه با نام «{name}» از این پشتیبان ساخته شود؟{key}\n\n\
         حساب در اولین اجرای بازی با این پروفایل برمی‌گردد."
    )
}

pub fn backup_saved(path: &str) -> String {
    format!("پشتیبان ذخیره شد:\n{path}\n\nاین فایل حساب بازی توست؛ آن را با کسی به اشتراک نگذار.")
}

pub const BACKUP_NOTHING: &str =
    "این پروفایل هنوز اطلاعاتی برای پشتیبان‌گیری ندارد. یک بار بازی را با آن اجرا کن.";

pub fn backup_failed(err: &str) -> String {
    format!("پشتیبان‌گیری انجام نشد:\n{err}")
}

pub fn restore_failed(err: &str) -> String {
    format!("این فایل پشتیبان خوانده نشد:\n{err}")
}

pub const BACKUP_FILTER_NAME: &str = "پشتیبان فروت‌کرفت (*.fcbackup)";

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
    format!("موتور بازی اجرا نشد:\n{err}\n\nبازی را دوباره نصب کن.")
}

pub fn install_broken(detail: &str) -> String {
    format!(
        "فایل‌های بازی کامل نیستند:\n{detail}\n\n\
         بازی را دوباره نصب کن، یا فایل zip را در یک پوشهٔ خالی استخراج کن و Fruitcraft.exe را از همان‌جا اجرا کن."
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

// ------------------------------------------------------------------ 0.2.2 brand / account card / debug / info

/// Latin display words of the brand style (bold condensed, upper case).
pub const TAG_PLAY: &str = "PLAY";
pub const TAG_PROFILES: &str = "PROFILES";
pub const TAG_HOME: &str = "FRUITCRAFT PC";
pub const TAG_NEWS: &str = "WHAT'S NEW";
pub const TAG_SETTINGS: &str = "SETTINGS";
pub const TAG_ABOUT: &str = "ABOUT";
pub const TAG_PUBLISHER: &str = "PUBLISHER";
pub const TAG_DEVELOPER: &str = "DEVELOPER";
pub const TAG_LEVEL: &str = "LVL";
pub const TAB_INFO: &str = "درباره";

pub const SUB_HEROES: &str = "قهرمان‌ها";
pub const SUB_CARDS: &str = "کارت‌ها";
pub const SUB_MANAGE: &str = "مدیریت";
pub const SUB_BUILDINGS: &str = "ساختمان‌ها";
pub const SUB_ACHIEVEMENTS: &str = "دستاوردها";
pub const EMPTY_BUILDINGS: &str = "هنوز ساختمان یا منبعی از این حساب دیده نشده.";
pub const EMPTY_ACHIEVEMENTS: &str = "فهرست دستاوردها بعد از اولین اجرای بازی دیده می‌شود.";
pub const ACH_UNLOCKED: &str = "باز شده";
pub const ACH_LOCKED: &str = "قفل";
pub const TRIBE: &str = "قبیله";

/// Persian name of a building by its snapshot key.
pub fn building_name(key: &str) -> &'static str {
    match key {
        "gold" => "معدن طلا",
        "bank" => "بانک",
        "mainhall" => "تالار قبیله",
        "defense" => "ساختمان دفاع",
        "offense" => "ساختمان حمله",
        "cooldown" => "استراحتگاه",
        _ => "ساختمان",
    }
}

pub fn building_line(
    level: Option<i64>,
    max: Option<i64>,
    cards: Option<i64>,
    tribe: bool,
) -> String {
    let mut parts = Vec::new();
    if tribe {
        parts.push(TRIBE.to_string());
    }
    match (level, max) {
        (Some(l), Some(m)) if m > 0 => parts.push(format!(
            "سطح {} از {}",
            persian_number(&l.to_string()),
            persian_number(&m.to_string())
        )),
        (Some(l), _) => parts.push(format!("سطح {}", persian_number(&l.to_string()))),
        _ => {}
    }
    if let Some(c) = cards.filter(|c| *c > 0) {
        parts.push(format!("{} کارت", persian_number(&c.to_string())));
    }
    parts.join("  ·  ")
}

/// Resource tiles: label by key.
pub fn resource_name(key: &str) -> &'static str {
    match key {
        "gold" => "سکه",
        "nectar" => "نکتار",
        "xp" => "تجربه",
        "level" => "سطح",
        "power" => "قدرت",
        "league" => "لیگ",
        "rank" => "رتبه",
        "won" => "پیروزی‌ها",
        "lost" => "شکست‌ها",
        "tribe" => "قبیله",
        _ => "",
    }
}
/// A name the launcher gave ("پروفایل ۳" / "پروفایل 3"), not one the player typed.
pub fn is_default_profile_name(name: &str) -> bool {
    let Some(rest) = name.trim().strip_prefix("پروفایل") else {
        return false;
    };
    let rest = rest.trim();
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_digit() || ('۰'..='۹').contains(&c))
}

/// "۳ از ۱۲"
pub fn of_count(a: i64, b: i64) -> String {
    format!(
        "{} از {}",
        persian_number(&a.to_string()),
        persian_number(&b.to_string())
    )
}

pub fn buildings_count(n: usize) -> String {
    format!("{} ساختمان", persian_digits(n))
}

pub fn achievement_fallback(id: i64) -> String {
    format!("دستاورد #{}", persian_number(&id.to_string()))
}

pub fn league_value(id: i64) -> String {
    format!("لیگ {}", persian_number(&id.to_string()))
}

/// Persian "1280×720" for the size box (plain text the box parses back).
pub fn resolution_fa(w: u32, h: u32) -> String {
    persian_number(&resolution(w, h))
}

/// The same for drawn labels: kept left-to-right (width first) inside
/// right-to-left text.
pub fn resolution_label(w: u32, h: u32) -> String {
    format!("\u{202A}{}\u{202C}", resolution_fa(w, h))
}

pub const SET_GENERAL: &str = "عمومی";
pub const SET_DEBUG: &str = "دیباگ";
// profile delete / context menu
pub const MENU_RENAME: &str = "تغییر نام";
pub const MENU_BACKUP: &str = "پشتیبان‌گیری";
pub const MENU_DELETE: &str = "حذف پروفایل";
pub const TAG_DELETE: &str = "DELETE";
pub const DEL_WIPE: &str = "حذف اطلاعات ذخیره‌شده این پروفایل هم";
pub const DEL_WIPE_SUB: &str = "پوشهٔ ذخیرهٔ بازی هم پاک شود (برگشت‌ناپذیر)";
pub const DEL_BACKUP_FIRST: &str = "اول پشتیبان بگیر";
pub const DEL_LAST: &str = "این آخرین پروفایل است؛ بعد از حذف، یک «پروفایل ۱» تازه ساخته می‌شود.";
pub const DEL_KEEP_NOTE: &str =
    "اطلاعات ذخیره‌شده روی کامپیوتر می‌ماند؛ با پشتیبان یا کد بازیابی می‌شود حساب را برگرداند.";
pub const DEL_WIPE_NOTE: &str =
    "پوشهٔ ذخیرهٔ این پروفایل هم پاک می‌شود. بدون پشتیبان یا کد بازیابی، این حساب برنمی‌گردد.";

pub fn delete_title(name: &str) -> String {
    format!("«{name}» حذف شود؟")
}

pub fn delete_text(name: &str, has_code: bool) -> String {
    let code = if has_code {
        "کد بازیابی این حساب را در کارت حساب داری؛ اگر لازم است آن را جایی نگه دار."
    } else {
        "این حساب هنوز کد بازیابی ندارد."
    };
    format!("پروفایل «{name}» از فهرست لانچر برداشته می‌شود. {code}")
}

pub fn deleted(name: &str) -> String {
    format!("پروفایل «{name}» حذف شد.")
}

pub const PLAYER_NO_NAME: &str = "هنوز بی‌نام";
pub const NAME_TEMPORARY: &str = "نام موقت";
pub const PLAYER_NEVER_SYNCED: &str = "این پروفایل هنوز بازی نشده";
pub const SYNC_NEVER: &str = "بعد از اولین اجرای بازی، اطلاعات حساب اینجا دیده می‌شود.";
pub const CODE_LABEL: &str = "کد بازیابی حساب";
pub const CODE_NONE: &str = "هنوز ساخته نشده";
pub const ACHIEVEMENTS: &str = "دستاوردها";
pub const EMPTY_HEROES: &str = "هنوز قهرمانی در این حساب دیده نشده.";
pub const EMPTY_CARDS: &str = "هنوز کارتی در این حساب دیده نشده.";
pub const EMPTY_NOT_SYNCED: &str =
    "اطلاعات این حساب هنوز از بازی خوانده نشده؛ یک بار با این پروفایل بازی کن تا قهرمان‌ها و کارت‌ها اینجا بیایند.";
pub const ACTIVE_HERO: &str = "فعال";

pub fn synced(text: &str) -> String {
    // "2026-12-24 17:29:24" -> minutes are enough on the card
    let short: String = text.chars().take(16).collect();
    format!("همگام با بازی: {}", persian_number(&short))
}

pub fn level_value(level: Option<i64>) -> String {
    match level {
        Some(l) => format!("{} {}", TAG_LEVEL, l),
        None => format!("{} —", TAG_LEVEL),
    }
}

pub fn player_stats(gold: Option<i64>, nectar: Option<i64>, xp: Option<i64>) -> String {
    let n = |v: Option<i64>| {
        v.map(|v| persian_number(&v.to_string()))
            .unwrap_or_else(|| "—".into())
    };
    format!("سکه {} · نکتار {} · تجربه {}", n(gold), n(nectar), n(xp))
}

pub fn achievements(unlocked: i64, total: i64) -> String {
    if total <= 0 {
        return format!("{}: —", ACHIEVEMENTS);
    }
    format!(
        "{}: {} از {}",
        ACHIEVEMENTS,
        persian_number(&unlocked.to_string()),
        persian_number(&total.to_string())
    )
}

pub fn owned_count(kinds: usize, total: i64) -> String {
    format!(
        "{} نوع  ·  {} عدد",
        persian_digits(kinds),
        persian_number(&total.to_string())
    )
}

pub fn card_line(count: i64, power: Option<i64>) -> String {
    let mut s = format!("×{}", persian_number(&count.to_string()));
    if let Some(p) = power {
        s.push_str(&format!("  ·  قدرت {}", persian_number(&p.to_string())));
    }
    s
}

pub fn unknown_card(id: i64) -> String {
    format!("کارت #{}", persian_number(&id.to_string()))
}

// debug settings page
pub const DEBUG_MASTER: &str = "حالت دیباگ";
pub const DEBUG_MASTER_SUB: &str = "پیش‌فرض خاموش. از اجرای بعدی بازی اعمال می‌شود؛ همین گزینه‌ها در فایل debug.config کنار لانچر هستند.";
pub const DEBUG_VERBOSE: &str = "میزان جزئیات متن درخواست و پاسخ";
pub const DEBUG_OPEN_CONSOLE: &str = "باز کردن لاگ دیباگ";
pub const DEBUG_EDIT_FILE: &str = "ویرایش debug.config";
pub const DEBUG_NOTE: &str = "توکن‌ها، رمزها، کد بازیابی و شناسهٔ دستگاه در لاگ‌ها پوشانده می‌شوند (***). لاگ دیباگ در پوشهٔ لاگ‌ها: fruitcraft-debug.log";

/// Label and short description of each `debugcfg::TOGGLES` entry.
pub const DEBUG_TOGGLES: [(&str, &str); 9] = [
    ("میز کار دیباگ", "کنسول Lua، بازی و بازرس در یک پنجره"),
    ("لاگ شبکه", "درخواست‌ها و وضعیت پاسخ‌ها"),
    ("متن درخواست/پاسخ", "متن کامل، به اندازهٔ جزئیات"),
    ("تغییر مقدارها", "سکه، سطح، تجربه، کارت‌ها…"),
    ("تغییر صحنه‌ها", "صحنه‌ها و پنجره‌های روی صحنه"),
    ("خطاها", "خطاهای اجرا با جزئیات"),
    ("خروجی print بازی", "پیام‌های خود بازی (زیاد)"),
    ("ذخیره در فایل", "نگه‌داشتن لاگ بعد از بستن بازی"),
    ("پوشاندن اطلاعات حساس", "توکن، رمز، کد بازیابی، شناسه"),
];

pub const VERBOSE_LEVELS: [&str; 4] = ["۲۰۰", "۱۰۰۰", "۸۰۰۰", "کامل"];

// info page
pub const INFO_TITLE: &str = "درباره";
pub const INFO_PUBLISHER: &str = "ناشر";
pub const INFO_DEVELOPER: &str = "توسعه‌دهنده";
pub const INFO_PUBLISHER_NOTE: &str = "انتشار نسخهٔ کامپیوتر";
pub const INFO_DEVELOPER_NOTE: &str = "لانچر، نصب‌کننده و پورت";
pub const INFO_VERSIONS: &str = "نسخه‌ها";

pub fn info_lines(
    launcher: &str,
    profiles: usize,
    install: &str,
    data: &str,
) -> Vec<(String, String)> {
    vec![
        ("لانچر Fruitcraft PC".into(), launcher.into()),
        (
            "بازی اصلی (بدون تغییر)".into(),
            "Fruitcraft · TOD Studio · APK v1.10.10760".into(),
        ),
        (
            "موتور".into(),
            "Solar2D (Corona Shell) · OpenGL 2.1 / Mesa llvmpipe".into(),
        ),
        ("پروفایل‌ها".into(), persian_digits(profiles)),
        ("پوشهٔ نصب".into(), install.into()),
        ("پوشهٔ تنظیمات و پروفایل‌ها".into(), data.into()),
    ]
}

pub const INFO_FOOT: &str =
    "پورت غیررسمی برای کامپیوتر؛ بازی، طراحی و سرورها متعلق به TOD Studio است.";

// debug console window
pub const CONSOLE_TITLE: &str = "Fruitcraft · Debug Console";
pub const CONSOLE_PAUSE: &str = "توقف";
pub const CONSOLE_RESUME: &str = "ادامه";
pub const CONSOLE_CLEAR: &str = "پاک کردن";
pub const CONSOLE_COPY: &str = "کپی";
pub const CONSOLE_SAVE: &str = "ذخیره…";
pub const CONSOLE_FILTER_HINT: &str = "جستجو / فیلتر";
pub const CONSOLE_WAITING: &str =
    "در انتظار رویدادهای بازی… (حالت دیباگ باید روشن باشد و بازی اجرا شود)";

// ------------------------------------------------------------------ auto-update (0.2.2)

pub const TAG_UPDATE: &str = "UPDATE";
pub const SET_UPDATE: &str = "بررسی خودکار به‌روزرسانی";
pub const SET_UPDATE_SUB: &str = "هر بار که لانچر باز می‌شود نسخهٔ تازه را بررسی می‌کند";
pub const CHECK_UPDATE: &str = "بررسی به‌روزرسانی";
pub const UPDATE_CHECKING: &str = "در حال بررسی نسخهٔ تازه…";
pub const UPDATE_NOW: &str = "به‌روزرسانی";
pub const UPDATE_RETRY: &str = "تلاش دوباره";
pub const UPDATE_LATER: &str = "بعداً";
pub const UPDATE_CANCEL: &str = "لغو";
pub const UPDATE_NOTES: &str = "تازه‌های این نسخه";
pub const UPDATE_NO_NOTES: &str = "یادداشتی برای این نسخه منتشر نشده است.";
pub const UPDATE_INSTALL_NOTE: &str =
    "لانچر بسته می‌شود، نسخهٔ تازه در همین پوشه نصب می‌شود و دوباره باز می‌شود. پروفایل‌ها، ذخیره‌ها و debug.config دست نمی‌خورند.";
pub const UPDATE_PORTABLE_NOTE: &str =
    "این نسخهٔ قابل‌حمل است: فایل zip تازه دانلود و بررسی می‌شود و پوشه‌اش باز می‌شود.";
pub const UPDATE_INSTALLING: &str = "فایل سالم است؛ نصب نسخهٔ تازه…";

pub fn update_title(version: &str) -> String {
    format!("نسخهٔ {version} آماده است")
}

pub fn update_sub(current: &str, channel: &str, published: &str) -> String {
    let mut s = format!("نسخهٔ فعلی {current}");
    if !channel.is_empty() {
        s.push_str(&format!("  ·  {channel}"));
    }
    if !published.is_empty() {
        s.push_str(&format!(
            "  ·  {}",
            published.chars().take(10).collect::<String>()
        ));
    }
    s
}

pub fn update_progress(done: u64, total: u64, mirror: usize) -> String {
    let mb = |b: u64| format!("{:.1}", b as f64 / 1_048_576.0);
    let src = if mirror == 0 {
        "سایت"
    } else {
        "گیت‌هاب"
    };
    format!("دانلود از {src}: {} از {} مگابایت", mb(done), mb(total))
}

pub fn update_failed(err: &str) -> String {
    let why = if err.contains("SHA-256") {
        "فایل دانلودشده با امضای SHA-256 این نسخه یکی نیست و اجرا نشد."
    } else if err.contains("no answer") || err.contains("cannot connect") || err.contains("HTTP") {
        "سرور دانلود (سایت و گیت‌هاب) پاسخ نداد. اینترنت را بررسی کن و دوباره تلاش کن."
    } else if err.contains("interrupted") || err.contains("got ") || err.contains("size") {
        "دانلود نیمه‌کاره ماند. دوباره تلاش کن."
    } else {
        err
    };
    format!("به‌روزرسانی انجام نشد: {why}")
}

pub fn update_up_to_date(version: &str) -> String {
    format!("نسخهٔ {version} تازه‌ترین نسخه است.")
}

pub fn update_available_status(version: &str) -> String {
    format!("نسخهٔ {version} آماده است: درباره ← بررسی به‌روزرسانی")
}

pub fn update_check_failed(err: &str) -> String {
    format!("بررسی به‌روزرسانی ممکن نشد ({err})")
}

pub fn update_zip_ready(path: &str) -> String {
    format!("نسخهٔ تازه دانلود و بررسی شد:\n{path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits() {
        assert_eq!(persian_digits(1234), "۱۲۳۴");
        assert_eq!(profile_title(3), "پروفایل ۳");
        assert_eq!(persian_number("0.2.2"), "۰٫۲٫۲");
        assert!(about("0.2.2").contains("۰٫۲٫۲"));
        assert!(is_default_profile_name("پروفایل ۱") && is_default_profile_name("پروفایل 12"));
        assert!(is_default_profile_name(&profile_title(37)));
        assert!(!is_default_profile_name("پروفایل") && !is_default_profile_name("Ali"));
        assert!(!is_default_profile_name("پروفایل اصلی"));
        assert_eq!(resolution_fa(1280, 720), "۱۲۸۰×۷۲۰");
        assert!(resolution_label(1280, 720).starts_with('\u{202A}'));
        assert_eq!(
            crate::settings::parse_size(&resolution_fa(1366, 768)),
            Some((1366, 768))
        );
        assert_eq!(of_count(3, 12), "۳ از ۱۲");
    }
}
