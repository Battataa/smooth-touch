//! The Steam island and its panel: the games as covers, what is being downloaded, and the user's own status.
use super::bar::{percent, speed};
use crate::icons::{BANNER, COVER};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Rate;
use smooth_core::date::Date;
use smooth_core::download::Progress;
use smooth_core::i18n::{self, span, tr};
use smooth_core::steam::{self, Game, Load, Status, Step};
use smooth_core::{rect, Rect};
use std::time::Instant;

const PAD: f32 = 18.0;
const HEAD: f32 = 32.0;
/// A cover is two thirds as wide as it is high, like those of Steam.
pub const TILE: (f32, f32) = (132.0, 198.0);
const GAP: f32 = 12.0;
const EDGE: f32 = 8.0;
/// What is being downloaded, above the games, with the picture of the game: 460 to 215.
const LIVE: f32 = 106.0;
const PICTURE: (f32, f32) = (184.0, 86.0);
const COLS: usize = 5;
/// With more games there are more columns rather than more than three rows, up to this many.
const MANY: usize = 7;
/// A picture in the row of recent games, shaped like those of the store, and a line of text above a part of the list.
const WIDE: f32 = 62.0;
const TITLE: f32 = 26.0;
pub const ROUND: f32 = 12.0;
/// The downloads, the library, the friends and the full screen of the program itself.
pub const DOWNLOADS: &str = "steam://open/downloads";
const LIBRARY: &str = "steam://open/games";
pub const FRIENDS: &str = "steam://open/friends";
const BIG_PICTURE: &str = "steam://open/bigpicture";

pub fn games(st: &State) -> Vec<&Game> {
    steam::arranged(&st.steam.games, &st.cfg.steam)
}
/// The row below the others. A list that is one row itself needs none.
fn recent<'a>(st: &State, all: &[&'a Game], cols: usize) -> Vec<&'a Game> {
    let mut v = if st.cfg.steam.recent && all.len() > cols { steam::recent(all, st.now) } else { vec![] };
    v.truncate(cols);
    v
}
/// How high the list is, and where the row of recent games begins in it.
fn list(st: &State, all: &[&Game], cols: usize) -> (f32, f32) {
    let end = all.len().div_ceil(cols) as f32 * (TILE.1 + GAP);
    (if recent(st, all, cols).is_empty() { end - GAP } else { end + TITLE + WIDE }, end)
}
/// The name an app of Steam has everywhere else in Smooth.
pub fn app(id: &str) -> String {
    format!("steam://rungameid/{id}")
}
/// The game that is being played, unless it was hidden.
pub fn playing(st: &State) -> Option<&Game> {
    st.steam.games.iter().find(|g| st.playing.contains(&g.id) && !st.cfg.steam.hidden.contains(&g.id))
}
/// How long it has been played, and when for the last time.
fn history(st: &State, g: &Game) -> Vec<String> {
    let mut v = vec![];
    if g.minutes > 0 {
        v.push(tr("Playtime: {}").replace("{}", &i18n::hours(g.minutes)));
    }
    if st.playing.contains(&g.id) {
        v.push(tr("Running").into());
    } else if g.played > 0 {
        // Steam writes down UTC; the state keeps local time.
        let (day, today) = (Date::of(g.played + st.now - super::bar::utc(st)), Date::of(st.now));
        let when = match today.days() - day.days() {
            0 => tr("Today").to_lowercase(),
            1 => tr("Yesterday").to_lowercase(),
            _ if day.y == today.y => i18n::long_date(day),
            _ => format!("{}, {}", i18n::long_date(day), day.y),
        };
        v.push(tr("Last played: {}").replace("{}", &when));
    }
    v
}
fn columns(n: usize, ctx: Ctx) -> usize {
    let room = ((ctx.w - 24.0 - PAD * 2.0 + GAP) / (TILE.0 + GAP)) as usize;
    n.clamp(3, COLS).max(n.div_ceil(3).min(MANY)).min(room.max(1))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let all = games(st);
    let cols = columns(all.len(), ctx);
    let list = if all.is_empty() { 150.0 } else { list(st, &all, cols).0 };
    let live = if st.download.is_some() { LIVE + GAP } else { 0.0 };
    (cols as f32 * (TILE.0 + GAP) - GAP + PAD * 2.0, (PAD * 2.0 + HEAD + 10.0 + live + list).min(ctx.h - 90.0).min(860.0))
}

