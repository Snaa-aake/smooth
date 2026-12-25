//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    English,
    Polish,
    French,
}
use Language::*;

static LANGUAGE: AtomicU8 = AtomicU8::new(English as u8);

pub fn set(l: Language) {
    LANGUAGE.store(l as u8, Ordering::Relaxed);
}
pub fn language() -> Language {
    [English, Polish, French][LANGUAGE.load(Ordering::Relaxed) as usize]
}

impl Language {
    /// From a name such as `fr-FR`. `None` for a language there are no texts in.
    pub fn of(locale: &str) -> Option<Language> {
        match locale.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(English),
            "pl" => Some(Polish),
            "fr" => Some(French),
            _ => None,
        }
    }
    /// The two letters other services know it by.
    pub fn code(self) -> &'static str {
        match self {
            English => "en",
            Polish => "pl",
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
    static PL: OnceLock<Table> = OnceLock::new();
    static FR: OnceLock<Table> = OnceLock::new();
    let read = |t: &'static str| t.lines().filter_map(|l| l.split_once(" = ")).collect();
    match l {
        English => None,
        Polish => Some(PL.get_or_init(|| read(include_str!("pl.txt")))),
        French => Some(FR.get_or_init(|| read(include_str!("fr.txt")))),
    }
}

pub fn tr(en: &'static str) -> &'static str {
    table(language()).and_then(|t| t.get(en).copied()).unwrap_or(en)
}
/// Is there a text for it in every language?
pub fn known(en: &str) -> bool {
    [Polish, French].into_iter().filter_map(table).all(|t| t.contains_key(en))
}

/// `n` of something, with the plural forms of Polish and French:
/// `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"], ["appli", "applis"])`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], fr: [&str; 2]) -> String {
    let word = match language() {
        Polish => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        // Nothing is still one of it.
        French => fr[(n > 1) as usize],
        English if n == 1 => one,
        English => many,
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS_FR_NOM: [&str; 12] = ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const SHORT_FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        English => DAYS[w % 7],
        Polish => DAYS_PL[w % 7],
        French => DAYS_FR[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        English => &DAYS[w % 7][..3],
        Polish => SHORT_PL[w % 7],
        French => SHORT_FR[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match language() {
        English => MONTHS[i],
        Polish => MONTHS_PL_NOM[i],
        French => MONTHS_FR_NOM[i],
    }
}
/// Polish and French names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `jeudi 24 décembre`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let day = weekday(d.weekday());
    match language() {
        English => format!("{day}, {} {}", MONTHS[i], d.d),
        Polish => format!("{day}, {} {}", d.d, MONTHS_PL[i]),
        French => format!("{day} {}{} {}", d.d, if d.d == 1 { "er" } else { "" }, MONTHS_FR[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_have_the_same_texts() {
        let keys = |t: &'static str| t.lines().map(|l| l.split_once(" = ").expect(l).0).collect::<Vec<_>>();
        assert_eq!(keys(include_str!("pl.txt")), keys(include_str!("fr.txt")));
        for l in include_str!("fr.txt").lines() {
            let (en, fr) = l.split_once(" = ").unwrap();
            assert!(!fr.trim().is_empty() && en.matches("{}").count() == fr.matches("{}").count(), "{l}");
        }
        assert_eq!(["fr-FR", "fr_CA", "PL", "en-GB", "de-DE", ""].map(Language::of), [Some(French), Some(French), Some(Polish), Some(English), None, None]);
    }
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, ["", ""]);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set(Polish);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set(English);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
