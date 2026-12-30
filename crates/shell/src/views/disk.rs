//! A disk: how full it is, and the folders on it that are worth a click.
use super::bar::load_color;
use crate::state::*;
use crate::ui::*;
use smooth_core::folders::{on_disk, Entry};
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 18.0;
const TOP: f32 = 36.0;
const CARD: f32 = 58.0;
const FOOT: f32 = 34.0;

fn folders(st: &State, letter: char) -> Vec<Entry> {
    st.disk_folders().into_iter().filter(|p| on_disk(p, letter)).map(|p| Entry { name: st.folder_name(&p), path: p, folder: true, size: 0, changed: 0 }).collect()
}

pub fn size(st: &State, ctx: Ctx, letter: char) -> (f32, f32) {
    let rows = folders(st, letter).len().clamp(2, 8) as f32 * super::folder::ROW;
    (380.0, (PAD * 2.0 + TOP + CARD + FOOT + 30.0 + rows).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui, letter: char) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(TOP);
    a.cut_top(8.0);
    ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), g::ADD, tr("Pin a folder of this disk"), Act::ChooseOnDisk(letter));
    ui.icon_button(top.cut_right(34.0).center(32.0, 32.0), g::DISK, tr("All disks"), Act::Open(What::Widget(smooth_core::config::Island::Disk)));
    top.cut_right(6.0);
    ui.text(&st.disk_name(letter), top, 15.0, 600, c.text);

    let r = a.cut_top(CARD);
    a.cut_top(10.0);
    ui.card(r);
    if let Some(d) = st.stats.disks.iter().find(|d| d.letter == letter) {
        let mut q = r.inset(14.0, 11.0);
        let t = q.cut_top(18.0);
        let used = d.total.saturating_sub(d.free);
        ui.right(&tr("{} free").replace("{}", &bytes(d.free)), t, 12.5, 600, c.text);
        ui.text(&format!("{} {} {}", bytes(used), tr("used of"), bytes(d.total)), t, 12.0, 400, c.dim);
        let v = used as f32 / d.total.max(1) as f32;
        let b = rect(q.x, q.bottom() - 7.0, q.w, 7.0);
        ui.p.fill(b, 3.5, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
    }

    let root = format!("{letter}:\\");
    let [whole, explorer] = a.cut_bottom(FOOT).columns(2, 8.0)[..] else { return };
    a.cut_bottom(12.0);
    ui.button(whole, None, tr("Whole disk"), Kind::Normal, Act::Open(What::Folder(root.clone())));
    ui.button(explorer, None, tr("Explorer"), Kind::Normal, Act::Url(root));

    match folders(st, letter).len() {
        0 => ui.empty(a, g::FOLDER, tr("No folders pinned here yet"), tr("The plus above adds one")),
        n => ui.out.body = Some((a, n as f32 * super::folder::ROW)),
    }
}

pub fn body(ui: &mut Ui, letter: char) {
    let mut a = ui.p.area();
    for e in folders(ui.st, letter) {
        super::folder::row(ui, &e, a.cut_top(super::folder::ROW), true);
    }
}
