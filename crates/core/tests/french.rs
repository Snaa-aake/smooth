//! The language is one setting for the whole program, so this has a process of its own.
use smooth_core::date::{span, Date};
use smooth_core::i18n::{capital, decimal, long_date, month, plural, set, tr, weekday_short, Language};

#[test]
fn speaks_french() {
    set(Language::French);
    assert_eq!((tr("Settings"), tr("not translated")), ("Réglages", "not translated"));
    let f = |n| plural(n, "window", "windows", ["", "", ""], ["fenêtre", "fenêtres"]);
    assert_eq!([f(0), f(1), f(2)], ["0 fenêtre", "1 fenêtre", "2 fenêtres"].map(String::from));
    assert_eq!(long_date(Date::new(2026, 12, 24)), "jeudi 24 décembre");
    assert_eq!(capital(&long_date(Date::new(2027, 1, 1))), "Vendredi 1er janvier");
    assert_eq!((month(8), weekday_short(0)), ("Août", "lun."));
    assert_eq!((span(180_000), decimal("1.5".into())), ("2j 2h".into(), "1,5".into()));
    assert!(smooth_core::search::shortcut("wiki rust").unwrap().1.starts_with("https://fr."));
}
