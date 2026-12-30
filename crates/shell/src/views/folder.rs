//! A folder, looked into without Explorer.
use super::home::ago;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Island;
use smooth_core::folders::{above, label, Entry, PINNED};
use smooth_core::i18n::tr;
use smooth_core::Rect;

const PAD: f32 = 18.0;
const TOP: f32 = 36.0;
pub const ROW: f32 = 46.0;
/// More would only be scrolled past.
const MOST: usize = 500;

/// How many lines the list has. The last one leads to Explorer when there is more.
fn rows(st: &State) -> usize {
    let n = st.folder.as_ref().and_then(|f| f.1.as_ref()).map_or(0, |v| v.len());
    n.min(MOST) + (n > MOST) as usize
}
/// What the panel shows, once it has been read.
fn here<'a>(st: &'a State, path: &str) -> Option<&'a Option<Vec<Entry>>> {
    st.folder.as_ref().filter(|f| f.0 == path).map(|f| &f.1)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (420.0, (PAD * 2.0 + TOP + 10.0 + rows(st).clamp(4, 10) as f32 * ROW).min(ctx.h - 90.0))
}

/// Around a disk is its own panel, if the bar has the disks.
fn up(st: &State, path: &str) -> What {
    let over = above(path);
    let letter = path.chars().next().filter(|l| over == PINNED && st.cfg.bar.order.contains(&Island::Disk) && st.stats.disks.iter().any(|d| d.letter == *l));
    letter.map_or(What::Folder(over), What::Disk)
}

pub fn draw(ui: &mut Ui, path: &str) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(TOP);
    a.cut_top(10.0);
    if path == PINNED {
        ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), g::ADD, tr("Pin a folder"), Act::ChooseFolder);
        ui.text(tr("Pinned folders"), top, 15.0, 600, c.text);
    } else {
        ui.icon_button(top.cut_left(34.0).center(32.0, 32.0), g::UP, tr("Folder above"), Act::Open(up(st, path)));
        top.cut_left(8.0);
        ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), g::WINDOW, tr("Open in Explorer"), Act::Url(path.into()));
        let on = st.cfg.bar.has_folder(path);
        let (glyph, what) = if on { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
        ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), glyph, what, Act::PinFolder(path.into(), !on));
        let recent = st.cfg.bar.folders_recent;
        let what = if recent { tr("Sort by name") } else { tr("Newest first") };
        ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), if recent { g::CLOCK } else { g::TEXT }, what, Act::SortFolder(!recent));
        top.cut_right(6.0);
        ui.text(&st.folder_name(path), top, 15.0, 600, c.text);
    }
    match here(st, path) {
        None => {}
        Some(None) => ui.empty(a, g::FOLDER, tr("This folder cannot be opened"), tr("It was moved, or its disk is not connected")),
        Some(Some(v)) if v.is_empty() && path == PINNED => ui.empty(a, g::FOLDER, tr("No pinned folders yet"), tr("The plus above adds one")),
        Some(Some(v)) if v.is_empty() => ui.empty(a, g::FOLDER, tr("This folder is empty"), ""),
        Some(Some(_)) => ui.out.body = Some((a, rows(st) as f32 * ROW)),
    }
}

pub fn body(ui: &mut Ui, path: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(Some(v)) = here(st, path) else { return };
    let mut a = ui.p.area();
    for e in v.iter().take(MOST) {
        row(ui, e, a.cut_top(ROW), path == PINNED);
    }
    if v.len() > MOST {
        let q = a.cut_top(ROW).inset(0.0, 1.5);
        ui.center(tr("The rest is in Explorer"), q, 12.5, 600, c.dim);
        ui.spot(q, tr("The rest is in Explorer"), 13.0, Act::Url(path.into()));
    }
}

/// `pinned`: it is a folder somebody pinned, and not just one inside another.
pub fn row(ui: &mut Ui, e: &Entry, r: Rect, pinned: bool) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(0.0, 1.5);
    let act = match e.folder {
        true if pinned => Act::PinnedFolder(e.path.clone()),
        true => Act::Open(What::Folder(e.path.clone())),
        false => Act::Url(e.path.clone()),
    };
    let s = ui.spot(q, label(e), 13.0, act);
    s.alt = Act::Open(What::Menu(if e.folder { Menu::Folder(e.path.clone()) } else { Menu::File(e.path.clone()) }));
    if !ui.p.sees(q) {
        return;
    }
    let mut r = q.inset(9.0, 0.0);
    ui.picture(&IconRef::File(e.path.clone()), r.cut_left(28.0).center(26.0, 26.0));
    r.cut_left(11.0);
    if e.folder {
        ui.p.icon(g::RIGHT, r.cut_right(14.0), 10.0, c.faint);
        ui.text(label(e), r, 13.0, 400, c.text);
        return;
    }
    let about = format!("{} · {}", bytes(e.size), ago(st, e.changed));
    let w = ui.p.measure(&about, 11.5, 400) + 4.0;
    ui.right(&about, r.cut_right(w), 11.5, 400, c.faint);
    r.cut_right(8.0);
    ui.text(label(e), r, 13.0, 400, c.text);
}

/// The lines about folders in the settings.
pub fn pinned(st: &State) -> Vec<(String, String, Act)> {
    st.cfg.bar.folders.iter().map(|p| (st.folder_name(p), p.clone(), Act::PinFolder(p.clone(), false))).collect()
}
