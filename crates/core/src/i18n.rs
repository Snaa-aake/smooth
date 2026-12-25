//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    English,
    French,
}
use Language::*;

static LANGUAGE: AtomicU8 = AtomicU8::new(English as u8);

pub fn set(l: Language) {
    LANGUAGE.store(l as u8, Ordering::Relaxed);
}
pub fn language() -> Language {
    [English, French][LANGUAGE.load(Ordering::Relaxed) as usize]
}

impl Language {
    /// From a name such as `fr-FR`. `None` for a language there are no texts in.
    pub fn of(locale: &str) -> Option<Language> {
        match locale.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(English),
            "fr" => Some(French),
            _ => None,
        }
    }
    /// The two letters other services know it by.
    pub fn code(self) -> &'static str {
        match self {
            English => "en",
            French => "fr",
        }
    }
}
/// `1.5`, or `1,5` where numbers are written that way.
pub fn decimal(s: String) -> String {
    if language() == English {
        s
    } else {
        s.replace('.', ",")
    }
}

type Table = HashMap<&'static str, &'static str>;
fn table(l: Language) -> Option<&'static Table> {
    static FR: OnceLock<Table> = OnceLock::new();
    let read = |t: &'static str| t.lines().filter_map(|l| l.split_once(" = ")).collect();
    match l {
        English => None,
        French => Some(FR.get_or_init(|| read(include_str!("fr.txt")))),
    }
}

pub fn tr(en: &'static str) -> &'static str {
    table(language()).and_then(|t| t.get(en).copied()).unwrap_or(en)
}
/// Is there a text for it in every language?
pub fn known(en: &str) -> bool {
    [French].into_iter().filter_map(table).all(|t| t.contains_key(en))
}

/// `n` of something, with the French forms after the English ones:
/// `plural(5, "app", "apps", ["appli", "applis"])`.
pub fn plural(n: u64, one: &str, many: &str, fr: [&str; 2]) -> String {
    let word = match language() {
        // Nothing is still one of it.
        French => fr[(n > 1) as usize],
        English if n == 1 => one,
        English => many,
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS_FR_NOM: [&str; 12] = ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const SHORT_FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        English => DAYS[w % 7],
        French => DAYS_FR[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        English => &DAYS[w % 7][..3],
        French => SHORT_FR[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match language() {
        English => MONTHS[i],
        French => MONTHS_FR_NOM[i],
    }
}
/// French names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `jeudi 24 décembre`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let day = weekday(d.weekday());
    match language() {
        English => format!("{day}, {} {}", MONTHS[i], d.d),
        French => format!("{day} {}{} {}", d.d, if d.d == 1 { "er" } else { "" }, MONTHS_FR[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts_are_whole() {
        for l in include_str!("fr.txt").lines() {
            let (en, fr) = l.split_once(" = ").expect(l);
            assert!(!fr.trim().is_empty() && en.matches("{}").count() == fr.matches("{}").count(), "{l}");
        }
        assert_eq!(["fr-FR", "fr_CA", "en-GB", "pl-PL", ""].map(Language::of), [Some(French), Some(French), Some(English), None, None]);
    }
    #[test]
    fn plurals_and_dates() {
        let f = |n| plural(n, "file", "files", ["", ""]);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
