//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::parts::Growth;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::battery::{self, Peripheral};
use smooth_core::bluetooth::{rings, DeviceKind};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Beside, Count, Detail, DiskShows, Edge, Island, Percentage, Rate, Ring, Status, Symbol};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// Between the edge of an island and what is round in it, on every side: highlights and covers.
const EDGE: f32 = 4.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Between an app icon and the highlight around it.
pub const HUG: f32 = 3.0;
/// Between the highlight of an app icon and the edge of the screen's side of the island.
fn below(st: &State) -> f32 {
    (H / 2.0 + 1.0 - st.cfg.bar.icon_size / 2.0 - HUG).max(2.0)
}
/// How much all app icons grow while the pointer is over their island, and the one under it on top of that.
const ALL: f32 = 0.15;
const MORE: f32 = 0.45;
/// How far from the pointer that begins: the neighbour gets about half of it, the next one a sixth.
const REACH: f32 = 130.0;
/// Large icons grow less, or two of them would overlap. They are closest with the pointer between them.
fn more(st: &State) -> f32 {
    let between = Growth { all: 0.0, more: 1.0, reach: REACH, shift: 0.0 }.of(SLOT / 2.0);
    ((SLOT / st.cfg.bar.icon_size - 1.0 - ALL) / between).clamp(0.0, MORE)
}
/// The size of the highlight around the largest icon.
fn largest(st: &State) -> f32 {
    st.cfg.bar.icon_size * (1.0 + ALL + more(st)) + HUG * 2.0
}
/// How much higher the island of the apps gets, so that the largest icon has as much room above as below.
pub fn swell(st: &State) -> Option<f32> {
    (st.cfg.bar.magnify && st.cfg.bar.swell).then(|| (largest(st) + below(st) * 2.0 - H).max(0.0))
}
/// How far that takes its lower edge down.
pub fn down(st: &State) -> f32 {
    swell(st).filter(|_| st.cfg.bar.edge == Edge::Top).unwrap_or(0.0)
}
/// What happens to the app icons meanwhile, at a scale of `k`. They grow around their middle. When
/// their island does too, the row moves so far that the largest one keeps its distance to the lower edge.
pub fn growth(st: &State, k: f32) -> Growth {
    let rise = swell(st).map_or(0.0, |_| st.cfg.bar.icon_size * (ALL + more(st)) / 2.0);
    Growth { all: ALL, more: more(st), reach: REACH * k, shift: (down(st) - rise) * k }
}
/// What the island of the apps has beside the first and the last of them: again as much as below.
pub fn ends(st: &State) -> f32 {
    match swell(st) {
        Some(_) => (below(st) + (largest(st) - SLOT) / 2.0).max(4.0).round(),
        None => 5.0,
    }
}

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
    /// The panel that is open next to it.
    open: Option<&'u What>,
    /// Where its buttons are, and the only one to draw, if not all of them.
    parts: Vec<Part>,
    only: Option<usize>,
}
/// One of several buttons of an island: where it begins and how wide it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub x: f32,
    pub w: f32,
    /// Whether its panel is open.
    pub open: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight)).ceil() + 1.0;
        let sh = self.sh;
        self.add(w, |ui, r| {
            // Each in the middle of the island, two sizes next to each other could be a pixel apart. What is bigger stands alone.
            let up = if size < 14.0 { sh.baseline(s, size, weight) - sh.baseline("0", 13.0, 400) } else { 0.0 };
            ui.text(s, r.offset(0.0, -up), size, weight, col)
        });
    }
    fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.sh.measure(s, size, weight, None).0
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st, ctx.monitor) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, open: None, parts: vec![], only: None };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State, monitor: isize) -> f32 {
    match st.pill(monitor) {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, ctx.monitor, i).filter(|_| !super::keeps_row(st, ctx.monitor, i)) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill(ctx.monitor) == Pill::Shot);
        s.tip = match i {
            // A number alone says neither which limit it is nor whether that much is used or left.
            Island::Ai => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            Island::Batteries if !s.detail.is_empty() => Some(s.detail.clone()),
            Island::Batteries | Island::ShowDesktop => Some(s.label.clone()),
            Island::Steam => Some(s.detail.clone()).filter(|d| !d.is_empty()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, open: None, parts: vec![], only: None }, st, ctx, i);
}
/// The buttons of an island that has several, which stay while one of their panels is open.
pub fn buttons(st: &State, sh: &Shared, ctx: Ctx, i: Island, open: Option<&What>) -> Vec<Part> {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: H, open, parts: vec![], only: None };
    island(&mut f, st, ctx, i);
    f.parts
}
/// How far the buttons are from the edge of the panel, in a capsule of their own.
pub const LIFT: f32 = 6.0;
/// What lies behind the buttons while the island is a panel.
pub fn capsule(ui: &mut Ui) {
    let a = ui.p.area();
    ui.p.fill(a, a.h / 2.0, ui.c.card);
}
/// The button of that island a panel belongs to, by what it opens.
pub fn button_of(st: &State, w: &What) -> What {
    match w {
        What::Quick(Quick::Power) if st.battery.is_some() && st.cfg.status.shows(Symbol::Battery) => w.clone(),
        What::Quick(Quick::Sound) if st.cfg.status.shows(Symbol::Sound) => w.clone(),
        What::Quick(Quick::Bluetooth) if st.cfg.status.devices && !rings(&st.net.devices).is_empty() => w.clone(),
        What::Quick(_) => What::Quick(Quick::Main),
        // The brief opens from the same place, where it is set to.
        What::Home => What::Calendar,
        _ => w.clone(),
    }
}
/// The frame around the button whose panel is open. It glides from one to the next.
pub fn marker(ui: &mut Ui, open: &What) {
    let i = super::row_of(ui.st, ui.ctx.monitor, open);
    let on = buttons(ui.st, ui.p.shared(), ui.ctx, i, Some(open)).into_iter().find(|b| b.open);
    ui.out.ring = on.map(|b| (rect(b.x, EDGE, b.w, H - EDGE * 2.0), 16.0));
}
/// Only one of them, in an area of its own.
pub fn button(ui: &mut Ui, open: &What, i: usize) {
    let (st, ctx, c, sh) = (ui.st, ui.ctx, ui.c, ui.p.shared());
    let whose = super::row_of(st, ctx.monitor, open);
    let Some(part) = buttons(st, sh, ctx, whose, None).get(i).copied() else { return };
    island(&mut Flow { ui: Some(ui), sh, c, x: -part.x, h: H, open: Some(open), parts: vec![], only: Some(i) }, st, ctx, whose);
}

