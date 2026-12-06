use std::{
    borrow::Cow,
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
};

pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("tr", "Türkçe"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("cs", "Čeština"),
    ("ro", "Română"),
    ("sv", "Svenska"),
    ("da", "Dansk"),
    ("nb", "Norsk"),
    ("fi", "Suomi"),
    ("el", "Ελληνικά"),
    ("hu", "Magyar"),
    ("bg", "Български"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ar", "العربية"),
];

static SELECTED: AtomicUsize = AtomicUsize::new(1);
type Catalog = HashMap<&'static str, Cow<'static, str>>;
static CATALOGS: OnceLock<HashMap<&'static str, Catalog>> = OnceLock::new();

pub fn current() -> usize {
    SELECTED.load(Ordering::Relaxed)
}

pub fn code() -> &'static str {
    LANGUAGES[current()].0
}

pub fn language_name((id, name): (&'static str, &'static str)) -> &'static str {
    static ARABIC_NAME: OnceLock<String> = OnceLock::new();
    if id == "ar" {
        ARABIC_NAME.get_or_init(|| shaped_arabic(name))
    } else {
        name
    }
}

pub fn init() {
    if let Some(selected) = settings_path().and_then(|path| std::fs::read_to_string(path).ok()) {
        if let Some(i) = LANGUAGES.iter().position(|(id, _)| *id == selected.trim()) {
            SELECTED.store(i, Ordering::Relaxed);
        }
    }
}

pub fn change(index: usize) -> std::io::Result<()> {
    SELECTED.store(index, Ordering::Relaxed);
    let path =
        settings_path().ok_or_else(|| std::io::Error::other("settings directory unavailable"))?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, code())?;
    std::fs::rename(tmp, path)
}

pub fn tr(key: &'static str) -> &'static str {
    let code = code();
    if code == "en" {
        return key;
    }
    CATALOGS
        .get_or_init(load)
        .get(code)
        .and_then(|catalogue| catalogue.get(key))
        .map_or(key, |value| value.as_ref())
}

fn load() -> HashMap<&'static str, Catalog> {
    let mut locales = HashMap::<_, Catalog>::new();
    for file in [
        include_str!("locales.tsv"),
        include_str!("locales_extra.tsv"),
    ] {
        let mut lines = file.lines();
        let languages: Vec<_> = lines.next().unwrap().split('|').skip(1).collect();
        for line in lines {
            let Some((key, translations)) = line.split_once('|') else {
                continue;
            };
            for (&code, value) in languages.iter().zip(translations.split('|')) {
                if value.is_empty() {
                    continue;
                }
                let value = if code == "ar" {
                    Cow::Owned(shaped_arabic(value))
                } else {
                    Cow::Borrowed(value)
                };
                locales.entry(code).or_default().insert(key, value);
            }
        }
    }
    locales
}

fn shaped_arabic(text: &str) -> String {
    let shaped = arabic::reshape(text, arabic::Direction::Logical);
    let bidi = unicode_bidi::BidiInfo::new(&shaped, Some(unicode_bidi::Level::rtl()));
    bidi.paragraphs
        .iter()
        .map(|p| bidi.reorder_line(p, p.range.clone()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("ViceForge Studio").join("language.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_locale_has_the_core_shell_labels() {
        let map = load();
        for &(lang, _) in &LANGUAGES[1..] {
            for key in [
                "Settings",
                "Explorer",
                "Language",
                "File name",
                "Preview",
                "Discover UI assets",
            ] {
                assert!(map[lang].contains_key(key), "{lang}: {key}");
            }
        }
        assert_eq!(shaped_arabic("لغة"), "ﺔﻐﻟ");
    }
}
