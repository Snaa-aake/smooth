//! Finding files through the index Windows already keeps. Nothing is indexed here.
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}

/// The folders every user has, wherever they were moved to, with their names in English. Asked for once.
pub fn usual() -> &'static [(String, &'static str)] {
    use windows::Win32::UI::Shell::*;
    static ALL: std::sync::OnceLock<Vec<(String, &'static str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        [
            (&FOLDERID_Downloads, "Downloads"),
            (&FOLDERID_Desktop, "Desktop"),
            (&FOLDERID_Documents, "Documents"),
            (&FOLDERID_Pictures, "Pictures"),
            (&FOLDERID_Videos, "Videos"),
            (&FOLDERID_Music, "Music"),
        ]
        .into_iter()
        .filter_map(|(id, name)| Some((crate::apps::known_dir(id)?.to_string_lossy().into_owned(), name)))
        .collect()
    })
}

/// What is in a folder, without what Windows hides. `None` if it cannot be read. May take long on a disk that sleeps.
pub fn list(dir: &str) -> Option<Vec<smooth_core::folders::Entry>> {
    use std::os::windows::fs::MetadataExt;
    use std::time::UNIX_EPOCH;
    const HIDDEN_OR_SYSTEM: u32 = 2 | 4;
    let all = std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| {
        let m = e.metadata().ok()?;
        // A link to a folder leads into it, too.
        let folder = m.is_dir() || m.is_symlink() && e.path().is_dir();
        (m.file_attributes() & HIDDEN_OR_SYSTEM == 0).then(|| smooth_core::folders::Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            path: e.path().to_string_lossy().into_owned(),
            folder,
            size: m.len(),
            changed: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64),
        })
    });
    Some(all.collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn lists_what_can_be_seen() {
        let dir = std::env::temp_dir().join(format!("smooth-list-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inside")).unwrap();
        std::fs::write(dir.join("note.txt"), "abc").unwrap();
        let mut v = super::list(&dir.to_string_lossy()).unwrap();
        smooth_core::folders::sort(&mut v, false);
        assert_eq!(v.iter().map(|e| (e.name.as_str(), e.folder)).collect::<Vec<_>>(), [("inside", true), ("note.txt", false)]);
        assert!(v[1].size == 3 && v[1].changed > 1_700_000_000);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(super::list(&dir.to_string_lossy()).is_none());
    }
}