/// The meters that need no new picture while what they say stays the same.
pub fn meters(st: &State) -> [(u32, String); 3] {
    use super::topic::*;
    [(MEMORY, Island::Memory), (DISKS, Island::Disk), (TRAFFIC, Island::Network)].map(|(t, i)| (t, detail(st, i)))
}
/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => percent(s.gpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(st, s.down), tr("Upload"), speed(st, s.up)),
        Island::Ai => {
            let now = utc(st);
            let says = |w: &smooth_core::usage::Window| format!("{}: {}", super::widgets::window_name(w), limit(&st.cfg.ai, w.used));
            let both = st.cfg.ai.detail == Detail::Accounts && st.cfg.ai.rings == Ring::Dual;
            let all: Vec<_> = on_bar(st)
                .map(|(p, w)| match p.dual(now).filter(|_| both) {
                    Some((outer, Some(inner))) => format!("{} {}, {}", p.name, says(&outer), says(&inner)),
                    _ => format!("{} {}", p.name, says(&w)),
                })
                .collect();
            all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Batteries => st
            .device_batteries()
            .iter()
            .map(|d| {
                let mut parts = vec![d.name.as_str()];
                let value = device_battery_text(d);
                if !value.is_empty() {
                    parts.push(&value);
                }
                if d.charging {
                    parts.push("Charging");
                } else if !d.live {
                    parts.push("Last known");
                }
                parts.join(" · ")
            })
            .collect::<Vec<_>>()
            .join(", "),
        Island::Steam => super::steam::detail(st),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, monitor: isize, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill(monitor) {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.whole_sender(), t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("GPU"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Batteries => Some(("Device batteries".to_string(), Act::Toggle(What::Widget(i)))),
        Island::Steam => w("Steam"),
        Island::Custom => Some(("Custom widgets".to_string(), Act::Toggle(What::Widget(i)))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let words = if ai.count == Count::Left { tr("{} left") } else { tr("{} used") };
    words.replace("{}", &percent(ai.shown(used / 100.0)))
}
/// `v`: bytes a second.
pub fn speed(st: &State, v: f64) -> String {
    if st.cfg.bar.rate == Rate::Bytes {
        return format!("{}{}", bytes(v as u64), tr("/s"));
    }
    // Bits are counted in thousands.
    let v = v * 8.0;
    match v {
        1e9.. => format!("{:.2} Gbps", v / 1e9),
        1e8.. => format!("{:.0} Mbps", v / 1e6),
        1e6.. => format!("{:.1} Mbps", v / 1e6),
        _ => format!("{:.0} Kbps", v / 1e3),
    }
}
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        // The fog of Windows is a white square.
        Sky::Partly | Sky::Cloudy | Sky::Fog => "☁️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
/// The sky in the middle of `r`. Fog is a cloud with mist below it.
pub fn sky(ui: &Ui, s: Sky, day: bool, r: Rect, size: f32) {
    let c = ui.c;
    let fog = s == Sky::Fog;
    ui.center(sky_glyph(s, day), r.offset(0.0, if fog { -size * 0.16 } else { 0.0 }), size, 400, c.text);
    if fog {
        for (y, w) in [(0.30, 0.96), (0.50, 0.62)] {
            let h = (size * 0.09).max(1.0);
            ui.p.fill(rect(r.cx() - size * w / 2.0, r.cy() + size * y, size * w, h), h / 2.0, c.text.alpha(c.text.a * 0.62));
        }
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    if b.saver && !b.plugged {
        return g::SAVER[((b.percent as usize + 5) / 10).min(10)];
    }
    battery_level_glyph(b.percent, b.plugged)
}
pub fn battery_level_glyph(percent: u8, powered: bool) -> char {
    let i = (percent as usize + 5) / 10;
    if powered {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub(super) fn device_battery_glyph(d: &Peripheral) -> char {
    match d.kind {
        battery::DeviceKind::Mouse => g::MOUSE,
        battery::DeviceKind::Touchpad => g::TOUCHPAD,
        battery::DeviceKind::Headset => g::HEADPHONES,
        battery::DeviceKind::Keyboard => g::KEYBOARD,
        battery::DeviceKind::Gamepad => g::GAMEPAD,
        battery::DeviceKind::Phone => g::PHONE,
        battery::DeviceKind::Speaker => g::SPEAKER,
        battery::DeviceKind::Other => battery_level_glyph(d.percent.unwrap_or(0), false),
    }
}

fn device_battery_text(d: &Peripheral) -> String {
    d.level_label().unwrap_or_else(|| d.detail.clone())
}

/// What stands out about a battery. `rest` is for one that is simply there.
pub fn battery_color(b: &smooth_platform::power::Battery, c: &Palette, rest: Color) -> Color {
    if b.percent <= 10 && !b.plugged {
        c.bad
    } else if b.saver {
        c.warn
    } else if b.charging {
        c.good
    } else {
        rest
    }
}

pub fn device_glyph(k: DeviceKind) -> char {
    match k {
        DeviceKind::Other => g::BLUETOOTH,
        DeviceKind::Headphones => g::HEADPHONES,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Keyboard => g::KEYBOARD,
        DeviceKind::Mouse => g::MOUSE,
        DeviceKind::Gamepad => g::GAMEPAD,
        DeviceKind::Phone => g::PHONE,
    }
}
/// The battery of a device is nobody's business until it runs out.
pub fn device_color(percent: u8, c: &Palette) -> Color {
    match percent {
        0..=10 => c.bad,
        11..=Status::LOW => c.warn,
        _ => c.dim,
    }
}

/// The symbols that open the quick settings, from left to right.
fn symbols(st: &State) -> Vec<Symbol> {
    let all = [
        (Symbol::Microphone, !st.in_use.microphone.is_empty()),
        (Symbol::Camera, !st.in_use.camera.is_empty()),
        (Symbol::Network, true),
        (Symbol::Sound, true),
        (Symbol::Battery, st.battery.is_some()),
    ];
    all.into_iter().filter(|(s, there)| *there && st.cfg.status.shows(*s)).map(|(s, _)| s).collect()
}
/// Is there always one of them to click on? What is only in use now and then does not count.
pub fn opens_quick(st: &State) -> bool {
    st.cfg.status.shows(Symbol::Network)
}
/// What one of them says, in words.
fn says(st: &State, s: Symbol) -> Option<String> {
    match s {
        Symbol::Microphone => Some(tr("{} is listening").replace("{}", &st.app_name(st.in_use.microphone.first()?))),
        Symbol::Camera => Some(format!("{}: {}", tr("Camera in use"), st.app_name(st.in_use.camera.first()?))),
        Symbol::Network if st.net.flight => Some([tr("Airplane mode"), &st.net.name].join(" ").trim_end().to_string()),
        Symbol::Network if st.net.name.is_empty() => Some(tr("Not connected").to_string()),
        Symbol::Network => Some(st.net.name.clone()),
        Symbol::Sound if st.sound.muted => Some(tr("Muted").to_string()),
        Symbol::Sound => Some(format!("{} {}", tr("Volume"), percent(st.sound.volume))),
        Symbol::Battery => st.battery.as_ref().map(|b| format!("{}, {}", smooth_core::i18n::percent(b.percent), super::quick::battery(b))),
        _ => None,
    }
}
/// What they say, in words.
pub fn status(st: &State) -> Vec<String> {
    symbols(st).into_iter().filter_map(|s| says(st, s)).collect()
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().flat_map(|key| st.tray.iter().enumerate().filter(move |(_, t)| t.available() && t.pin_key == *key).map(|(i, _)| i))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// One button of an island that has several, and the panel it opens.
fn chunk(f: &mut Flow, st: &State, label: &str, detail: String, tip: Option<String>, act: Act, draw: &mut dyn FnMut(&mut Flow)) {
    let from = f.x;
    let hidden = if f.only.is_some_and(|i| i != f.parts.len()) { f.ui.take() } else { None };
    let open = matches!((&act, f.open), (Act::Toggle(w), Some(o)) if button_of(st, w) == button_of(st, o));
    // The clickable area goes under what is drawn, so reserve it first.
    f.gap(9.0);
    draw(f);
    f.gap(9.0);
    let r = rect(from, EDGE, f.x - from, f.h - EDGE * 2.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, label, 16.0, act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail;
        s.tip = tip;
    }
    f.ui = f.ui.take().or(hidden);
    f.parts.push(Part { x: from, w: r.w, open });
}
/// One of the things that measure the computer, as short as it goes. The rest is in its panel.
fn stat(f: &mut Flow, st: &State, i: Island) {
    let (c, s) = (f.c, &st.stats);
    let part = match i {
        Island::Memory => {
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            v
        }
        Island::Cpu => {
            f.icon(g::CPU, 15.0, c.dim);
            s.cpu
        }
        Island::Gpu => {
            f.text("GPU", 11.5, 600, c.dim);
            s.gpu
        }
        Island::Disk => {
            let d = s.disks.first().cloned().unwrap_or_default();
            if st.cfg.bar.disk == DiskShows::Free {
                gauge(f, if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 }, g::DISK);
                f.gap(6.0);
                return f.text(&bytes(d.free), 13.0, 600, c.text);
            }
            gauge(f, d.busy, g::DISK);
            d.busy
        }
        _ => return traffic(f, st),
    };
    f.gap(6.0);
    f.sized(&percent(part), "88%", 13.0, 600, c.text);
}
fn traffic(f: &mut Flow, st: &State) {
    let c = f.c;
    for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
        f.text(&glyph.to_string(), 13.0, 600, c.ink);
        f.gap(4.0);
        f.sized(&speed(st, v), if st.cfg.bar.rate == Rate::Bits { "888.8 Mbps" } else { "88.8 MB/s" }, 12.5, 400, c.text);
        f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    let stats = st.stats_on(ctx.monitor);
    if stats.first() == Some(&i) {
        f.gap(EDGE);
        for i in stats {
            let Some((label, act)) = whole(st, ctx.monitor, i) else { continue };
            chunk(f, st, &label, detail(st, i), None, act, &mut |f| stat(f, st, i));
        }
        return f.gap(EDGE);
    }
    match i {
        Island::Pill => return pill(f, st, ctx),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        // It is there from the start, but not everybody has Steam.
        Island::Steam if st.steam.exe.is_empty() || st.cfg.steam.only_downloads && st.download.is_none() => return,
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(EDGE);
            if let Some(w) = st.weather.as_ref().filter(|_| st.cfg.status.shows(Symbol::Weather)) {
                chunk(f, st, tr("Weather"), degrees(st, w.temp), None, Act::Toggle(What::Weather), &mut |f| {
                    f.add(19.0, |ui, r| sky(ui, w.sky, w.day, r, 14.0));
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if let Some(l) = st.keyboard.layout() {
                chunk(f, st, tr("Keyboard language"), l.name.clone(), Some(l.name.clone()), Act::Open(What::Menu(Menu::Keyboard)), &mut |f| {
                    // As wide as the widest of them, so that the clock stays where it is.
                    let widest = st.keyboard.layouts.iter().map(|l| l.short.as_str()).max_by(|a, b| f.wide(a, 12.5, 600).total_cmp(&f.wide(b, 12.5, 600)));
                    f.sized(st.keyboard.sign.unwrap_or(&l.short), widest.unwrap_or(""), 12.5, 600, c.dim);
                });
            }
            let rings = if st.cfg.status.devices { rings(&st.net.devices) } else { vec![] };
            if !rings.is_empty() {
                let words: Vec<_> = rings.iter().map(|(d, v)| format!("{} {}", d.name, smooth_core::i18n::percent(*v))).collect();
                chunk(f, st, "Bluetooth", words.join(", "), Some(words.join(" · ")), Act::Toggle(What::Quick(Quick::Bluetooth)), &mut |f| {
                    for (n, (d, v)) in rings.iter().enumerate() {
                        f.gap(if n > 0 { 7.0 } else { 0.0 });
                        f.add(20.0, |ui, r| {
                            let col = device_color(*v, &c);
                            ui.p.ring(r.cx(), r.cy(), 9.0, 2.0, *v as f32 / 100.0, col, c.track);
                            ui.p.icon(device_glyph(d.kind), r, 9.0, col);
                        });
                    }
                });
            }
            // The sound and the battery have panels of their own.
            let mut shown = symbols(st);
            shown.retain(|s| matches!(s, Symbol::Microphone | Symbol::Camera | Symbol::Network));
            if !shown.is_empty() {
                let words: Vec<_> = shown.iter().filter_map(|s| says(st, *s)).collect();
                chunk(f, st, tr("Quick settings"), words.join(", "), Some(words.join(" · ")), Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                    for (n, s) in shown.iter().enumerate() {
                        f.gap(if n > 0 { 7.0 } else { 0.0 });
                        match s {
                            Symbol::Microphone => f.icon(g::MIC, 13.0, c.warn),
                            Symbol::Camera => f.icon(g::CAMERA, 13.0, c.good),
                            // Wi-Fi can stay on in airplane mode, and then nothing else would tell.
                            _ if st.net.flight => f.icon(g::AIRPLANE, 15.0, c.text),
                            _ => f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim }),
                        }
                    }
                });
            }
            if st.cfg.status.shows(Symbol::Sound) {
                chunk(f, st, tr("Sound"), percent(st.sound.volume), says(st, Symbol::Sound), Act::Toggle(What::Quick(Quick::Sound)), &mut |f| {
                    f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                });
            }
            if let Some(b) = st.battery.as_ref().filter(|_| st.cfg.status.shows(Symbol::Battery)) {
                chunk(f, st, tr("Power"), percent(b.percent as f32 / 100.0), says(st, Symbol::Battery), Act::Toggle(What::Quick(Quick::Power)), &mut |f| {
                    f.icon(battery_glyph(b), 17.0, battery_color(b, &c, c.text));
                    let number = match st.cfg.status.battery_percent {
                        Percentage::Always => true,
                        Percentage::Low => b.percent <= Status::LOW && !b.plugged,
                        Percentage::Never => false,
                    };
                    if number {
                        f.gap(3.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), &percent(1.0), 12.5, 400, c.dim);
                    }
                });
            }
            let date = st.bar_date(st.cfg.status.date);
            // With everything hidden there would be no island left to click on.
            let clock = st.cfg.status.shows(Symbol::Clock) || date.is_empty() && f.x == EDGE;
            if !clock && date.is_empty() {
                f.gap(EDGE);
                return;
            }
            let long = smooth_core::i18n::long_date(day);
            chunk(
                f,
                st,
                if st.cfg.home.in_place { tr("Calendar") } else { tr("Home") },
                format!("{long}, {}", st.clock(minutes(st.now))),
                Some(smooth_core::i18n::capital(&long)),
                Act::Toggle(if st.cfg.home.in_place { What::Calendar } else { What::Home }),
                &mut |f| {
                    let (time, like) = (st.bar_clock(st.now), st.bar_clock(20 * 3600));
                    if !clock {
                        return f.text(&date, 13.0, 400, c.dim);
                    }
                    if st.cfg.status.two_lines && !date.is_empty() {
                        let w = f.wide(&date, 11.0, 400).max(f.wide(&time, 12.5, 600)).max(f.wide(&like, 12.5, 600)).ceil() + 1.0;
                        return f.add(w, |ui, r| {
                            ui.center(&time, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.5, 600, c.text);
                            ui.center(&date, rect(r.x, r.cy() + 1.0, r.w, 14.0), 11.0, 400, c.dim);
                        });
                    }
                    if !date.is_empty() {
                        f.text(&date, 13.0, 400, c.dim);
                        f.gap(7.0);
                    }
                    f.sized(&time, &like, 13.5, 600, c.text);
                },
            );
            f.gap(EDGE);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
            f.gap(6.0);
            // As wide as with a digit after the point, which is not always there.
            const GB: u64 = 1 << 30;
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total / GB * GB + GB * 4 / 5), 12.5, 400, c.dim);
        }
        Island::Cpu | Island::Gpu => {
            let (v, all) = if i == Island::Cpu { (st.stats.cpu, &st.cpu) } else { (st.stats.gpu, &st.gpu) };
            if i == Island::Cpu {
                f.icon(g::CPU, 15.0, c.dim);
            } else {
                // There is no sign for it that everyone knows.
                f.text("GPU", 11.5, 600, c.dim);
            }
            f.gap(7.0);
            f.sized(&percent(v), &percent(1.0), 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = all.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), &percent(1.0), 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            traffic(f, st);
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            let t3_badge = st
                .agents
                .iter()
                .flatten()
                .find_map(|a| {
                    if a.phase.waits() {
                        Some(c.warn)
                    } else if a.phase == smooth_core::agents::Phase::Working {
                        Some(c.ink)
                    } else {
                        None
                    }
                })
                .or_else(|| st.t3_chat.sending.then_some(c.ink));
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                    if let Some(dot) = t3_badge {
                        ui.p.circle(r.right() - 2.0, r.y + 4.0, 3.6, dot);
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            let now = utc(st);
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                if cfg.detail == Detail::Accounts {
                    let mut part = false;
                    match cfg.rings {
                        Ring::Single => {
                            f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                            part = true;
                        }
                        Ring::Dual => {
                            let pair = p.dual(now);
                            f.add(24.0, |ui, r| match &pair {
                                Some((outer, Some(inner))) => {
                                    let (vo, vi) = (outer.used / 100.0, inner.used / 100.0);
                                    ui.p.ring(r.cx(), r.cy(), 10.0, 2.4, cfg.shown(vo), load_color(&c, vo), load_track(&c, vo));
                                    let inner_col = if vi > 0.8 { load_color(&c, vi) } else { c.accent.mix(c.text, 0.35) };
                                    ui.p.ring(r.cx(), r.cy(), 5.8, 2.2, cfg.shown(vi), inner_col, load_track(&c, vi));
                                }
                                _ => ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)),
                            });
                            part = true;
                        }
                        Ring::Off => {}
                    }
                    if cfg.logos {
                        if part {
                            f.gap(6.0);
                        }
                        f.add(16.0, |ui, r| super::widgets::ai_logo(ui, &p.maker, r.center(16.0, 16.0)));
                        part = true;
                    }
                    if cfg.names {
                        if part {
                            f.gap(if cfg.logos { 5.0 } else { 7.0 });
                        }
                        f.text(&p.name, 12.5, 400, c.dim);
                        part = true;
                    }
                    if cfg.numbers {
                        if part {
                            f.gap(if cfg.names || cfg.logos { 5.0 } else { 7.0 });
                        }
                        f.sized(&percent(shown), "88%", 13.0, 600, c.text);
                    }
                } else {
                    f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                    f.gap(7.0);
                    if cfg.detail == Detail::Names {
                        f.text(&p.name, 12.5, 400, c.dim);
                        f.gap(5.0);
                    }
                    f.sized(&percent(shown), "88%", 13.0, 600, c.text);
                }
            }
            if !any {
                f.icon(g::BOLT, 14.0, t3_badge.unwrap_or(c.dim));
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            } else if cfg.detail == Detail::Accounts && !cfg.numbers {
                f.gap(12.0);
                return;
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Steam => {
            // What Steam downloads right now is told in full; other work of its own is a ring.
            let game = super::steam::playing(st).filter(|_| !st.cfg.steam.only_downloads);
            let load = st.download.as_ref().filter(|p| !p.paused || game.is_none());
            // One name at a time, or the number would seem to belong to the other game.
            let game = game.filter(|_| load.is_none());
            if st.cfg.steam.only_downloads {
                f.icon(if load.is_some_and(|p| p.paused) { g::PAUSE } else { g::DOWNLOAD }, 14.0, c.dim);
            } else {
                f.add(22.0, super::steam::mark);
            }
            f.gap(8.0);
            if let Some(g) = game {
                // Some names are as long as the bar.
                let w = (f.sh.measure(&g.name, 13.0, 600, None).0.ceil() + 1.0).min(150.0);
                f.add(w, |ui, r| ui.text(&g.name, r, 13.0, 600, c.text));
            }
            if let Some(p) = load {
                let w = f.sh.measure(&p.name, 12.5, 400, None).0.ceil().min(130.0) + 1.0;
                f.add(w, |ui, r| ui.text(&p.name, r, 12.5, 400, c.dim));
                f.gap(9.0);
                f.add(64.0, |ui, r| {
                    let b = rect(r.x, r.cy() - 2.5, r.w, 5.0);
                    ui.p.fill(b, 2.5, c.track);
                    ui.p.fill(rect(b.x, b.y, (b.w * p.part()).max(5.0), b.h), 2.5, if p.paused { c.faint } else { c.accent });
                });
                f.gap(9.0);
                f.sized(&percent(p.part()), "88%", 13.0, 600, c.text);
            }
            match smooth_core::steam::current(&st.steam.games).filter(|_| game.is_none()) {
                _ if load.is_some() => {}
                Some((_, l)) => {
                    let col = if l.step == smooth_core::steam::Step::Paused { c.dim } else { c.accent };
                    f.add(18.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 7.5, 2.6, l.part, col, c.track));
                    f.gap(6.0);
                    f.sized(&percent(l.part), "88%", 13.0, 600, c.text);
                }
                None if game.is_none() => f.text("Steam", 13.0, 600, c.text),
                None => {}
            }
        }
        Island::Custom => {
            f.icon(g::BOLT, 14.0, c.dim);
            f.gap(8.0);
            match st.readings.iter().find(|r| r.ok) {
                Some(r) => {
                    f.text(&r.name, 12.5, 400, c.dim);
                    f.gap(6.0);
                    f.text(&format!("{}{}", r.value, if r.unit.is_empty() { String::new() } else { format!(" {}", r.unit) }), 13.0, 600, c.text);
                    let more = st.readings.iter().filter(|r| r.ok).count().saturating_sub(1);
                    if more > 0 {
                        f.gap(6.0);
                        f.text(&format!("+{more}"), 12.0, 400, c.faint);
                    }
                }
                None => f.text("Custom widgets", 12.5, 400, c.dim),
            }
        }
        Island::Batteries => {
            f.x = 0.0;
            let devices = st.device_batteries();
            if devices.is_empty() {
                f.add(H, |ui, r| ui.p.icon(g::BATTERY[0], r, 17.0, c.dim));
                return;
            }
            const PAD: f32 = 13.0;
            f.gap(PAD);
            for (i, d) in devices.iter().enumerate() {
                if i > 0 {
                    f.gap(12.0);
                }
                let col = if !d.live {
                    c.dim
                } else if d.percent.is_some_and(|p| p <= 15) && !d.charging {
                    c.bad
                } else {
                    c.text
                };
                f.add(16.0, |ui, r| ui.p.icon(device_battery_glyph(d), r, 16.0, col));
                let level = device_battery_text(d);
                if !level.is_empty() {
                    f.gap(4.0);
                    let w = f.sh.measure(&level, 13.0, 600, None).0.ceil();
                    f.add(w, |ui, r| ui.text(&level, r, 13.0, 600, col));
                }
                if d.charging {
                    f.gap(2.0);
                    f.add(11.0, |ui, r| ui.p.icon(g::BOLT, r, 11.0, c.ink));
                }
            }
            f.gap(PAD);
            return;
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match st.desktops.get(&ctx.monitor) {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let size = st.cfg.bar.icon_size;
    // Away from the edge of the screen, where the dots are.
    let up = if st.cfg.bar.edge == Edge::Top { -1.0 } else { 1.0 };
    let place = |r: Rect| rect(r.cx() - size / 2.0, r.cy() - size / 2.0 - up, size, size);
    let hug = |r: Rect| place(r).inset(-HUG, -HUG);
    // The corners of the highlight run along those of the island, which are around the same point.
    let round = super::radius(&What::Island(Island::Apps), H + swell(st).unwrap_or(0.0)) - below(st);
    // They touch, so that there is always one with the highlight.
    let spot = |r: Rect| r.center(SLOT, 34.0);
    f.gap(ends(st));
    f.add(SLOT, |ui, r| {
        let draw = if !st.cfg.look.logo.is_empty() { st.icon(&format!("{}{}", crate::icons::FACE, st.cfg.look.logo)).map(|b| Drawn::Icon(b, 1.0)).unwrap_or(Drawn::Mark) } else { Drawn::Mark };
        ui.out.sprites.push(Sprite { key: START.into(), r: place(r), draw, magnify: true });
        let s = ui.spot(spot(r), tr("Start"), round, Act::Toggle(What::Start));
        s.hug = Some(hug(r));
        s.alt = Act::Open(What::Menu(Menu::System));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(spot(r), &format!("{name}{open}"), round, Act::App(t.id.clone()));
            s.hug = Some(hug(r));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = st.cfg.bar.labels.then(|| name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let draw = match st.app_icon(&t.id) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: place(r), draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                let dot = (r.bottom() - below(st) / 2.0 - 1.7).min(r.bottom() - 4.2);
                let dot = if st.cfg.bar.edge == Edge::Top { r.y + r.bottom() - dot - 2.6 } else { dot };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, dot, w, 2.6), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.out.sprites.push(Sprite { key: "more:".into(), r: place(r), draw: Drawn::Glyph(g::MORE, if alert { c.warn } else { c.dim }), magnify: true });
            ui.spot(spot(r), tr("More apps"), round, Act::Toggle(What::Widget(Island::Apps))).hug = Some(hug(r));
        });
    }
    f.gap(ends(st));
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover
        .as_ref()
        .and_then(|c| c.2)
        .filter(|_| st.cfg.look.album_colour)
        .or_else(|| st.track.as_ref().is_some_and(|t| smooth_platform::media::is_spotify(&t.app)).then_some(smooth_core::color::rgb(0x1DB954)))
        .unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// Stable text width for the current song's pill. When lyrics are loaded, fits the
/// longest lines (up to a screen-proportional ceiling) so lines are not cut off at
/// 210 px and the pill does not resize from line to line.
fn media_text_width(st: &State, sh: &Shared, title: &str, artist: &str, screen_w: f32) -> f32 {
    let mut w = sh.measure(title, 13.0, 600, None).0;
    let max_w = (screen_w * 0.28).clamp(210.0, 380.0);
    let min_w = if st.track.as_ref().is_some_and(|t| t.can_shuffle || t.can_repeat) { 130.0 } else { 60.0 };
    if st.cfg.home.lyrics {
        if let Some((k, l)) = &st.lyrics {
            if *k == smooth_core::lyrics::key(artist, title) {
                w = w.max(sh.measure(artist, 11.5, 400, None).0);
                if !l.lines.is_empty() {
                    // Measure the 3 longest lines by byte length to catch the widest rendered line cheaply.
                    let mut top: [&str; 3] = [""; 3];
                    for (_, line) in &l.lines {
                        if let Some(min_idx) = top.iter().enumerate().min_by_key(|(_, s)| s.len()).map(|(i, _)| i) {
                            if line.len() > top[min_idx].len() {
                                top[min_idx] = line.as_str();
                            }
                        }
                    }
                    for line in top.into_iter().filter(|s| !s.is_empty()) {
                        w = w.max(sh.measure(line, 11.5, 400, None).0);
                    }
                } else if !l.plain.trim().is_empty() {
                    w = w.max(sh.measure(l.plain.trim(), 11.5, 400, None).0);
                }
                return (w.ceil() + 2.0).clamp(min_w, max_w);
            }
        }
    }
    let second = st.lyric().unwrap_or(artist);
    w = w.max(sh.measure(second, 11.5, 400, None).0);
    (w.ceil() + 2.0).clamp(min_w, 210.0)
}

fn pill(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    match st.pill(ctx.monitor) {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(EDGE);
            // As round as the end of the island.
            let round = f.h - EDGE * 2.0;
            f.add(round, |ui, r| match &st.cover {
                Some(k) => ui.p.image(&k.1, r.center(round, round), round / 2.0, 1.0),
                None => ui.picture(&IconRef::App(t.app.clone()), r.center(30.0, 30.0)),
            });
            f.gap(10.0);
            let how = st.cfg.home.beside;
            // Every line of a song has another length, and a pill that follows them all is never still.
            let shown = if st.cfg.home.lyrics && st.cfg.home.steady_lyrics { st.cfg.home.lyrics_width } else { media_text_width(st, f.sh, &t.title, &t.artist, ctx.w) };
            // The buttons that come with the pointer are for a pill that has none of its own.
            let alpha = if how == Beside::Wave { st.pill_btn_alpha.clamp(0.0, 1.0) } else { 0.0 };
            let content_x = 8.0 + 30.0 + 10.0;
            let cover_right = 8.0 + 30.0;
            let avail = shown + 14.0 + 26.0 + 16.0;
            let pill_right = content_x + avail;
            let clip_r = rect(cover_right + 2.0, 2.0, pill_right - cover_right - 6.0, f.h - 4.0);
            let travel = f.h;
            let text_off = -alpha * travel;
            let slides = alpha > 0.0 && alpha < 1.0;
            f.add(shown, |ui, r| {
                ui.p.moving = slides;
                if alpha < 0.99 {
                    let full = ui.p.measure(&t.title, 13.0, 600);
                    let second = st.lyric().unwrap_or(&t.artist);
                    let (title, artist) = if second.is_empty() { (r.offset(0.0, text_off), None) } else { (rect(r.x, 6.0 + text_off, r.w, 18.0), Some(rect(r.x, 23.0 + text_off, r.w, 16.0))) };
                    let style = Ui::style(13.0, 600, c.text, Align::Left);
                    if full > r.w && st.cfg.look.marquee && st.look.animations && alpha < 0.05 {
                        ui.out.marquee = Some((title, t.title.clone(), style));
                    } else {
                        ui.p.clip(clip_r);
                        ui.p.text(&t.title, title, style);
                        ui.p.unclip();
                    }
                    if let Some(a) = artist {
                        ui.p.clip(clip_r);
                        let sub = if st.lyric().is_some() { c.ink } else { c.dim };
                        ui.text(second, a, 11.5, 400, sub);
                        ui.p.unclip();
                    }
                }
                ui.p.moving = false;
            });
            if how == Beside::Playback && t.duration > 0.0 {
                let from = f.x - shown;
                let h = f.h;
                if let Some(ui) = &mut f.ui {
                    let b = rect(from, h - 5.5, shown, 2.5);
                    ui.p.fill(b, 1.25, c.track);
                    ui.p.fill(rect(b.x, b.y, (b.w * (t.now() / t.duration) as f32).max(2.5), b.h), 1.25, music_color(st));
                    if t.can_seek {
                        let v = (t.now() / t.duration) as f32;
                        ui.p.circle(b.x + b.w * v, b.cy(), 3.5, music_color(st).mix(c.text, 0.3));
                        // Taller than it looks, or it is hard to hit.
                        let s = ui.spot(rect(b.x, h - 14.0, b.w, 14.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
                        s.role = Role::Slider;
                        s.glow = None;
                        s.value = v;
                    }
                }
            }
            if how == Beside::Wave {
                f.gap(14.0);
                f.add(26.0, |ui, r| {
                    let wave_a = (1.0 - alpha * 1.6).clamp(0.0, 1.0);
                    if wave_a > 0.01 {
                        ui.out.wave = Some((r.center(26.0, 20.0), music_color(st).alpha(wave_a)));
                    }
                    if alpha > 0.01 || st.pill_hover {
                        use smooth_platform::media::{Cmd, Repeat};
                        let tint = music_color(st);
                        let (gl, l) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
                        let mut items: Vec<(char, &str, Cmd, Color, bool)> = Vec::with_capacity(5);
                        if t.can_shuffle {
                            items.push((g::SHUFFLE, "Shuffle", Cmd::Shuffle, if t.shuffle { tint } else { c.dim }, false));
                        }
                        items.push((g::PREV, tr("Previous"), Cmd::Prev, c.text, false));
                        items.push((gl, l, Cmd::Toggle, c.text, true));
                        items.push((g::NEXT, tr("Next"), Cmd::Next, c.text, false));
                        if t.can_repeat {
                            let rg = if t.repeat == Repeat::One { g::REPEAT_ONE } else { g::REPEAT };
                            let rl = if t.repeat == Repeat::One { "Repeat one" } else { "Repeat" };
                            let rc = if t.repeat != Repeat::Off { tint } else { c.dim };
                            items.push((rg, rl, Cmd::Repeat, rc, false));
                        }
                        // Edge-to-edge buttons slide up from below inside the pill clip so shifting
                        // between them glides the hover highlight without flickering.
                        let btn_w = 34.0;
                        let btn_h = 32.0;
                        let ctrl_w = btn_w * items.len() as f32;
                        let x0 = (cover_right + (pill_right - cover_right - ctrl_w) / 2.0).round();
                        let y_rest = (r.h - btn_h) / 2.0;
                        let btn_off = (1.0 - alpha) * travel;
                        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
                        ui.p.clip(clip_r);
                        ui.p.moving = slides;
                        for (idx, (glyph, label, cmd, col, is_play)) in items.into_iter().enumerate() {
                            let bx = x0 + idx as f32 * btn_w;
                            let br = rect(bx, y_rest + btn_off, btn_w, btn_h);
                            if is_play {
                                ui.p.circle(br.cx(), br.cy(), 15.0, col);
                                ui.p.icon(glyph, br, 13.5, ink);
                            } else {
                                let size = if matches!(cmd, Cmd::Shuffle | Cmd::Repeat) { 13.5 } else { 14.0 };
                                ui.p.icon(glyph, br, size, col);
                            }
                            if st.pill_hover {
                                ui.spot(rect(bx, y_rest, btn_w, btn_h), label, btn_h / 2.0, Act::Media(cmd));
                            }
                        }
                        ui.p.moving = false;
                        ui.p.unclip();
                    }
                });
                f.gap(16.0);
                return;
            }
            use smooth_platform::media::Cmd;
            f.gap(8.0);
            let toggle = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
            for (there, (glyph, label), cmd) in [(t.can_prev, (g::PREV, tr("Previous")), Cmd::Prev), (true, toggle, Cmd::Toggle), (t.can_next, (g::NEXT, tr("Next")), Cmd::Next)] {
                if there {
                    f.add(30.0, |ui, r| {
                        let r = r.center(30.0, 30.0);
                        ui.icon_button(r, glyph, label, Act::Media(cmd));
                    });
                }
            }
            f.gap(9.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let site = n.source.as_ref().map_or(0.0, |s| (f.sh.measure(s, 11.5, 400, None).0 + 10.0).min(165.0));
            let w = (f.sh.measure(&n.title, 13.5, 600, None).0 + site).max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(r.x, 11.0, r.w, 20.0), 13.5);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Keyboard => {
            let Some(l) = st.keyboard.layout() else { return };
            f.gap(16.0);
            f.icon(g::KEYBOARD, 16.0, c.dim);
            f.gap(11.0);
            let w = f.wide(&l.name, 13.5, 600).min(230.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&l.name, r, 13.5, 600, c.text));
            f.gap(18.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.ink);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    fn plain() -> smooth_platform::util::SystemLook {
        smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None }
    }
    #[test]
    fn the_battery_island_includes_every_reading() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1280.0, h: 800.0 };
        let mut devices = vec![Peripheral { name: "Headphones".into(), kind: battery::DeviceKind::Headset, percent: Some(30), live: true, ..Default::default() }];
        st.peripheral_batteries = Some(devices.clone());
        let (one, _) = size(&st, &sh, ctx, Island::Batteries);
        devices.push(Peripheral { name: "Mouse".into(), kind: battery::DeviceKind::Mouse, percent: Some(93), ..Default::default() });
        st.peripheral_batteries = Some(devices);
        let label = detail(&st, Island::Batteries);
        assert!(label.contains("Headphones") && label.contains("Mouse"));
        assert!(size(&st, &sh, ctx, Island::Batteries).0 > one + 20.0);
        assert_ne!(device_battery_glyph(&st.device_batteries()[0]), device_battery_glyph(&st.device_batteries()[1]));
    }

    #[test]
    fn device_battery_text_prefers_level_text_and_keeps_detail_fallback() {
        use super::*;
        let xinput = Peripheral { name: "Xbox".into(), kind: battery::DeviceKind::Gamepad, percent: Some(60), level: "Medium".into(), live: true, ..Default::default() };
        let empty = Peripheral { name: "Xbox".into(), kind: battery::DeviceKind::Gamepad, percent: Some(5), level: "Empty".into(), live: true, ..Default::default() };
        let detail_only = Peripheral { name: "Earbuds".into(), kind: battery::DeviceKind::Headset, detail: "L 40%, R 80%".into(), live: true, ..Default::default() };
        let numeric = Peripheral { name: "Mouse".into(), kind: battery::DeviceKind::Mouse, percent: Some(93), live: true, ..Default::default() };
        assert_eq!(device_battery_text(&xinput), "Medium");
        assert_eq!(device_battery_text(&empty), "Empty");
        assert_eq!(device_battery_text(&detail_only), "L 40%, R 80%");
        assert_eq!(device_battery_text(&numeric), "93%");
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.peripheral_batteries = Some(vec![xinput, detail_only]);
        assert_eq!(detail(&st, Island::Batteries), "Xbox · Medium, Earbuds · L 40%, R 80%");
    }

    #[test]
    fn a_magnified_icon_has_the_same_room_on_every_side() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let up = swell(&st).unwrap();
        let half = largest(&st) / 2.0;
        let beside = ends(&st) + SLOT / 2.0 - half;
        // It grows around its middle, which moves. At the top of the screen the island grows down instead of up.
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            let middle = H / 2.0 - 1.0 + growth(&st, 1.0).shift;
            let (top, bottom) = if edge == Edge::Bottom { (-up, H) } else { (0.0, H + up) };
            let (above, below) = (middle - half - top, bottom - middle - half);
            assert!((below - above).abs() < 0.01 && (below - beside).abs() <= 0.5, "{edge:?}: {above} {below} {beside}");
        }
        for size in 16..=32 {
            st.cfg.bar.icon_size = size as f32;
            assert!(swell(&st).unwrap() >= 0.0 && ends(&st) >= 4.0);
            // Next to each other, also when the pointer is between them.
            let g = growth(&st, 1.0);
            for x in [0.0, 7.0, 14.0, 21.0] {
                let both = st.cfg.bar.icon_size * (2.0 + g.of(x) + g.of(SLOT - x)) / 2.0;
                assert!(both <= SLOT + 0.01, "{size} at {x}: {both}");
            }
        }
        st.cfg.bar.swell = false;
        assert_eq!((swell(&st), ends(&st), growth(&st, 1.0).shift), (None, 5.0, 0.0));
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let st = State::new(Default::default(), plain());
        assert!(matches!(whole(&st, 0, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn a_limit_says_whether_it_is_used_or_left() {
        use super::*;
        let says = |count| limit(&Ai { count, ..Default::default() }, 62.0);
        assert_eq!((says(Count::Used), says(Count::Left)), ("62% used".into(), "38% left".into()));
    }

    #[test]
    fn a_meter_is_painted_again_only_when_it_says_something_else() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.stats.mem_total, st.stats.mem_used) = (32 << 30, 8 << 30);
        let was = meters(&st);
        st.stats.mem_used += 1000;
        assert_eq!(meters(&st), was);
        st.stats.mem_used += 1 << 30;
        let now = meters(&st);
        assert_ne!(now[0], was[0]);
        assert_eq!(now[1..], was[1..]);
    }

    #[test]
    fn the_island_says_only_what_it_shows() {
        use super::*;
        let mut st = State::new(Default::default(), plain());
        st.sound.volume = 0.4;
        let says = |st: &State| status(st).join(" · ");
        assert_eq!(says(&st), "Not connected · Volume 40%");
        st.battery = Some(smooth_platform::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(125) });
        assert_eq!(says(&st), "Not connected · Volume 40% · 78%, 2h 5m left");
        (st.battery, st.sound.muted) = (None, true);
        assert_eq!(says(&st), "Not connected · Muted");
        st.net.name = "Lighthouse".into();
        st.cfg.status.show(Symbol::Sound, false);
        assert_eq!((says(&st), opens_quick(&st)), ("Lighthouse".into(), true));
        st.net.flight = true;
        assert_eq!(says(&st), "Airplane mode Lighthouse");
        st.cfg.status.show(Symbol::Network, false);
        st.in_use.microphone = vec!["C:\\Recorder.exe".into()];
        assert_eq!((symbols(&st), opens_quick(&st)), (vec![Symbol::Microphone], false), "a program that listens does not do so for ever");
        assert_eq!(says(&st), "Recorder is listening");
        // With nothing left the time stays, or there would be nothing to point at.
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        st.cfg.status.date = smooth_core::config::DateShows::Off;
        st.cfg.status.hidden = vec![Symbol::Clock];
        let whole = size(&st, &sh, ctx, Island::Status).0;
        st.cfg.status.hidden = Symbol::ALL.to_vec();
        let time = size(&st, &sh, ctx, Island::Status).0;
        assert!(time > 40.0 && time < whole, "{time} {whole}");
    }
    #[test]
    fn a_battery_stands_out_when_something_is_up() {
        use super::*;
        let c = State::new(Default::default(), plain()).pal;
        let look = |percent, charging, plugged, saver| {
            let b = smooth_platform::power::Battery { percent, charging, plugged, saver, minutes: None };
            (battery_glyph(&b), battery_color(&b, &c, c.text))
        };
        assert_eq!(look(48, false, false, false), (g::BATTERY[5], c.text));
        assert_eq!(look(62, true, true, false), (g::CHARGING[6], c.good));
        assert_eq!(look(100, false, true, false), (g::CHARGING[10], c.text), "full and plugged in all day is no news");
        assert_eq!(look(18, false, false, true), (g::SAVER[2], c.warn));
        assert_eq!(look(8, false, false, true), (g::SAVER[1], c.bad), "nearly empty counts for more");
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }

    #[test]
    fn media_width_fits_song_lyrics_without_hover_shift() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.home.lyrics = true;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let long_line = "This is a much longer lyric line that used to get truncated";
        st.lyrics = Some((smooth_core::lyrics::key("Artist", "Song"), smooth_core::lyrics::Lyrics { lines: vec![(0.0, "Short".into()), (4.0, long_line.into())], plain: String::new() }));
        let w_rest = media_text_width(&st, &sh, "Song", "Artist", 1920.0);
        st.pill_hover = true;
        let w_hover = media_text_width(&st, &sh, "Song", "Artist", 1920.0);
        assert_eq!(w_rest, w_hover);
        assert!(w_rest > 210.0 && w_rest <= 380.0);
        st.lyrics = None;
        assert!(media_text_width(&st, &sh, "Song", "Artist", 1920.0) < 210.0);
    }
}