/// The pictures that are seen as soon as the panel opens, to have them before that.
pub fn first(st: &State, ctx: Ctx) -> Vec<String> {
    let all = games(st);
    let cols = columns(all.len(), ctx);
    let room = size(st, ctx).1 - PAD * 2.0 - HEAD - 10.0;
    let rows = (room / (TILE.1 + GAP)).ceil().max(0.0) as usize;
    let below = if list(st, &all, cols).1 < room { recent(st, &all, cols) } else { vec![] };
    all.iter().take(rows * cols).map(|g| format!("{COVER}{}", g.id)).chain(below.iter().map(|g| format!("{BANNER}{}", g.id))).collect()
}

/// The status, if it is known and wanted.
pub fn status(st: &State) -> Option<Status> {
    let chosen = st.steam_status.filter(|(_, was, until)| *was == st.steam.status && Instant::now() < *until).map(|c| c.0);
    chosen.or(st.steam.status).filter(|_| st.cfg.steam.status)
}
pub fn status_link(s: Status) -> Option<&'static str> {
    Some(match s {
        Status::Online => "steam://friends/status/online",
        Status::Away => "steam://friends/status/away",
        Status::Invisible => "steam://friends/status/invisible",
        Status::Offline => "steam://friends/status/offline",
        Status::Busy => return None,
    })
}
pub fn status_name(s: Status) -> &'static str {
    match s {
        Status::Offline => tr("Offline"),
        Status::Online => tr("Online"),
        Status::Busy => tr("Busy"),
        Status::Away => tr("Away"),
        Status::Invisible => tr("Invisible"),
    }
}
fn status_color(c: &Palette, s: Status) -> Color {
    match s {
        Status::Online => c.good,
        Status::Away => c.warn,
        Status::Busy => c.bad,
        Status::Offline | Status::Invisible => c.faint,
    }
}
fn step_name(s: Step) -> &'static str {
    match s {
        Step::Download => tr("Downloading"),
        Step::Install => tr("Installing"),
        Step::Paused => tr("Paused"),
    }
}
/// How far a game is. What is being downloaded is known better than its manifest says.
fn load(st: &State, g: &Game) -> Option<Load> {
    match &st.download {
        Some(p) if p.app.to_string() == g.id && g.load.is_none_or(|l| l.step != Step::Install) => Some(Load { part: p.part(), step: if p.paused { Step::Paused } else { Step::Download } }),
        _ => g.load,
    }
}
fn progress(l: Load) -> String {
    format!("{} {}", step_name(l.step), percent(l.part))
}

