//! The language is one setting for the whole program, so this has a process of its own.
use smooth_core::date::Date;
use smooth_core::i18n::{capital, long_date, month, plural, set_language, span, tr, weekday_short};
use smooth_core::quickadd;

#[test]
fn speaks_french() {
    set_language("fr");
    assert_eq!((tr("Settings"), tr("not translated")), ("Réglages", "not translated"));
    let f = |n| plural(n, "window", "windows");
    assert_eq!([f(0), f(1), f(2)], ["0 fenêtre", "1 fenêtre", "2 fenêtres"].map(String::from));
    assert_eq!(long_date(Date::new(2026, 12, 24)), "jeudi 24 décembre");
    assert_eq!(capital(&long_date(Date::new(2027, 1, 1))), "Vendredi 1er janvier");
    assert_eq!((month(8), weekday_short(0)), ("Août", "lun."));
    assert_eq!(span(180_000), "2j 2h");
    assert!(smooth_core::search::shortcut("wiki rust").unwrap().1.starts_with("https://fr."));
    let today = Date::new(2026, 12, 24);
    let p = |s: &str| quickadd::parse(s, today, today).map(|e| (e.title, e.day, e.minutes));
    assert_eq!(p("Dentiste demain à 15h30"), Some(("Dentiste".into(), today.add(1), Some(930))));
    assert_eq!(p("Dentiste le vendredi à 15 h 30"), Some(("Dentiste".into(), today.add(1), Some(930))));
    assert_eq!(p("Foot samedi prochain 9h"), Some(("Foot".into(), today.add(2), Some(540))));
    assert_eq!(p("Repas dimanche à midi"), Some(("Repas".into(), today.add(3), Some(720))));
    assert_eq!(p("Voir le midi libre").map(|e| e.2), p("Voir le parc libre").map(|e| e.2));
    assert_eq!([quickadd::duration("1h30"), quickadd::duration("1h 30m"), quickadd::timer("minuteur 10 min")], [Some(5400), Some(5400), Some(600)]);
}
