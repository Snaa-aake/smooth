//! What is in a folder, and in which order it is shown.
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// Seconds in UTC.
    pub changed: i64,
}

/// The place all pinned folders are in.
pub const PINNED: &str = "";

/// Folders first. `recent`: what changed last comes before the rest, otherwise by name.
pub fn sort(v: &mut [Entry], recent: bool) {
    v.sort_by_cached_key(|e| e.name.to_lowercase());
    v.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| if recent { b.changed.cmp(&a.changed) } else { natural(&a.name, &b.name) }));
}
/// `Part 2` before `Part 10`, whatever the case.
fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.as_str(), b.as_str());
    loop {
        let (Some(p), Some(q)) = (x.chars().next(), y.chars().next()) else { return x.len().cmp(&y.len()) };
        if p.is_ascii_digit() && q.is_ascii_digit() {
            let number = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            let ((m, xs), (n, ys)) = (x.split_at(number(x)), y.split_at(number(y)));
            let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
            // Of two numbers without zeros in front the longer one is the larger one.
            match m.len().cmp(&n.len()).then_with(|| m.cmp(n)) {
                Ordering::Equal => (x, y) = (xs, ys),
                o => return o,
            }
        } else if p == q {
            (x, y) = (&x[p.len_utf8()..], &y[q.len_utf8()..]);
        } else {
            return crate::search::fold(p).cmp(&crate::search::fold(q)).then(p.cmp(&q));
        }
    }
}

/// `C:\Films\` is called `Films`, and a disk `D:`.
pub fn name(path: &str) -> &str {
    let p = path.trim_end_matches(['\\', '/']);
    p.rsplit(['\\', '/']).next().filter(|n| !n.is_empty()).unwrap_or(p)
}
/// The folder around it. Around a disk or a computer in the network are the pinned ones.
pub fn above(path: &str) -> String {
    let p = path.trim_end_matches(['\\', '/']);
    match p.rfind('\\') {
        // `\\server\share`
        Some(i) if p.starts_with(r"\\") && p[2..].matches('\\').count() < 2 && i > 0 => PINNED.into(),
        // The root of a disk is `C:\`; without the end it would be wherever a program is on it.
        Some(2) => p[..3].into(),
        Some(i) => p[..i].into(),
        None => PINNED.into(),
    }
}
/// Is it somewhere on this disk? The disk itself is not.
pub fn on_disk(path: &str, letter: char) -> bool {
    let mut c = path.chars();
    c.next().is_some_and(|l| l.eq_ignore_ascii_case(&letter)) && c.next() == Some(':') && !c.as_str().trim_matches(['\\', '/']).is_empty()
}
/// The disk a folder is on.
pub fn disk(path: &str) -> Option<char> {
    let l = path.chars().next().filter(|l| l.is_ascii_alphabetic())?.to_ascii_uppercase();
    on_disk(path, l).then_some(l)
}
/// Shortcuts look like what they lead to.
pub fn label(e: &Entry) -> &str {
    let cut = |end: &str| e.name.len().checked_sub(end.len()).filter(|i| *i > 0 && e.name.is_char_boundary(*i) && e.name[*i..].eq_ignore_ascii_case(end)).map(|i| &e.name[..i]);
    if e.folder {
        return &e.name;
    }
    cut(".lnk").or_else(|| cut(".url")).unwrap_or(&e.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(name: &str, folder: bool, changed: i64) -> Entry {
        Entry { name: name.into(), path: format!(r"C:\{name}"), folder, size: 0, changed }
    }
    #[test]
    fn order() {
        let mut v = vec![e("part 10", false, 5), e("Part 2", false, 9), e("Été", true, 1), e("part 02b", false, 7), e("avril", true, 3), e("zoo", true, 2)];
        let names = |v: &[Entry]| v.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        sort(&mut v, false);
        assert_eq!(names(&v), ["avril", "Été", "zoo", "Part 2", "part 02b", "part 10"]);
        sort(&mut v, true);
        assert_eq!(names(&v), ["avril", "zoo", "Été", "Part 2", "part 02b", "part 10"]);
        assert_eq!(natural("a99999999999999999999999", "a100000000000000000000000"), Ordering::Less);
    }
    #[test]
    fn ways_up() {
        for (p, n, up) in [
            (r"C:\Users\me\Films", "Films", r"C:\Users\me"),
            (r"C:\Films\", "Films", r"C:\"),
            (r"C:\", "C:", ""),
            (r"\\nas\films\2026", "2026", r"\\nas\films"),
            (r"\\nas\films", "films", ""),
            ("", "", ""),
        ] {
            assert_eq!((name(p), above(p).as_str()), (n, up), "{p}");
        }
    }
    #[test]
    fn disks() {
        assert_eq!([r"d:\Films", r"D:\", "D:", r"\\nas\films", "", "é:\\x"].map(disk), [Some('D'), None, None, None, None, None]);
        assert!(on_disk(r"d:\Films", 'D') && !on_disk(r"C:\Films", 'D'));
    }
    #[test]
    fn shortcuts() {
        assert_eq!(["Zool.lnk", "Site.URL", "é.txt", ".lnk"].map(|n| label(&e(n, false, 0)).to_string()), ["Zool", "Site", "é.txt", ".lnk"]);
        assert_eq!(label(&e("x.lnk", true, 0)), "x.lnk");
    }
}