fn live_detail(st: &State, p: &Progress) -> String {
    let mut v = vec![format!("{}: {} / {}", p.name, bytes(p.done), bytes(p.total))];
    if p.paused {
        v.push(tr("Paused").into());
    }
    if p.speed > 0.0 {
        v.push(speed(st, p.speed));
    }
    v.extend(p.left().map(|s| tr("{} left").replace("{}", &span(s.max(1)))));
    v.join(", ")
}
/// The download that is running: its picture, how far it is, how fast, and a button to hold it.
fn live(ui: &mut Ui, r: Rect, p: &Progress) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    ui.spot(r, &p.name, 16.0, Act::Downloads).detail = live_detail(st, p);
    let mut a = r.inset(10.0, 10.0);
    if let Some((_, b)) = &st.download_picture {
        ui.p.image(b, a.cut_left(PICTURE.0), 10.0, 1.0);
        a.cut_left(14.0);
    }
    if a.w > 400.0 {
        // How fast it has been, where there is room for it.
        let q = a.cut_right(190.0);
        a.cut_right(16.0);
        let peak = st.download_speeds.iter().copied().fold(64.0 * 1024.0, f32::max);
        let mut h: Vec<f32> = st.download_speeds.iter().map(|v| v / peak).collect();
        while h.len() < 60 {
            h.insert(0, 0.0);
        }
        ui.p.chart(rect(q.x, q.y + 16.0, q.w, q.h - 18.0), &h, 2.0, c.accent, true);
        ui.right(&speed(st, peak as f64), rect(q.x, q.y, q.w - 2.0, 14.0), 10.5, 400, c.faint);
    }
    let mut top = a.cut_top(28.0);
    let (glyph, label) = if p.paused { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    let key = top.cut_right(28.0);
    ui.p.fill(key, 14.0, c.track);
    ui.icon_button(key, glyph, label, Act::SteamHold(!p.paused)).tip = Some(label.into());
    top.cut_right(8.0);
    ui.text(&p.name, top, 13.5, 600, c.text);
    a.cut_top(3.0);
    let mut line = a.cut_top(18.0);
    let done = percent(p.part());
    let w = ui.p.measure(&done, 12.5, 600).ceil() + 8.0;
    ui.text(&done, line.cut_left(w), 12.5, 600, c.text);
    ui.text(&format!("{} / {}", bytes(p.done), bytes(p.total)), line, 12.5, 400, c.dim);
    a.cut_top(5.0);
    let b = a.cut_top(6.0);
    ui.p.fill(b, 3.0, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * p.part()).max(6.0), b.h), 3.0, if p.paused { c.faint } else { c.accent });
    let mut foot = a.cut_bottom(20.0);
    if p.paused {
        return ui.text(tr("Paused"), foot, 12.0, 400, c.dim);
    }
    let now = if p.speed > 0.0 { speed(st, p.speed) } else { "–".into() };
    let q = foot.cut_left(ui.p.measure(&now, 12.0, 600).ceil() + 2.0);
    ui.text(&now, q, 12.0, 600, c.text);
    let other = if st.cfg.bar.rate == Rate::Bits { Rate::Bytes } else { Rate::Bits };
    ui.spot(q.inset(-6.0, 0.0), "Switch between MB/s and Mbps", 10.0, Act::Set(std::rc::Rc::new(move |c| c.bar.rate = other))).tip = Some("MB/s or Mbps".into());
    if let Some(s) = p.left() {
        ui.right(&tr("{} left").replace("{}", &span(s.max(1))), foot, 12.0, 400, c.dim);
    }
}

/// What the island says, in words.
pub fn detail(st: &State) -> String {
    let load = match &st.download {
        Some(p) => Some(live_detail(st, p)),
        None => steam::current(&st.steam.games).map(|(g, l)| format!("{}: {}", g.name, progress(l))),
    };
    let game = playing(st).map(|g| format!("{}: {}", tr("Running"), g.name));
    status(st).map(|s| status_name(s).to_string()).into_iter().chain(game).chain(load).collect::<Vec<_>>().join(", ")
}
/// The program's own icon, with the status in its corner.
pub fn mark(ui: &mut Ui, r: Rect) {
    let q = r.center(20.0, 20.0);
    if ui.st.steam.exe.is_empty() {
        return ui.p.icon(g::GAME, r, 16.0, ui.c.dim);
    }
    ui.picture(&IconRef::File(ui.st.steam.exe.clone()), q);
    if let Some(s) = status(ui.st) {
        ui.p.circle(q.right() - 1.0, q.bottom() - 1.0, 3.5, status_color(&ui.c, s));
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(10.0);
    if st.steam.exe.is_empty() {
        ui.text("Steam", head, 15.0, 600, c.text);
        return ui.empty(a, g::GAME, tr("Steam is not on this computer"), "");
    }
    for (glyph, label, to) in [(g::WINDOW, tr("Library"), LIBRARY), (g::GAME, "Big Picture", BIG_PICTURE), (g::DOWNLOAD, tr("Downloads"), DOWNLOADS)] {
        let act = if to == DOWNLOADS { Act::Downloads } else { Act::Url(to.into()) };
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), glyph, label, act).tip = Some(label.into());
    }
    let w = ui.p.measure("Steam", 15.0, 600).ceil() + 2.0;
    ui.text("Steam", head.cut_left(w), 15.0, 600, c.text);
    if let Some(s) = status(st) {
        head.cut_left(6.0);
        let name = status_name(s);
        let r = head.cut_left(ui.p.measure(name, 12.5, 400).ceil() + 36.0).inset(0.0, 3.0);
        ui.p.circle(r.x + 14.0, r.cy(), 4.0, status_color(&c, s));
        ui.text(name, rect(r.x + 24.0, r.y, r.w - 26.0, r.h), 12.5, 400, c.dim);
        ui.spot(r, name, 13.0, Act::Open(What::Menu(Menu::Status)));
    }
    if let Some(p) = &st.download {
        live(ui, a.cut_top(LIVE), p);
        a.cut_top(GAP);
    }
    let all = games(st);
    if all.is_empty() {
        return ui.empty(a, g::GAME, tr("Nothing here yet"), if st.cfg.steam.favourites_only { tr("Only the games you marked as favourites in Steam") } else { "" });
    }
    let high = list(st, &all, columns(all.len(), ui.ctx)).0;
    // With room around the covers, as they grow under the pointer.
    ui.out.body = Some((a.inset(-EDGE, -EDGE), high + EDGE * 2.0));
    // The one in the hand is above the list, so that it can go anywhere.
    if let Some((id, x, y)) = &st.lifted {
        if let Some(g) = all.iter().find(|g| g.id == *id) {
            let r = rect(x - TILE.0 / 2.0, y - TILE.1 / 2.0, TILE.0, TILE.1);
            ui.out.sprites.push(Sprite { key: id.clone(), r, draw: Drawn::Cover(picture(st, g), icon(st, g), g.name.clone()), magnify: false });
        }
    }
}
fn picture(st: &State, g: &Game) -> Option<std::rc::Rc<smooth_compose::Bitmap>> {
    st.icon(&format!("{COVER}{}", g.id))
}
/// A program from elsewhere has no cover unless the user gives it one, but it has an icon.
fn icon(st: &State, g: &Game) -> Option<std::rc::Rc<smooth_compose::Bitmap>> {
    g.added.as_ref().filter(|p| !p.is_empty()).and_then(|p| st.icon(p))
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let all = games(st);
    let cols = columns(all.len(), ui.ctx);
    let low = EDGE + list(st, &all, cols).1;
    let last = recent(st, &all, cols);
    if !last.is_empty() {
        let line = rect(EDGE, low, cols as f32 * (TILE.0 + GAP) - GAP, TITLE - 8.0);
        ui.text(tr("Recently played"), line, 12.5, 600, ui.c.dim);
    }
    let place = |n: usize| rect(EDGE + (n % cols) as f32 * (TILE.0 + GAP), EDGE + (n / cols) as f32 * (TILE.1 + GAP), TILE.0, TILE.1);
    let from = st.lifted.as_ref().and_then(|l| all.iter().position(|g| g.id == l.0));
    if let Some((from, to)) = from.zip(st.lifted_to) {
        // It comes before the one there, or after it when it moves on.
        let r = place(to);
        let x = if to < from { r.x - GAP / 2.0 } else { r.right() + GAP / 2.0 };
        ui.out.ring = Some((rect(x - 2.0, r.y + 6.0, 4.0, r.h - 12.0), 2.0));
    }
    for (n, g) in all.into_iter().enumerate() {
        tile(ui, g, place(n));
    }
    for (n, g) in last.into_iter().enumerate() {
        let r = rect(EDGE + n as f32 * (TILE.0 + GAP), low + TITLE, TILE.0, WIDE);
        spot(ui, g, r);
        if ui.p.sees(r) {
            cover(ui.p, &ui.c, st.icon(&format!("{BANNER}{}", g.id)).as_deref(), None, &g.name, r, 1.0);
            on(ui, g, r);
        }
    }
}
fn spot<'a>(ui: &'a mut Ui, g: &Game, r: Rect) -> &'a mut Spot {
    // What is not here yet cannot be played, but its download can be looked at.
    let act = if ui.st.playing.contains(&g.id) {
        Act::Game(g.id.clone())
    } else if g.installed {
        Act::Launch(app(&g.id))
    } else {
        Act::Url(DOWNLOADS.into())
    };
    let past = history(ui.st, g);
    let load = load(ui.st, g);
    let s = ui.spot(r, &g.name, ROUND, act);
    s.alt = Act::Open(What::Menu(Menu::Game(g.id.clone())));
    s.detail = load.map(progress).into_iter().chain(past.iter().cloned()).collect::<Vec<_>>().join(", ");
    s.tip = Some([vec![g.name.clone()], past].concat().join("\n"));
    s.grows = true;
    s
}
fn tile(ui: &mut Ui, g: &Game, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    spot(ui, g, r).drag = Some(g.id.clone());
    if let Some(l) = st.lifted.as_ref().filter(|_| !ui.lone && !ui.flat) {
        // The gap has no name, as it may be another game's a moment later.
        let key = if l.0 == g.id { String::new() } else { g.id.clone() };
        return ui.out.tiles.push((key, r));
    }
    if !ui.p.sees(r) {
        return;
    }
    if st.lifted.as_ref().is_some_and(|l| l.0 == g.id) {
        return ui.p.fill(r, ROUND, c.well);
    }
    cover(ui.p, &c, picture(st, g).as_deref(), icon(st, g).as_deref(), &g.name, r, if g.installed { 1.0 } else { 0.55 });
    let load = load(st, g);
    if load.is_none() {
        on(ui, g, r);
    }
    if let Some(l) = load {
        let foot = rect(r.x, r.bottom() - 74.0, r.w, 74.0);
        // Light letters need a dark ground, whatever the cover is like.
        ui.p.fill_gradient(foot, ROUND, &[(0.0, Color::BLACK.alpha(0.0)), (0.55, Color::BLACK.alpha(0.72)), (1.0, Color::BLACK.alpha(0.88))], false);
        let mut q = foot.inset(9.0, 10.0);
        let bar = q.cut_bottom(5.0);
        ui.p.fill(bar, 2.5, Color::WHITE.alpha(0.25));
        ui.p.fill(rect(bar.x, bar.y, (bar.w * l.part).max(5.0), bar.h), 2.5, if l.step == Step::Paused { Color::WHITE.alpha(0.6) } else { c.accent });
        q.cut_bottom(5.0);
        let mut line = q.cut_bottom(16.0);
        let p = percent(l.part);
        let w = ui.p.measure(&p, 11.0, 600).ceil() + 2.0;
        ui.right(&p, line.cut_right(w), 11.0, 600, Color::WHITE);
        ui.text(step_name(l.step), line, 11.0, 400, Color::WHITE.alpha(0.85));
    }
}
/// Marks the game that is being played.
fn on(ui: &mut Ui, g: &Game, r: Rect) {
    if !ui.st.playing.contains(&g.id) {
        return;
    }
    let name = tr("Running");
    let w = (ui.p.measure(name, 11.0, 600).ceil() + 27.0).min(r.w - 14.0);
    let q = rect(r.x + 7.0, r.bottom() - 29.0, w, 22.0);
    // Light letters need a dark ground, whatever the cover is like.
    ui.p.fill(q, 11.0, Color::BLACK.alpha(0.78));
    ui.p.circle(q.x + 11.0, q.cy(), 3.5, ui.c.good);
    ui.text(name, rect(q.x + 19.0, q.y, q.w - 25.0, q.h), 11.0, 600, Color::WHITE);
    ui.p.stroke(r, ROUND, 2.0, ui.c.good);
}
/// A cover, or the name of the game where there is none.
pub fn cover(p: &smooth_compose::Painter, c: &Palette, b: Option<&smooth_compose::Bitmap>, icon: Option<&smooth_compose::Bitmap>, name: &str, r: Rect, opacity: f32) {
    match b {
        Some(b) => p.image(b, r, ROUND, opacity),
        None => {
            p.fill(r, ROUND, c.track);
            let w = r.w - 20.0;
            let h = p.height(name, 13.0, 600, w).min(r.h - if r.h > r.w { 90.0 } else { 16.0 });
            let mut at = r.center(w, h + 2.0);
            if let Some(i) = icon {
                p.image_fit(i, rect(r.cx() - 24.0, at.y - 34.0, 48.0, 48.0), 1.0);
                at = at.offset(0.0, 30.0);
            }
            p.text(name, at, TextStyle { size: 13.0, weight: 600, align: Align::Center, color: c.dim, wrap: true });
        }
    }
    p.stroke(r, ROUND, 1.0, c.line);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(n: usize) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.steam.exe = "steam.exe".into();
        st.steam.games = (0..n).map(|i| Game { id: i.to_string(), name: format!("Game {i}"), installed: true, ..Default::default() }).collect();
        st
    }
    #[test]
    fn only_the_covers_that_are_seen_first_are_kept_ready() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        assert!(first(&state(0), ctx).is_empty());
        assert_eq!(first(&state(9), ctx).len(), 9);
        let many = first(&state(500), ctx);
        assert!(many.len() >= MANY * 3 && many.len() <= MANY * 5, "{}", many.len());
        let mut st = state(9);
        st.steam.games[3].played = st.now;
        assert!(first(&st, ctx).contains(&format!("{BANNER}3")));
    }
    #[test]
    fn the_panel_fits_the_games_and_the_screen() {
        let ctx = |w, h| Ctx { apps: 0, monitor: 0, w, h };
        let big = ctx(1920.0, 1400.0);
        assert_eq!(size(&state(1), big).0, size(&state(3), big).0, "room for the heading");
        assert!(size(&state(4), big).0 < size(&state(5), big).0);
        assert_eq!(size(&state(5), big), (size(&state(15), big).0, size(&state(2), big).1));
        assert!(size(&state(16), big).0 > size(&state(15), big).0 && size(&state(16), big).1 == size(&state(15), big).1, "wider before it is higher");
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (540.0, 960.0), (300.0, 400.0)] {
            let s = size(&state(80), ctx(w, h));
            assert!(s.0 <= w && s.1 <= h, "{s:?} on {w}x{h}");
        }
    }
    #[test]
    fn recent_games_get_a_row_below_a_longer_list() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1400.0 };
        let mut st = state(7);
        let without = size(&st, ctx);
        st.steam.games[3].played = st.now;
        assert!(size(&st, ctx).1 > without.1 && size(&st, ctx).0 == without.0);
        st.cfg.steam.recent = false;
        assert_eq!(size(&st, ctx), without);
        let mut st = state(5);
        st.steam.games[3].played = st.now;
        assert!(recent(&st, &games(&st), 5).is_empty(), "all of them can be seen at once");
    }
    #[test]
    fn a_chosen_status_is_shown_until_steam_has_written_it_down() {
        let mut st = state(2);
        st.steam.status = Some(Status::Online);
        st.steam_status = Some((Status::Away, Some(Status::Online), Instant::now() + std::time::Duration::from_secs(60)));
        assert_eq!(status(&st), Some(Status::Away));
        st.steam.status = Some(Status::Invisible);
        assert_eq!(status(&st), Some(Status::Invisible), "changed in Steam meanwhile");
        st.steam_status = Some((Status::Away, st.steam.status, Instant::now()));
        assert_eq!(status(&st), Some(Status::Invisible), "it never got there");
    }
    #[test]
    fn a_running_game_is_marked_and_gone_back_to() {
        let mut st = state(3);
        assert!(playing(&st).is_none());
        st.playing = vec!["1".into()];
        st.steam.games[1].minutes = 7420;
        assert!(detail(&st).contains("Game 1"));
        assert_eq!(history(&st, &st.steam.games[1]), [tr("Playtime: {}").replace("{}", &i18n::hours(7420)), tr("Running").into()]);
        assert!(history(&st, &st.steam.games[0]).is_empty(), "never played");
        st.cfg.steam.hidden = vec!["1".into()];
        assert!(playing(&st).is_none(), "hidden means hidden");
    }
    #[test]
    fn a_live_download_is_told_better_than_by_the_manifest() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1400.0 };
        let mut st = state(4);
        let without = size(&st, ctx);
        st.steam.games[2].load = Some(Load { part: 0.0, step: Step::Download });
        st.download = Some(Progress { app: 2, name: "Game 2".into(), done: 50, total: 100, paused: false, speed: 0.0 });
        assert_eq!(size(&st, ctx), (without.0, without.1 + LIVE + GAP));
        assert_eq!(load(&st, &st.steam.games[2]), Some(Load { part: 0.5, step: Step::Download }));
        assert_eq!(load(&st, &st.steam.games[1]), None, "another game");
        assert!(detail(&st).contains("Game 2"));
        st.download.as_mut().unwrap().paused = true;
        assert_eq!(load(&st, &st.steam.games[2]).unwrap().step, Step::Paused);
        st.steam.games[2].load = Some(Load { part: 0.3, step: Step::Install });
        assert_eq!(load(&st, &st.steam.games[2]).unwrap().step, Step::Install, "it is being put in its place");
    }
    #[test]
    fn the_status_is_told_only_if_wanted() {
        let mut st = state(2);
        st.steam.status = Some(Status::Away);
        st.steam.games[1].load = Some(Load { part: 0.5, step: Step::Download });
        assert!(detail(&st).starts_with(tr("Away")) && detail(&st).contains("Game 1"));
        st.cfg.steam.status = false;
        assert!(detail(&st).starts_with("Game 1"));
    }
}
