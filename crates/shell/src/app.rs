//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::{self, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Backing, Beside, Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Seat, Shows, Symbol, Theme, Tile};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keyboard, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, SyncSender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const BATTERY_REFRESH: Duration = Duration::from_secs(30);
/// Milliseconds until the computer is measured again; `None` when nobody would see it. `looks`: how often it was since somebody could see it.
fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        // What is there may be old. The processor's load needs two looks.
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        // A game needs the computer more than the bar does.
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    /// The next second on the clock of the bar.
    Clock,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// Top notification island phase transition.
    NotifIsland,
    /// Is the glass of the bar ready to come back?
    BarReady,
    /// Is the glass of a notification ready?
    NotifReady,
    /// The pause was more than the gap between two songs.
    Song,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// The pointer has rested on the preview of a window.
    Peek,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    PeripheralBatteries,
    /// Switch night light, once the clicks have stopped.
    Night,
    /// Read the batteries of the devices with a ring.
    Devices,
    Weather,
    Calendars,
    Github,
    Limits,
    Widgets,
    Mouse,
    Download,
    Agents,
    Steam,
    /// Has somebody else changed the settings file?
    Reread,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Wallpaper,
    Glass,
    /// The sliders for the place and the size of the bar are at rest.
    Settled,
    /// A cover that was put down is at its place.
    Landed,
    /// A cover is still held over the same place.
    Aim,
    Display,
    Trim,
    /// The wheel has stopped on the bar of a song.
    Seek,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// The Start menu of Windows is there although the key is ours.
    Start,
    /// Has a program done something about the click on its message?
    Answer,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

const CONFIG: &str = "config.toml";
const TODOS: &str = "todos.json";
const OWN: &str = "events.json";
const STASH: &str = "stash.json";
const SCREEN: &str = "screen.json";
const HABITS: &str = "habits.json";

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub habits: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

/// Replace the pictures of the screens. Returns whether any of them changed.
fn replace_pictures(have: &mut HashMap<isize, Rc<Bitmap>>, new: Vec<(isize, os::image::Pixels)>) -> bool {
    let same = new.len() == have.len() && new.iter().all(|(id, p)| have.get(id).is_some_and(|b| (b.w, b.h) == (p.w, p.h) && b.bgra == p.bgra));
    if !same {
        *have = new.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
    }
    !same
}

/// About the batteries of Bluetooth devices.
struct Devices {
    /// Whether Windows tells about those that come and go.
    watched: bool,
    /// One has come since they were read.
    fresh: bool,
    /// When to read them again.
    next: Instant,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub keyboard: Option<Sender<keyboard::Ask>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub peripheral_batteries: SyncSender<()>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
    pub frames: jobs::Frames,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    /// How many times something of the network was switched on or off.
    pub switched: u32,
    /// Whether the audio thread keeps an eye on the microphones.
    microphones: bool,
    /// What the network thread keeps an eye on.
    watched: net::Watch,
    timers: Vec<(Tick, Instant)>,
    /// What to show if no other song follows.
    next_track: Option<media::Track>,
    pub unsaved: Unsaved,
    writer: store::Writer,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    raw_walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    batteries_due: Instant,
    pub dictation: Option<os::speech::Dictation>,
    /// The app whose message was clicked, and the window that was in front then.
    pub unanswered: Option<(String, isize)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Another program's file or text hangs on it, over our windows.
    pub dropping: bool,
    /// The list whose edge it is at.
    pub edge: Option<(isize, Slot)>,
    /// The window that is shown whole while pointing at its preview.
    pub peeked: Option<isize>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The wheel is moving through the song, which has not been told yet.
    pub seeking: bool,
    /// How large everything was when a slider was taken hold of.
    pub grab_scale: f32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    pill_anim: Option<(Instant, f32, f32)>,
    /// The frame of the last step of it, and when that was.
    pill_frame: (u64, Instant),
    /// Where a cover is held, from its middle.
    pub game_grip: (f32, f32),
    /// How fast the list goes on under it, and its last step.
    pub game_pull: f32,
    /// The place further away that it is held over, and since when.
    pub game_aim: Option<(usize, Instant)>,
    pub pull_frame: (u64, Instant),
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, those where a window reaches the bar, and those with a maximized window.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    maximized: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// When a panel with live glass was last open, or about to be.
    glass_used: Option<Instant>,
    /// When the computer was last measured.
    pub game: bool,
    /// Windows is in Xbox mode, which has no place for a taskbar.
    xbox: bool,
    visible: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    pub tray_click: Option<(usize, Instant)>,
    pub tray_hover: tray::Hover,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The Start menu of Windows; see `start`.
    pub theirs: crate::start::Theirs,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    /// Since when a notification waits for its picture.
    notif_since: Instant,
    /// One of our own events that was just written down, to scroll to.
    pub written: Option<usize>,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// Whether somebody listens to the changes of Steam already.
    steam_watched: bool,
    /// When the settings file was written that we know.
    config_at: Option<SystemTime>,
    devices: Devices,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Last Explorer `Taskband` pin snapshot, used to sync live Explorer "Pin to taskbar" changes.
    explorer_pins: Option<Vec<String>>,
    /// Last Windows 11 Start menu pin snapshot (`Export-StartLayout`), used to sync "Pin to Start".
    explorer_start_pins: Option<Vec<String>>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

/// The names of the apps that share a program with others, for `tasks::match_window`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

/// How long the last step was ago, if the monitor has come to another frame since. Whatever else happens in between must
/// not paint the same one twice.
pub fn new_frame(last: &mut (u64, Instant)) -> Option<Duration> {
    let (frame, now) = (smooth_compose::glass::FRAMES.load(Relaxed), Instant::now());
    let past = now.saturating_duration_since(last.1);
    if last.0 == frame && past < Duration::from_millis(40) {
        return None;
    }
    *last = (frame, now);
    Some(past)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        Config::renew(&file(CONFIG));
        let config_at = written(&file(CONFIG));
        let cfg = Config::load(&file(CONFIG));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file(TODOS));
        st.own = store::load(&file(OWN));
        st.stash = store::load(&file(STASH));
        st.screen = store::load(&file(SCREEN));
        st.habits = store::load(&file(HABITS));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        st.installed = crate::install::installed();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), link.post(|()| Msg::Device)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            keyboard: None,
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            peripheral_batteries: os::peripherals::start(link.post(Msg::PeripheralBatteries)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            frames: jobs::Frames::new(&link),
        };
        let writer = {
            let link = link.clone();
            store::Writer::new(move |p| link.send(Msg::NotSaved(p.to_path_buf())))
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            switched: 0,
            microphones: false,
            watched: Default::default(),
            timers: vec![],
            next_track: None,
            unsaved: Unsaved::default(),
            writer,
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            raw_walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            batteries_due: Instant::now(),
            dictation: None,
            unanswered: None,
            hover: None,
            edge: None,
            dropping: false,
            peeked: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            seeking: false,
            grab_scale: 1.0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            pill_anim: None,
            pill_frame: (0, Instant::now()),
            game_grip: (0.0, 0.0),
            game_pull: 0.0,
            game_aim: None,
            pull_frame: (0, Instant::now()),
            covered: vec![],
            reached: vec![],
            maximized: vec![],
            revealed: None,
            glass_used: None,
            game: false,
            xbox: false,
            visible: true,
            looks: 0,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            unpainted: 0,
            tray_click: None,
            tray_hover: Default::default(),
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            theirs: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            notif_since: Instant::now(),
            written: None,
            apps_at: None,
            apps_again: vec![],
            steam_watched: false,
            config_at,
            devices: Devices { watched: false, fresh: false, next: Instant::now() },
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            explorer_pins: None,
            explorer_start_pins: None,
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        wins::watch_xbox(a.link.post(Msg::Xbox));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        os::apps::watch_pins(a.link.post(Msg::Pins));
        os::apps::watch_start_pins(a.link.post(Msg::StartPins));
        os::wallpaper_engine::watch(a.link.post(|()| Msg::DesktopChanged));
        let _ = a.to.media.send(media::Cmd::PreferSpotify(a.st.cfg.home.prefer_spotify));
        os::files::watch(&util::data_dir(), a.link.post(|()| Msg::DataChanged));
        a.refresh_apps();
        a.follow_steam();
        os::wallpaper::watch(a.link.post(|()| Msg::DesktopChanged));
        a.wallpaper();
        if a.effective_material() == smooth_core::config::Material::Glass && a.st.cfg.look.glass != Glass::Solid {
            a.after(Tick::Glass, 16);
        }
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Widgets, Tick::Mouse, Tick::Download, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.look_at_keyboard();
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    /// Whether an open panel tells how far the song is.
    fn shows_song_time(&self) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home || p.what == What::Quick(Quick::Main) && self.st.cfg.home.in_quick)
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        self.step_pill();
        self.pull_list();
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            if dirty & topic::APPS != 0 {
                self.seats();
            }
        }
        if self.peeked.is_some_and(|h| !self.peek_panel_hovered() || !self.st.wins.iter().any(|w| w.hwnd == h)) {
            self.end_peek();
        }
        let now = Instant::now();
        if self.live_glass() {
            let opened = jobs::set_glass_areas(self.screens.iter().map(|s| (s.m.id, s.glass_areas(&self.st, now))).collect());
            if opened {
                // Nothing of it is on the screen before the next message, so it can start with the right picture.
                jobs::await_glass();
                while let Ok(m) = self.rx.try_recv() {
                    self.message(m);
                }
            }
        }
        // One step for each frame of the monitor, however many of them it has.
        let mut next = (self.pill_anim.is_some() || self.game_pull != 0.0).then(|| now + Duration::from_millis(6));
        let mut failed = std::collections::HashSet::new();
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
            failed.extend(s.failed_thumbs().iter().copied());
            let owed = s.owed();
            if owed != 0 {
                self.dirty |= owed;
                next = Some(now);
            }
        }
        if *self.st.thumb_failed.borrow() != failed {
            *self.st.thumb_failed.borrow_mut() = failed;
            self.dirty |= topic::VIEW;
        }
        if self.effective_material() == smooth_core::config::Material::Glass && self.st.cfg.look.glass == Glass::Live {
            let areas: Vec<_> = self.screens.iter().map(|s| (s.m.id, s.glass_areas(&self.st, now))).collect();
            if areas.iter().any(|a| a.1[1].is_some()) {
                self.glass_used = Some(now);
                if self.visible && !self.game && !jobs::glass_running() {
                    // Opened while the bar was hidden. It must not start with what was there the last time.
                    self.watch_glass();
                }
            }
            let opened = jobs::set_glass_areas(areas);
            if opened {
                // Nothing of it is on the screen before the next message, so it can start with the right picture.
                jobs::await_glass();
                while let Ok(m) = self.rx.try_recv() {
                    self.message(m);
                }
                if self.dirty != 0 {
                    next = Some(now);
                }
            }
        }
        if next.is_some_and(|t| t > now && t <= now + Duration::from_millis(8)) {
            self.to.frames.next();
        }
        // Scrolling paints on its own, without a refresh.
        self.fetch();
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        let mut whole = dirty == topic::ALL;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        let mut missing = std::collections::HashSet::new();
        for s in &self.screens {
            missing.extend(s.failed_thumbs().iter().copied());
        }
        if *self.st.thumb_failed.borrow() != missing {
            *self.st.thumb_failed.borrow_mut() = missing;
            self.dirty |= topic::VIEW;
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (false, true);
            for s in &mut self.screens {
                failed |= s.refresh(&self.st, self.motion, &self.shown, topic::ALL).is_err();
            }
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if let Some(i) = self.written.take().and_then(|k| self.st.agenda(self.st.day).iter().position(|e| e.4 == Some(k))) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal_event(cx, &what, i)
                });
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Load the pictures that were missing while painting.
    fn fetch(&mut self) {
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
    }

    /// Can one of these islands be seen on some screen? One that found no room there cannot. Next to a game it can, on
    /// another screen.
    fn shows(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && s.bar.iter().any(|b| which(b.0)))
    }
    /// Whether somebody may look at such an island now. Those that share a pill count, all of them.
    fn measured(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && self.st.cfg.bar.islands().any(|i| which(i) && self.st.chosen(i, s.m.id)))
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = Island::measures;
        if let Some(ms) = measure_every(self.measured(measured), widget.is_some_and(measured), self.game, self.looks) {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            self.looks = 0;
        }
        if self.wants_batteries() {
            self.at(Tick::PeripheralBatteries, self.batteries_due);
        } else {
            self.cancel(Tick::PeripheralBatteries);
        }
        if !(self.st.cfg.status.seconds && self.st.cfg.status.shows(Symbol::Clock) && self.shows(|i| i == Island::Status)) {
            self.cancel(Tick::Clock);
        } else if !self.waiting(Tick::Clock) {
            self.after(Tick::Clock, 0);
        }
        self.look_at_devices();
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        // The second hand: a running timer, or a song that is being looked at.
        let watched = self.shows_song_time();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if (watched || bar && self.st.cfg.home.beside == Beside::Playback && self.st.pill(self.st.main) == Pill::Media) && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.keyboard_until, self.st.song_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        // Also during a game: a screen that it covers shows no wave, and the others are still looked at.
        let dance = self.visible && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn wants_batteries(&self) -> bool {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        matches!(self.panel(), Some(What::Quick(Quick::Power) | What::Widget(Island::Batteries))) || bar && self.st.cfg.bar.zone(Island::Batteries).is_some()
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                let was_day = self.st.now.div_euclid(86_400);
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                if self.st.now.div_euclid(86_400) != was_day {
                    self.dirty |= topic::GITHUB;
                    if !self.st.cfg.feeds.github.is_empty() {
                        self.later(Tick::Github, 0);
                    }
                }
                self.power();
                self.look_at_keyboard();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECOND;
                // Right when the second changes, or the clock would now and then skip one.
                let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
                self.after(Tick::Clock, 1005 - into as u64);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                let lyrics_tick = self.st.cfg.home.lyrics && self.st.track.as_ref().is_some_and(|t| t.playing) && self.st.lyrics.is_some();
                if lyrics_tick {
                    self.after(Tick::Second, 500);
                }
                self.dirty |= topic::TIMER | if lyrics_tick || self.shows_song_time() || self.st.cfg.home.beside == Beside::Playback { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let disk_bar = self.measured(|i| i == Island::Disk);
                let shows = |i: Island| widget == Some(i) || self.measured(|x| x == i);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    gpu: shows(Island::Gpu),
                    // Also behind the other tab, so that it is there when that is turned to.
                    card: widget == Some(Island::Gpu),
                    top: [Island::Memory, Island::Cpu, Island::Gpu].into_iter().any(shows),
                    net_apps: widget == Some(Island::Network),
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Song => {
                let t = self.next_track.take();
                self.track(t);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::BarReady => self.aside(),
            Tick::NotifReady => {
                if jobs::top_ready() || self.notif_since.elapsed() > Duration::from_millis(300) {
                    for (toast, hold) in std::mem::take(&mut self.st.notif_waiting) {
                        self.drop_island(toast, hold);
                    }
                } else {
                    self.after(Tick::NotifReady, 12);
                }
            }
            Tick::NotifIsland => {
                let now = Instant::now();
                let speed = self.st.cfg.alerts.island_speed;
                self.st.notif_islands.retain_mut(|ni| {
                    if ni.until <= now {
                        if let Some((next, dur)) = ni.phase.next(ni.hold, speed) {
                            ni.phase = next;
                            ni.until = now + dur;
                            true
                        } else {
                            false
                        }
                    } else {
                        true
                    }
                });
                if let Some(at) = self.st.notif_islands.iter().map(|i| i.until).min() {
                    self.at(Tick::NotifIsland, at);
                } else {
                    self.look_around();
                }
                self.dirty |= topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
                self.seats();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                // Win+Shift+Arrow moves a window to another screen without a word.
                let own = self.screens.len() > 1 && self.st.cfg.bar.apps_on != AppsOn::Everywhere;
                if own && self.st.wins.iter().any(|w| wins::monitor_of(w.hwnd) != w.monitor) {
                    self.windows();
                }
                self.look_around();
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                if self.to.keyboard.is_some() {
                    // Over a program that runs as administrator no keys are heard.
                    self.look_at_keyboard();
                }
                self.after(Tick::Look, self.pause());
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                // A window may have come into the corner by now.
                self.look_around();
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Steam => {
                if self.st.cfg.bar.zone(Island::Steam).is_some() {
                    jobs::steam(&self.link);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Night => {
                if let Some(on) = self.st.night {
                    os::night::switch(on);
                }
                self.st.night = os::night::get();
                self.dirty |= topic::POWER;
            }
            Tick::Devices => {
                let _ = self.to.net.send(net::Cmd::Devices);
                // A headset only tells its battery some time after it has connected.
                let secs = if std::mem::take(&mut self.devices.fresh) { 15 } else { 600 };
                self.devices.next = Instant::now() + Duration::from_secs(secs);
                self.look_at_devices();
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    // On the bar it is looked at all the time.
                    let minutes = if self.st.cfg.bar.zone(Island::Github).is_some() { 15 } else { 60 };
                    self.after(Tick::Github, minutes * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.zone(Island::Ai).is_some() { 60_000 } else { 600_000 });
            }
            Tick::Widgets => {
                if !self.st.cfg.widgets.is_empty() && (self.st.cfg.bar.zone(Island::Custom).is_some() || self.panel() == Some(&What::Widget(Island::Custom))) {
                    jobs::widgets(&self.link, self.st.cfg.widgets.clone());
                    let mins = self.st.cfg.widgets.iter().map(|w| w.refresh_minutes).min().unwrap_or(15).max(5);
                    self.after(Tick::Widgets, mins as u64 * 60_000);
                }
            }
            Tick::PeripheralBatteries => {
                if self.wants_batteries() {
                    let now = Instant::now();
                    if now >= self.batteries_due + BATTERY_REFRESH && self.st.peripheral_batteries.take().is_some() {
                        self.dirty |= topic::PERIPHERALS;
                    }
                    let _ = self.to.peripheral_batteries.try_send(());
                    self.batteries_due = now + BATTERY_REFRESH;
                    self.at(Tick::PeripheralBatteries, self.batteries_due);
                }
            }
            Tick::Mouse => {
                if self.st.cfg.bar.mouse_battery {
                    jobs::mouse(&self.link);
                    self.after(Tick::Mouse, 5 * 60_000);
                } else {
                    self.st.mouse = None;
                    self.st.mouse_stale = false;
                }
            }
            // The answer asks for the next look.
            Tick::Download if self.st.cfg.bar.zone(Island::Steam).is_some() => jobs::download(&self.link),
            Tick::Download => (self.st.download, self.st.download_picture) = (None, None),
            Tick::Agents => {
                if self.st.t3_chat.copied.is_some_and(|(_, until)| Instant::now() >= until) {
                    self.st.t3_chat.copied = None;
                    self.dirty |= topic::T3CHAT;
                }
                let chat_open = self.panel() == Some(&What::Widget(Island::Ai)) && self.st.t3_chat.tab == AiTab::Chat;
                let chat_active = chat_open || self.st.t3_chat.sending;
                if self.st.cfg.alerts.agents != Agents::Off || chat_active {
                    let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                    if now != self.agents_at {
                        self.agents_at = now;
                        if self.st.cfg.alerts.agents != Agents::Off {
                            jobs::agents(&self.link);
                        }
                        if chat_active {
                            let target = if self.st.t3_chat.composing_new { None } else { self.st.t3_chat.active_thread.clone() };
                            jobs::t3_load(&self.link, target);
                        }
                    }
                    self.after(Tick::Agents, if chat_active { 450 } else { 2000 });
                } else {
                    (self.agents_at, self.st.agents) = (None, None);
                    self.dirty |= topic::APPS | topic::PILL | topic::T3CHAT;
                }
            }
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        crate::update::look(&self.link);
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Reread => self.reread(),
            Tick::Restyle => self.restyle(),
            Tick::Wallpaper => self.wallpaper(),
            Tick::Glass => self.watch_glass(),
            // Other windows make room once the bar has its size.
            Tick::Settled if matches!(self.grab, crate::input::Grab::Slide(..)) => self.after(Tick::Settled, 300),
            Tick::Settled => {
                self.fit_icons();
                self.reserve();
                self.look_around();
            }
            Tick::Aim => self.aim_game(),
            Tick::Landed => {
                if !matches!(self.grab, crate::input::Grab::Game(..)) {
                    self.st.lifted = None;
                    self.dirty |= topic::STEAM;
                }
            }
            Tick::Display => self.rebuild(),
            Tick::Seek => self.seek(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    if self.effective_material() != smooth_core::config::Material::Glass || self.game || !self.visible {
                        self.raw_walls.clear();
                        jobs::glass_from_scratch();
                        smooth_compose::liquid_gpu::LiquidGpu::trim_shared();
                    } else {
                        smooth_compose::liquid_gpu::LiquidGpu::rest();
                    }
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Start => self.replace_start(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.show(&id);
                }
            }
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let dark = util::all_dark();
                if std::mem::replace(&mut self.st.all_dark, dark) != dark {
                    self.dirty |= topic::POWER;
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.look_at_keyboard();
                // Ignore SPI_SETWORKAREA (0x2F) and wallpaper changes (0x14) so our own work-area
                // updates never bounce back into Tick::Display / reserve loops.
                if !matches!(what, 0x14 | 0x2F) {
                    self.after(Tick::Display, 400);
                }
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.device_came(3000);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.look_at_keyboard();
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.agents != Agents::Off {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Plan => {
                let _ = self.to.power.send(power::Pick::Refresh);
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save_now();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, at, files, text) => self.dropped(h, at, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        /// The title or the icon of a window is another one.
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        const LANGUAGE: u32 = 8;
        if code == LANGUAGE {
            return self.look_at_keyboard();
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            // Nothing of ours goes above what has just taken the whole screen: a game may lose it again over that.
            let full = wins::fullscreen(wins::foreground());
            for s in self.screens.iter().filter(|s| full != Some(s.m.id)) {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        // Some programs count in their title, many times a second. A window that is not known yet cannot wait: it may have
        // had no title until now.
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    /// How long until the next look at something that does not say when it changes. While nobody can see the screen that
    /// is seldom, but not never.
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    /// One has connected or left, or may have. See to it after `ms`.
    fn device_came(&mut self, ms: u64) {
        (self.devices.next, self.devices.fresh) = (Instant::now() + Duration::from_millis(ms), true);
        self.cancel(Tick::Devices);
        self.look_at_devices();
    }
    /// The rings for batteries hear at once who comes and goes. What is left in them is read now and then, while they are seen.
    fn look_at_devices(&mut self) {
        let on = self.st.cfg.status.devices && self.visible;
        if on != self.devices.watched {
            (self.devices.watched, self.devices.next) = (on, Instant::now());
            let _ = self.to.net.send(net::Cmd::WatchDevices(on));
        }
        if on && self.shows(|i| i == Island::Status) && !self.game {
            self.at(Tick::Devices, self.devices.next);
        } else {
            self.cancel(Tick::Devices);
        }
    }
    /// See what the window in front is typed into with, if anybody can see the answer.
    pub fn look_at_keyboard(&mut self) {
        let on = self.st.cfg.status.keyboard != Shows::Never && self.st.cfg.status.names_keyboard(&keyboard::ids());
        let seen = on && self.visible && !self.game;
        let two_ways = self.st.keyboard.layouts.iter().any(|l| smooth_core::keyboard::writes_two_ways(l.id));
        keys::LANGUAGE.store(seen as u8 + (seen && two_ways) as u8, Relaxed);
        if !on {
            if self.to.keyboard.take().is_some() {
                self.st.keyboard = Default::default();
                self.dirty |= topic::KEYBOARD;
            }
            return;
        }
        if seen {
            // Our menu has the keyboard only for a moment, and is about the window behind it.
            let window = if self.shown.menu.is_some() && self.before != 0 { self.before } else { wins::foreground() };
            self.ask_keyboard(keyboard::Ask::Look(window));
        }
    }
    fn ask_keyboard(&mut self, a: keyboard::Ask) {
        let to = self.to.keyboard.get_or_insert_with(|| keyboard::start(self.link.post(Msg::Keyboard)));
        let _ = to.send(a);
    }
    /// Let a window type with another layout.
    pub fn type_with(&mut self, window: isize, id: isize) {
        self.ask_keyboard(keyboard::Ask::Choose(window, id));
    }
    /// The next one for the window in front, or the one before.
    pub fn next_layout(&mut self, by: i32) {
        self.ask_keyboard(keyboard::Ask::Next(wins::foreground(), by));
    }
    fn typed_with(&mut self, now: keyboard::Now) {
        let was = std::mem::replace(&mut self.st.keyboard, now);
        let now = &self.st.keyboard;
        // Another window may well have another language. That is no news, only a change is.
        if self.st.cfg.status.keyboard_pill && was.id != 0 && was.id != now.id && was.window == now.window {
            self.st.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
            let name = now.layout().map_or(String::new(), |l| l.name.clone());
            crate::uia::announce(self, &name);
        }
        if self.st.keyboard.refused {
            self.say(tr("Keyboard language"), tr("That did not work"));
        }
        self.dirty |= topic::KEYBOARD;
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// Tell Windows where the icon of each window is, unless its own taskbar is there to say so.
    fn seats(&self) {
        if self.run.trial || !self.st.cfg.general.replace_taskbar {
            return win::seats(vec![]);
        }
        let on = |w: &wins::Win| self.screens.iter().find(|s| s.m.id == w.monitor).or(self.screens.first());
        let of = |w: &wins::Win| on(w).map(|s| (w.hwnd, s.seat(&self.st, self.st.owner.get(&w.hwnd).map_or("", |o| o))));
        win::seats(self.st.wins.iter().filter_map(of).collect());
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 || wins::is_desktop(h) || wins::shell_overlay(h) {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    fn track(&mut self, t: Option<media::Track>) {
        let st = &mut self.st;
        match t.as_ref().and_then(|t| t.cover.as_ref()) {
            Some(p) if st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, p)) => {}
            Some(p) => {
                let tint = smooth_core::color::accent(&p.rgba());
                st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
            }
            None => st.cover = None,
        }
        if let Some(d) = st.song_news(t.as_ref()) {
            st.song_until = Some(Instant::now() + d);
            for s in &self.screens {
                s.land(Island::Pill, self.motion);
            }
        }
        // The player goes on telling where it is while somebody chooses another place.
        let moving = self.seeking || matches!(self.grab, crate::input::Grab::Slide(Slide::Seek, ..));
        let held = st.track.as_ref().filter(|_| moving).map(|o| (o.title.clone(), o.position, o.at));
        st.track = t;
        if let (Some(t), Some((title, position, at))) = (&mut st.track, held) {
            if t.title == title {
                (t.position, t.at) = (position, at);
            } else {
                self.seeking = false;
            }
        }
        if let Some(t) = &st.track {
            if st.cfg.home.lyrics && !t.title.is_empty() {
                let key = smooth_core::lyrics::key(&t.artist, &t.title);
                if st.lyrics.as_ref().map(|(k, _)| k) != Some(&key) {
                    st.lyrics = None;
                    if let Some(url) = smooth_core::lyrics::query_url(&t.title, &t.artist, t.duration) {
                        jobs::lyrics(&self.link, key, url);
                    }
                }
            }
            if t.playing && st.cfg.home.lyrics {
                self.after(Tick::Second, 500);
            }
        } else {
            st.lyrics = None;
        }
        self.dirty |= topic::MEDIA;
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                if st.between_songs(t.as_ref(), self.shown.panel.is_some()) {
                    self.next_track = t;
                    self.after(Tick::Song, 350);
                } else {
                    self.cancel(Tick::Song);
                    self.track(t);
                }
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            // One connection is reported many times.
            Msg::Device => self.device_came(1500),
            Msg::Net(mut n) => {
                if n.switched != self.switched {
                    n.keep_switches(&st.net);
                }
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::PeripheralBatteries(devices) => {
                if st.peripheral_batteries.as_ref() != Some(&devices) {
                    st.peripheral_batteries = Some(devices);
                    self.dirty |= topic::PERIPHERALS;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Xbox(on) => {
                if self.xbox != on {
                    self.xbox = on;
                    self.reserve();
                    self.look_around();
                }
            }
            // It may still be on its way when nobody wants to know any more.
            Msg::Keyboard(now) if self.to.keyboard.is_some() => self.typed_with(now),
            Msg::Keyboard(_) => {}
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::NotSaved(p) => self.not_saved(&p),
            Msg::Windows(wins::Change::List) => {
                jobs::glass_stir();
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Foreground) => {
                jobs::glass_stir();
                self.tray_foreground(false);
                self.replace_start();
                self.look_at_keyboard();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Drag(on)) => jobs::glass_drag(on),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top, card, net_apps) => {
                if card.is_some() {
                    st.card = card;
                }
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.gpu.push_back(s.gpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.gpu.len() > 60 {
                    st.gpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    // Their pictures are loaded before the list is opened.
                    t.iter().for_each(|p| drop(st.icon(&p.exe)));
                    st.top = t;
                }
                if let Some(n) = net_apps {
                    st.net_apps = n;
                }
                // The curve of the processor always moves on, and a panel shows more than the bar.
                self.dirty |= if st.cfg.bar.stats_together || matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_))) {
                    topic::STATS
                } else {
                    views::bar::meters(st).iter().zip(&was).filter(|(now, was)| now != was).fold(topic::CPU, |all, (m, _)| all | m.0)
                };
            }
            Msg::MemoryCleaned(res) => {
                st.cleaning_memory = false;
                st.stats.mem_used = res.mem_used;
                st.stats.mem_total = res.mem_total;
                self.dirty |= topic::STATS;
                let msg = if res.freed > 0 { format!("Freed {}", crate::ui::bytes(res.freed)) } else { "Already optimized".to_string() };
                self.say("Memory cleaned", &msg);
                self.after(Tick::Stats, 100);
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Clicked { id, app, front, told } => self.clicked(id, &app, front, told),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                // A cover that was looked at again is mostly the same, and then there is nothing to draw.
                if crate::icons::of_game(&k) && st.icons.borrow().get(&k).is_some_and(|b| b.as_ref().map(|b| &b.bgra) == p.as_ref().map(|p| &p.bgra)) {
                    return;
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                // Before Windows knew a new app there was at best the icon of its window to be had. The first list
                // is no news, though: only what could not be found comes again.
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::Steam(l) => {
                if st.steam != l {
                    st.steam = l;
                    self.dirty |= topic::STEAM;
                    self.see_games();
                }
                self.fetch_covers(false);
            }
            // During a download there are many of these, and one look a second is enough.
            Msg::SteamChanged => {
                if st.cfg.bar.zone(Island::Steam).is_some() && !self.waiting(Tick::Steam) {
                    self.after(Tick::Steam, 1000);
                }
            }
            // Whoever writes may not be done yet.
            Msg::DataChanged => self.after(Tick::Reread, 300),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                let raw_new: Vec<String> = v.iter().map(|p| p.id.clone()).collect();
                let prev_explorer = self.explorer_pins.replace(raw_new);
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                // Sync newly added/removed Explorer right-click "Pin to taskbar" changes into custom pins.
                if let (Some(prev), Some(mut cur)) = (prev_explorer, self.st.cfg.bar.pins.clone()) {
                    let apps: Vec<(&str, &str)> = self.st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                    let shared = shared(&self.st.apps);
                    let mend_one = |id: &str| smooth_core::tasks::mend(&[id.to_string()], &self.st.shortcuts, &apps, &shared).into_iter().next().unwrap_or_else(|| id.to_string());
                    let prev_mended: Vec<String> = smooth_core::tasks::mend(&prev, &self.st.shortcuts, &apps, &shared);
                    let now_mended: Vec<String> = self.st.taskbar_pins.clone();
                    let mut changed = false;
                    let mut last_added = String::new();
                    for id in &now_mended {
                        if !prev_mended.contains(id) && !cur.contains(id) {
                            let m = mend_one(id);
                            if !cur.contains(&m) {
                                last_added = self.st.app_name(&m);
                                cur.push(m);
                                changed = true;
                            }
                        }
                    }
                    for id in &prev_mended {
                        if !now_mended.contains(id) {
                            let before = cur.len();
                            cur.retain(|x| x != id);
                            changed |= cur.len() != before;
                        }
                    }
                    if changed {
                        self.set(|c| c.bar.pins = Some(cur));
                        if !last_added.is_empty() {
                            self.say(tr("Pin to the bar"), &last_added);
                        }
                    }
                }
                self.windows();
            }
            Msg::StartPins(v) => {
                // Resolve each StartLayout entry (AUMID or `.lnk`) into Smooth's canonical app ID.
                let resolved: Vec<String> = v
                    .iter()
                    .filter_map(|raw| {
                        if raw.contains(":\\") {
                            os::apps::resolve_pin(raw, &self.st.apps)
                        } else {
                            self.st.apps.iter().find(|a| a.id.eq_ignore_ascii_case(raw)).map(|a| a.id.clone()).or_else(|| Some(raw.clone()))
                        }
                    })
                    .collect();
                let prev = self.explorer_start_pins.replace(resolved.clone());
                if let Some(prev) = prev {
                    let mut cur = crate::views::start::pinned(&self.st).to_vec();
                    let mut changed = false;
                    let mut last_added = String::new();
                    for id in &resolved {
                        if !prev.iter().any(|p| p.eq_ignore_ascii_case(id)) && !cur.iter().any(|p| p.eq_ignore_ascii_case(id)) {
                            last_added = self.st.app_name(id);
                            cur.push(id.clone());
                            changed = true;
                        }
                    }
                    for id in &prev {
                        if !resolved.iter().any(|p| p.eq_ignore_ascii_case(id)) {
                            let before = cur.len();
                            cur.retain(|p| !p.eq_ignore_ascii_case(id));
                            changed |= cur.len() != before;
                        }
                    }
                    if changed {
                        self.set(|c| c.bar.start_pins = Some(cur));
                        if !last_added.is_empty() {
                            self.say(tr("Pin to Start"), &last_added);
                        }
                    }
                }
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(|f| crate::search::file_hit_for(&q, f)));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(turn, _) if !jobs::WEATHER.counts(turn) => {}
            Msg::Towns(turn, _) if !jobs::TOWNS.counts(turn) => {}
            Msg::Events(turn, _) if !jobs::CALENDARS.counts(turn) => {}
            Msg::Github(turn, _) if !jobs::GITHUB.counts(turn) => {}
            Msg::Weather(_, w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(_, v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(_, v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(_, v) => {
                if st.github != v {
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
            }
            Msg::Lyrics(key, found) => {
                let current = st.track.as_ref().map(|t| smooth_core::lyrics::key(&t.artist, &t.title));
                if current.as_deref() == Some(key.as_str()) {
                    st.lyrics = found.map(|l| (key, l));
                    self.dirty |= topic::MEDIA;
                    if st.lyrics.is_some() && st.track.as_ref().is_some_and(|t| t.playing) {
                        self.after(Tick::Second, 500);
                    }
                }
            }
            Msg::Readings(v) => {
                st.readings = v;
                self.dirty |= topic::ALL;
            }
            Msg::Download(p, picture) => {
                match picture {
                    Some(p) if st.download_picture.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) => {}
                    p => st.download_picture = p.map(|p| (p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()))),
                }
                if st.download.as_ref().map(|s| s.app) != p.as_ref().map(|s| s.app) {
                    st.download_speeds.clear();
                }
                if let Some(p) = p.as_ref().filter(|p| p.speed > 0.0) {
                    st.download_speeds.push_back(p.speed as f32);
                    if st.download_speeds.len() > 90 {
                        st.download_speeds.pop_front();
                    }
                }
                if st.download != p || p.is_some() {
                    st.download = p;
                    self.dirty |= topic::STEAM;
                }
                let seen = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                self.after(Tick::Download, if self.st.download.is_some() && seen { 2000 } else { 6000 });
            }
            Msg::Mouse(m) => {
                match m {
                    Some(m) => {
                        st.mouse = Some(m);
                        st.mouse_stale = false;
                    }
                    None => {
                        if st.mouse.is_some() {
                            st.mouse_stale = true;
                        }
                    }
                }
                self.dirty |= topic::CLOCK;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                    self.dirty |= topic::T3CHAT;
                }
            }
            Msg::T3Snapshot { threads, projects, providers, thread_id, messages, server_online } => {
                st.t3_chat.threads = threads;
                st.t3_chat.projects = projects;
                st.t3_chat.providers = providers;
                st.t3_chat.server_online = server_online;
                if st.t3_chat.new_project.is_none() {
                    st.t3_chat.new_project = st.t3_chat.projects.first().map(|p| p.id.clone());
                }
                if !st.t3_chat.composing_new {
                    let changed_thread = st.t3_chat.active_thread != thread_id;
                    st.t3_chat.active_thread = thread_id;
                    if !st.t3_chat.sending || changed_thread || messages.len() >= st.t3_chat.messages.len() {
                        st.t3_chat.messages = messages;
                    }
                }
                self.dirty |= topic::T3CHAT | topic::VIEW;
            }
            Msg::T3Sent(res) => {
                st.t3_chat.sending = false;
                match res {
                    Ok(Some(new_id)) => {
                        st.t3_chat.composing_new = false;
                        st.t3_chat.active_thread = Some(new_id.clone());
                        st.t3_chat.error = None;
                        self.agents_at = None;
                        jobs::t3_load(&self.link, Some(new_id));
                        self.after(Tick::Agents, 350);
                    }
                    Ok(None) => {
                        st.t3_chat.error = None;
                        self.agents_at = None;
                        jobs::t3_load(&self.link, st.t3_chat.active_thread.clone());
                        self.after(Tick::Agents, 350);
                    }
                    Err(e) => {
                        st.t3_chat.error = Some(e);
                    }
                }
                self.dirty |= topic::T3CHAT | topic::VIEW;
            }
            Msg::T3Captured(path) => {
                if let Some(p) = path {
                    st.t3_chat.attached_shot = Some(p);
                    st.t3_chat.error = None;
                } else {
                    st.t3_chat.error = Some("The screen could not be captured".into());
                }
                self.dirty |= topic::T3CHAT;
            }
            Msg::T3Speech(ev) => {
                use os::speech::Event as SE;
                match ev {
                    SE::Started => {
                        st.t3_chat.listening = true;
                        st.t3_chat.error = None;
                    }
                    SE::Partial(partial) => {
                        st.t3_chat.partial_speech = partial;
                    }
                    SE::Final(phrase) => {
                        let clean = phrase.trim();
                        if !clean.is_empty() {
                            let tb = st.drafts.entry(Field::T3Chat).or_default();
                            if !tb.text.is_empty() && !tb.text.ends_with(' ') {
                                tb.insert(" ");
                            }
                            tb.insert(clean);
                            self.dirty |= topic::EDIT;
                        }
                        st.t3_chat.partial_speech.clear();
                    }
                    SE::Stopped => {
                        st.t3_chat.listening = false;
                        st.t3_chat.partial_speech.clear();
                        self.dictation = None;
                    }
                    SE::Error(err) => {
                        st.t3_chat.listening = false;
                        st.t3_chat.partial_speech.clear();
                        st.t3_chat.error = Some(err);
                        self.dictation = None;
                    }
                }
                self.dirty |= topic::T3CHAT;
            }
            Msg::Wallpaper(small, accent, blurred, raw) => {
                let other = replace_pictures(&mut st.desktops, small);
                // What the live glass has drawn over the unblurred ones is no longer true.
                let glass = replace_pictures(&mut self.walls, blurred) | !raw.is_empty();
                self.raw_walls = raw.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                jobs::glass_from_scratch();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                if other {
                    self.dirty |= topic::WALL;
                }
            }
            Msg::GlassFrame(pieces) => {
                jobs::glass_frame_done();
                if self.effective_material() != smooth_core::config::Material::Glass || self.st.cfg.look.glass == Glass::Solid {
                    return;
                }
                for jobs::GlassPiece { screen: id, at, p } in pieces {
                    let Some(s) = self.screens.iter_mut().find(|s| s.m.id == id) else { continue };
                    let Some(at) = at else {
                        let bmp = Bitmap::new(p.w, p.h, p.bgra);
                        s.update_glass(&bmp, None);
                        self.raw_walls.insert(id, bmp);
                        continue;
                    };
                    let Some(wall) = self.raw_walls.get(&id).filter(|b| (b.w as i32, b.h as i32) == (s.m.w, s.m.h)).cloned() else { continue };
                    if s.awaited.is_some_and(|a| !a.1) && s.glass_areas(&self.st, Instant::now())[0].is_some_and(|a| smooth_core::live::holds(at, a)) {
                        s.awaited = s.awaited.map(|a| (a.0, true));
                    }
                    if smooth_compose::liquid_gpu::LiquidGpu::patch(&wall, at, &p.bgra) {
                        s.update_glass(&wall, Some(at));
                    } else {
                        // Without a graphics card the glass reads the picture itself.
                        let mut all = wall.bgra.clone();
                        let (w, n) = (wall.w as usize, at.2 as usize * 4);
                        for (r, line) in p.bgra.chunks_exact(n).enumerate() {
                            let to = ((at.1 as usize + r) * w + at.0 as usize) * 4;
                            all[to..to + n].copy_from_slice(line);
                        }
                        let bmp = Bitmap::new(wall.w, wall.h, all);
                        s.update_glass(&bmp, None);
                        self.raw_walls.insert(id, bmp);
                    }
                }
            }
            Msg::DesktopChanged => {
                self.after(Tick::Wallpaper, 150);
                if self.st.cfg.bar.wallpaper_engine {
                    jobs::wallpapers(&self.link, true);
                }
            }
            Msg::Wallpapers(v, active, recent, installed, running) => {
                st.wallpapers = v;
                st.wall_active = active;
                st.wall_recent = recent;
                st.wall_engine = installed;
                st.wall_engine_running = running;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => {
                if id == "__logo__" {
                    self.st.icons.borrow_mut().remove(&format!("{}{path}", crate::icons::FACE));
                    self.st.wanted.borrow_mut().remove(&format!("{}{path}", crate::icons::FACE));
                    self.set(move |c| c.look.logo = path.clone());
                } else {
                    self.set(move |c| {
                        c.bar.icons.insert(id.clone(), path.clone());
                    });
                }
            }
            Msg::Kept(Ok(())) => self.say(tr("The settings are saved"), ""),
            Msg::Kept(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Loaded(None) => self.say(tr("That did not work"), tr("This file does not hold settings of Smooth")),
            Msg::Loaded(Some(new)) => {
                self.set(|c| *c = Config { general: smooth_core::config::General { welcomed: c.general.welcomed, ..new.general.clone() }, ..*new });
                self.say(tr("The settings are loaded"), "");
            }
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            _ => None,
        };
        let picked = Color::parse(&cfg.look.accent);
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = match picked {
            Some(c) => Palette::picked(dark, c, cfg.look.tint),
            None => Palette::new(dark, accent, cfg.look.tint),
        };
        if crate::icons::LIGHT.swap(!dark, Relaxed) == dark {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.tray_pictures();
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    fn effective_material(&self) -> smooth_core::config::Material {
        if self.st.force_blur {
            smooth_core::config::Material::Blur
        } else {
            self.st.cfg.look.material
        }
    }
    fn prune_glass_and_ram(&mut self) {
        self.cancel(Tick::Glass);
        jobs::set_glass_target(&self.link, false, false, vec![], vec![]);
        self.raw_walls.clear();
        jobs::glass_from_scratch();
        smooth_compose::liquid_gpu::LiquidGpu::trim_shared();
        self.thin_out();
        self.gfx.trim();
        util::give_back();
    }
    fn sync_fullscreen_material(&mut self) {
        let want = self.st.cfg.games.blur_in_fullscreen && self.st.cfg.look.material == smooth_core::config::Material::Glass && (self.game || !self.covered.is_empty());
        if want == self.st.force_blur {
            return;
        }
        self.st.force_blur = want;
        if want {
            self.prune_glass_and_ram();
            self.restyle();
        } else {
            self.wallpaper();
            self.restyle();
            if self.st.cfg.look.glass != Glass::Solid {
                self.later(Tick::Glass, 16);
            }
        }
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        let liquid = self.effective_material() == smooth_core::config::Material::Glass;
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let raw = self.raw_walls.get(&s.m.id).filter(|_| liquid && !solid);
            let _ = s.restyle(&self.st, self.motion, solid, wall, raw);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let need_raw = self.effective_material() == smooth_core::config::Material::Glass && self.st.cfg.look.glass != Glass::Solid;
        let glass = self.wallpaper_glass();
        let coords = |n| self.screens.iter().take(n).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect();
        // The accent colour needs the main screen only.
        let n = if glass || self.st.cfg.bar.zone(Island::Wallpaper).is_some() { self.screens.len() } else { 1 };
        let raw = if need_raw { coords(self.screens.len()) } else { vec![] };
        jobs::wallpaper(&self.link, coords(n), glass.then_some(self.st.cfg.look.blur as usize), raw);
    }

    /// The screens that get a bar. Notes on the way which ones there are to choose from.
    fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let displays = Display::list(&all, &util::monitor_names());
        if self.st.displays != displays {
            self.st.displays = displays;
            self.dirty = topic::ALL;
        }
        match self.run.screens {
            0 => self.with_bar(&self.st.cfg).into_iter().map(|n| all[n].clone()).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn with_bar(&self, c: &Config) -> Vec<usize> {
        c.bar.bars(&self.st.displays.iter().map(|d| d.key.as_str()).collect::<Vec<_>>())
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        // A game that changes the resolution brings us here while it has the screen.
        let full = wins::fullscreen(wins::foreground());
        for m in self.monitors() {
            let game = self.game && taken(full.as_slice(), m.id);
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m, full == Some(m.id), game)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.st.bars = self.screens.iter().map(|s| s.m.id).collect();
        self.fit_icons();
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Pictures as fine as the largest bar needs them.
    fn fit_icons(&mut self) {
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        let fine = self.screens.iter().map(|s| (s.scale * 100.0).round() as i32).max().unwrap_or(100);
        if crate::icons::FINE.swap(fine, Relaxed) != fine {
            self.st.icons.borrow_mut().retain(|k, _| !crate::icons::of_game(k));
        }
        self.fetch_covers(false);
        self.dirty |= topic::VIEW;
    }
    /// Everything takes on another size where it is, as fast as a slider asks for it.
    fn rescale(&mut self) {
        let mut done = true;
        for s in &mut self.screens {
            done &= s.rescale(&self.st).is_ok();
        }
        if !done {
            return self.start_over();
        }
        self.restyle();
        self.later(Tick::Settled, 300);
    }
    /// What has changed is on the screen before anything else happens.
    pub fn repaint(&mut self) {
        let dirty = std::mem::take(&mut self.dirty);
        self.refresh(dirty);
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        self.end_peek();
        (self.shown, self.hover, self.edge, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None, None);
        self.st.pill_hover = false;
        self.st.pill_btn_alpha = 0.0;
        self.pill_anim = None;
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            self.tray_hover.end();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        // Nothing else tells that a window was maximised by its button. A hidden bar at the top has to know it too, to
        // leave the window in front its buttons.
        let follow = |h: Hide| h == Hide::Covered || h == Hide::Always && c.bar.edge == Edge::Top;
        wins::FOLLOW.store(c.bar.backing == Backing::Filled || self.screens.iter().any(|s| follow(self.st.hide_on(s.m.id))), Relaxed);
        let on = c.bar.reserve_space && c.general.replace_taskbar && !self.run.trial && !self.xbox;
        for s in &mut self.screens {
            s.reserve(&self.st, on && self.st.hide_on(s.m.id) == Hide::Never);
        }
    }

    /// Read the library of Steam and hear of its changes, once somebody wants to see it.
    fn follow_steam(&mut self) {
        if !self.st.cfg.bar.zone(Island::Steam).is_some() {
            return;
        }
        if !std::mem::replace(&mut self.steam_watched, true) {
            os::steam::watch(self.link.post(|()| Msg::SteamChanged));
        }
        self.after(Tick::Steam, 0);
    }
    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Which games are being played now.
    /// The covers that the Steam panel opens with, on the screen that shows most of them.
    pub fn first_covers(&self) -> Vec<String> {
        if !self.st.cfg.bar.zone(Island::Steam).is_some() {
            return vec![];
        }
        self.screens.iter().map(|s| crate::views::steam::first(&self.st, s.ctx)).max_by_key(|v| v.len()).unwrap_or_default()
    }
    /// Have them there before anybody opens it. With `again` also those that are, as Steam or the user may have changed them.
    fn fetch_covers(&mut self, again: bool) {
        for k in self.first_covers() {
            let there = self.st.icons.borrow().contains_key(&k);
            if !there {
                self.st.icons.borrow_mut().insert(k.clone(), None);
            }
            if !there || again {
                self.to.loader.load(k, None);
            }
        }
    }
    fn see_games(&mut self) {
        let exes: Vec<&str> = self.st.wins.iter().map(|w| w.exe.as_str()).collect();
        let playing = self.st.steam.playing(&exes);
        if playing != self.st.playing {
            self.st.playing = playing;
            self.dirty |= topic::STEAM;
        }
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let all = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for (w, _) in &all {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let id = own.unwrap_or_else(|| {
                let app = match smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared) {
                    Some(i) => apps[i].0,
                    // A pinned program that is not in the app list goes by its path.
                    None if !w.exe.is_empty() => &w.exe,
                    None => &w.aumid,
                };
                smooth_core::tasks::pinned_as(app, &pins, &st.shortcuts).to_string()
            });
            owner.insert(w.hwnd, id);
        }
        let left_out = smooth_core::tasks::left_out(all.iter().map(|(w, aside)| (owner[&w.hwnd].as_str(), *aside)));
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        let list: Vec<wins::Win> = all.into_iter().filter(|(w, aside)| smooth_core::tasks::shown(&owner[&w.hwnd], *aside, &st.cfg.bar.always_show)).map(|w| w.0).collect();
        // From here on the others do not exist.
        owner.retain(|h, _| list.iter().any(|w| w.hwnd == *h));
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        if left_out != st.left_out {
            // The settings list them.
            st.left_out = left_out;
            self.dirty |= topic::VIEW;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.see_games();
        self.recent.retain(|h| wins::exists(*h));
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        // Nor is there anything left when all apps have room on the bar again.
        if self.panel() == Some(&What::Widget(Island::Apps)) {
            let sh = &self.gfx.shared;
            if self.screens.iter().any(|s| s.m.id == self.st.monitor && !crate::layout::more_apps(&self.st, sh, s.ctx)) {
                self.close(!self.soft);
            }
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        let mut maximized: Vec<isize> = vec![];
        let on_desktop = wins::is_desktop(front);
        let behind = wins::behind_desktop();
        self.reached.clear();
        for s in &self.screens {
            let desk_here = on_desktop && wins::desktop_covers_monitor(front, s.m.id);
            let reaches = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide_on(s.m.id) == Hide::Covered && !desk_here && in_sight(&self.st.wins, &behind).any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = in_sight(&self.st.wins, &behind).find(|w| w.monitor == s.m.id).map(|w| w.hwnd);
            let front_covered = !behind.contains(&front) && wins::fullscreen(front) == Some(s.m.id);
            let top_covered = !desk_here && top.is_some_and(|h| !wins::desktop_above(h) && wins::fullscreen(h) == Some(s.m.id));
            if self.xbox || front_covered || top_covered {
                covered.push(s.m.id);
            } else if self.st.wins.iter().any(|w| w.monitor == s.m.id && !w.minimized && !wins::desktop_above(w.hwnd) && wins::maximized(w.hwnd, s.m.id)) {
                // Rely on actual Z-order (`desktop_above`) instead of `desk_here`, so clicking the empty
                // taskbar space (which focuses Explorer's Shell_TrayWnd) doesn't fade the backdrop back.
                maximized.push(s.m.id);
            }
        }
        for s in &mut self.screens {
            // What is full screen has no bar next to it.
            let filled = self.st.cfg.bar.backing == Backing::Filled && !covered.contains(&s.m.id) && self.st.wins.iter().any(|w| !w.minimized && wins::fills(w.hwnd, s.m.id));
            if std::mem::replace(&mut s.filled, filled) != filled {
                self.dirty |= topic::VIEW;
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            self.xbox || wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        let changed = game != self.game;
        if changed {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        for s in &mut self.screens {
            let top = self.st.cfg.bar.edge == Edge::Top && self.st.hide_on(s.m.id) != Hide::Never;
            let on = top && self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.corner()));
            s.spare(&self.st, on);
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.maximized = maximized;
        self.sync_fullscreen_material();
        let moved = std::mem::replace(&mut self.covered, covered) != self.covered;
        if self.game || changed || moved {
            self.leave_to_game();
        }
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = if self.game { taken(&self.covered, id) } else { self.covered.contains(&id) };
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::CLOCK;
            }
            let s = &self.screens[n];
            let away = full || self.st.hide_on(id) == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let island = self.st.notif_islands.iter().any(|i| !full && i.shows_on(id));
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || island || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full, id == self.st.main),
            });
            if s.side != side {
                let back = matches!((s.side, side), (Side::Gone | Side::Panel, Side::Here | Side::Pill) | (Side::Pill, Side::Here)) && self.live_glass();
                if back {
                    self.expect_bar(id);
                    // A panel does not wait: it brings its own picture.
                    let ready = self.screens[n].awaited.is_none_or(|(since, got)| got || since.elapsed() > Duration::from_millis(250));
                    if !ready && panel.is_none() && !menu {
                        self.after(Tick::BarReady, 12);
                        continue;
                    }
                }
                self.screens[n].awaited = None;
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                if let Some(wall) = self.raw_walls.get(&id).filter(|_| back).cloned() {
                    // What is on its glass is from before it left.
                    self.screens[n].update_glass(&wall, None);
                }
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
        self.sync_maximized_shade(false);
    }
    fn sync_maximized_shade(&mut self, instant: bool) {
        let base = self.st.cfg.bar.maximized_shade.clamp(0.0, 1.0);
        for s in &mut self.screens {
            let on = base > 0.001 && s.side == Side::Here && !self.covered.contains(&s.m.id) && self.maximized.contains(&s.m.id);
            s.set_maximized_shade(if on { base } else { 0.0 }, self.motion, instant);
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool, main: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        let toast = !st.cfg.alerts.island && st.toast.as_ref().is_some_and(|t| t.until > now);
        let song = st.track.is_some() && st.song_until.is_some_and(|t| t > now);
        let typing = st.keyboard_until.is_some_and(|t| t > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || typing || main && (toast || code || song))
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0)) && !s.spares(self.pointer().0)
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < (72.0 + self.st.cfg.bar.distance) * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        // What is open already stays where it is.
        let at = self.shown.panel.as_ref().filter(|p| p.what == what && monitor.is_none_or(|m| m == p.monitor)).and_then(|p| p.at);
        self.open_in(what, monitor, from, at)
    }
    /// `at`: the island it opens in, if not the usual one.
    pub fn open_in(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>, at: Option<Island>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            _ if at.is_some() => at.unwrap(),
            What::Widget(i) => self.st.host(*i, monitor),
            What::Weather | What::Calendar | What::Quick(_) => Island::Status,
            What::Start if crate::overlay::floats(&self.st, &what) => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !crate::overlay::floats(&self.st, &what) {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = &crate::views::bar::button_of(&self.st, &what);
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)), at });
        // Before the keyboard: a hidden window cannot have it.
        self.leave_to_game();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        if fresh {
            if what == What::Start {
                self.theirs.opened();
            }
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        // Choosing the page that is there already ends a search for a setting.
        if fresh || was || matches!(what, What::Settings(_)) {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from, at: None });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Say which of the tiles are being looked at. Nobody reads anything for the others.
    fn watch(&mut self, panel: Option<&What>) {
        let main = matches!(panel, Some(What::Quick(Quick::Main)));
        let has = |t| main && self.st.cfg.quick.tiles.contains(&t);
        let microphones = has(Tile::Microphones);
        let net = net::Watch { hotspot: has(Tile::Hotspot), vpn: has(Tile::Vpn) || matches!(panel, Some(What::Quick(Quick::Vpn))) };
        if std::mem::replace(&mut self.microphones, microphones) != microphones {
            let _ = self.to.audio.send(audio::Cmd::WatchMicrophones(microphones));
        }
        if std::mem::replace(&mut self.watched, net) != net {
            let _ = self.to.net.send(net::Cmd::Watch(net));
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.watch(Some(w));
        self.st.mixer = false;
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.st.can_hibernate = util::session::can_hibernate();
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Calendar => {
                self.st.month |= *w == What::Calendar;
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        self.st.all_dark = util::all_dark();
                        // Until it is written down, our own change is the newer one.
                        if !self.waiting(Tick::Night) {
                            self.st.night = os::night::get();
                        }
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        // The tile names the one that is connected.
                        let _ = self.to.net.send(net::Cmd::Devices);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link, self.st.cfg.bar.wallpaper_engine),
            What::Widget(Island::Ai) => {
                self.after(Tick::Limits, 0);
                let here = self.st.cfg.ai.chat && smooth_platform::agents::installed();
                if !here {
                    self.st.t3_chat.tab = AiTab::Limits;
                } else if !self.st.t3_chat.picked {
                    self.st.t3_chat.tab = AiTab::Chat;
                }
                if self.st.t3_chat.tab == AiTab::Chat {
                    let target = if self.st.t3_chat.composing_new { None } else { self.st.t3_chat.active_thread.clone() };
                    jobs::t3_load(&self.link, target);
                    self.after(Tick::Agents, 450);
                    self.set_field(Some(Field::T3Chat));
                }
            }
            What::Widget(Island::Steam) => {
                // Steam may have fetched a cover since it was looked for.
                self.st.icons.borrow_mut().retain(|k, b| b.is_some() || !crate::icons::of_game(k));
                self.fetch_covers(true);
                self.after(Tick::Steam, 0);
            }
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network) => {
                self.st.net_apps.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.st.drafts.remove(&Field::Find);
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                let hex = smooth_core::color::Color::parse(&c.look.accent).unwrap_or(self.st.accent).hex().to_uppercase();
                self.st.drafts.insert(Field::AccentHex, TextBox::new(&hex));
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    pub fn stop_dictation(&mut self) {
        if let Some(d) = self.dictation.take() {
            d.stop();
        }
        if self.st.t3_chat.listening || !self.st.t3_chat.partial_speech.is_empty() {
            self.st.t3_chat.listening = false;
            self.st.t3_chat.partial_speech.clear();
            self.dirty |= topic::T3CHAT;
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.end_peek();
        self.stop_dictation();
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        match p.what {
            What::Switcher => self.clear_switch(),
            What::Start => self.theirs.closed(),
            _ => {}
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        self.st.only = None;
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.watch(None);
        self.show_focus(None);
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        self.leave_to_game();
    }
    /// On the screen of a game nothing of ours takes clicks, unless it was called there. The bar on another screen
    /// still does: a click that went through it would hit whatever is behind, and take the game's screen for nothing.
    fn leave_to_game(&self) {
        for s in &self.screens {
            let called = !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.monitor == s.m.id);
            s.vanish(self.game && !called && taken(&self.covered, s.m.id));
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open, self.st.wifi_forget) = (None, None, None);
        self.st.wifi_show = false;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.shown.panel.is_none() || self.soft {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        if what == What::Menu(Menu::Power) {
            self.st.can_hibernate = util::session::can_hibernate();
        }
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0), at: None });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && p.what.same(w))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                self.hush_shots();
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        if again && n.tray.is_some() && self.st.toast.as_ref().is_some_and(|t| self.st.same_message(&n, &t.note)) {
            // Windows was faster, but only the program itself says who wants to know about a click.
            self.st.toast.as_mut().unwrap().note.tray = n.tray.clone();
        }
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        if self.st.cfg.alerts.sound && !self.quiet() {
            notify::play_sound();
        }
        if n.link.is_none() && n.words.is_some() && !n.aumid.is_empty() {
            let (aumid, app) = (n.aumid.clone(), self.st.sender(&n));
            util::thread("prepare", move || {
                notify::prepare(&aumid, &app);
            });
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.island && !self.quiet() {
            self.show_island(Toast { note: n, until: Instant::now() + secs, to: To::Sender }, secs);
            return;
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            link: None,
            words: None,
            source: None,
            tray: None,
        };
        crate::uia::announce(self, &format!("{title} {body}"));
        if self.st.cfg.alerts.island {
            self.show_island(Toast { note: n, until: Instant::now() + secs, to: To::Sender }, secs);
        } else {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// Live glass needs a picture of what is behind it first, or it would start with an old one.
    pub fn show_island(&mut self, toast: Toast, hold: Duration) {
        let live = self.live_glass();
        if !live || self.st.notif_waiting.is_empty() && !self.st.notif_islands.is_empty() {
            return self.drop_island(toast, hold);
        }
        if self.st.notif_waiting.is_empty() {
            self.notif_since = Instant::now();
            self.after(Tick::NotifReady, 12);
            self.after(Tick::Glass, 0);
        }
        self.st.notif_waiting.push((toast, hold));
    }
    fn live_glass(&self) -> bool {
        self.effective_material() == smooth_core::config::Material::Glass && self.st.cfg.look.glass == Glass::Live
    }
    /// Have what is behind the glass looked at for as long as there is any to be seen, and look into that again soon.
    fn watch_glass(&mut self) {
        if self.effective_material() == smooth_core::config::Material::Glass && self.st.cfg.look.glass != Glass::Solid {
            let live = self.visible && !self.game;
            let live_apps = self.st.cfg.look.glass == Glass::Live;
            let coords: Vec<_> = {
                for s in &mut self.screens {
                    // The pointer touched the edge and went away again.
                    s.awaited = s.awaited.filter(|a| a.0.elapsed() < Duration::from_millis(1500));
                }
                let told = !self.st.notif_waiting.is_empty();
                let soon = self.glass_used.is_some_and(|t| t.elapsed() < jobs::PANEL_LINGER);
                self.screens.iter().filter(|s| s.side != Side::Gone || s.awaited.is_some() || told || soon).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect()
            };
            let exclude: Vec<isize> = self.screens.iter().map(|s| s.show).collect();
            jobs::set_glass_target(&self.link, live && !coords.is_empty(), live_apps, coords, exclude);
            self.after(Tick::Glass, 500);
        } else {
            jobs::set_glass_target(&self.link, false, false, vec![], vec![]);
        }
    }
    /// A panel is about to open. With the bar hidden nobody looks behind the glass, and it takes a moment to begin.
    pub fn expect_panel(&mut self) {
        if self.live_glass() {
            self.glass_used = Some(Instant::now());
            jobs::glass_soon();
            self.watch_glass();
        }
    }
    /// The bar is about to come back. Nobody has looked behind it since it left, so have that done now.
    pub fn expect_bar(&mut self, monitor: isize) {
        if !self.live_glass() {
            return;
        }
        if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == monitor && s.side != Side::Here && s.awaited.is_none()) {
            s.awaited = Some((Instant::now(), false));
            self.after(Tick::Glass, 0);
        }
    }
    fn drop_island(&mut self, toast: Toast, hold: Duration) {
        use smooth_core::config::IslandScreen;
        use smooth_core::island::{Phase, SpeedProfile, MAX_STACK};
        let monitor = match self.st.cfg.alerts.island_screen {
            IslandScreen::Main => Some(self.st.main),
            IslandScreen::Cursor => {
                let (x, y) = self.pointer();
                Some(util::monitor_at(x, y))
            }
            IslandScreen::All => None,
        };
        let now = Instant::now();
        let profile = SpeedProfile::of(self.st.cfg.alerts.island_speed);
        // Any currently dropping island smoothly expands as it shifts down into the stack.
        for existing in &mut self.st.notif_islands {
            if existing.phase == Phase::DropIn {
                existing.phase = Phase::Expanded;
                existing.until = now + existing.hold;
            }
        }
        self.st.notif_seq += 1;
        let seq = self.st.notif_seq;
        let (phase, until) = if self.motion.reduced { (Phase::Expanded, now + hold) } else { (Phase::DropIn, now + profile.drop_in) };
        self.st.notif_islands.insert(0, NotifIsland { toast, phase, until, hold, monitor, seq });
        // Collapse anything pushed past the max stack height.
        let mut live = 0usize;
        for ni in &mut self.st.notif_islands {
            if matches!(ni.phase, Phase::DropIn | Phase::Expanded) {
                live += 1;
                if live > MAX_STACK {
                    ni.phase = Phase::Collapse;
                    ni.until = now + profile.collapse;
                }
            }
        }
        self.schedule_island_tick();
        self.look_around();
        self.dirty |= topic::NOTES;
    }
    /// Smoothly fade the pill's hover-only music controls in or out.
    pub fn set_pill_hover(&mut self, on: bool) {
        // With buttons that are always there, none have to come.
        let on = on && self.st.cfg.home.beside == Beside::Wave;
        if on == self.st.pill_hover {
            return;
        }
        self.st.pill_hover = on;
        let to = if on { 1.0 } else { 0.0 };
        if self.motion.reduced || self.st.pill(self.st.main) != Pill::Media {
            self.pill_anim = None;
            self.st.pill_btn_alpha = to;
            if self.st.pill(self.st.main) == Pill::Media {
                self.dirty |= topic::PILL;
            }
            return;
        }
        self.pill_anim = Some((Instant::now(), self.st.pill_btn_alpha, to));
    }
    /// The buttons and the title change places a little further.
    fn step_pill(&mut self) {
        const TIME: f32 = 0.22;
        let Some((start, from, to)) = self.pill_anim else { return };
        if new_frame(&mut self.pill_frame).is_none() {
            return;
        }
        let t = (start.elapsed().as_secs_f32() / TIME).min(1.0);
        self.st.pill_btn_alpha = to + (from - to) * (1.0 - t).powi(3);
        if t >= 1.0 {
            self.pill_anim = None;
        }
        if self.st.pill(self.st.main) == Pill::Media {
            self.dirty |= topic::PILL;
        }
    }
    fn schedule_island_tick(&mut self) {
        self.cancel(Tick::NotifIsland);
        if let Some(at) = self.st.notif_islands.iter().map(|i| i.until).min() {
            self.at(Tick::NotifIsland, at);
        }
    }
    pub fn dismiss_island_seq(&mut self, seq: u64) {
        use smooth_core::island::{Phase, SpeedProfile};
        let profile = SpeedProfile::of(self.st.cfg.alerts.island_speed);
        if self.motion.reduced {
            self.st.notif_islands.retain(|i| i.seq != seq);
            self.schedule_island_tick();
            if self.st.notif_islands.is_empty() {
                self.look_around();
            }
        } else if let Some(ni) = self.st.notif_islands.iter_mut().find(|i| i.seq == seq) {
            if matches!(ni.phase, Phase::DropIn | Phase::Expanded) {
                ni.phase = Phase::Collapse;
                ni.until = Instant::now() + profile.collapse;
                self.schedule_island_tick();
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn dismiss_all_islands(&mut self) {
        let seqs: Vec<u64> = self.st.notif_islands.iter().map(|i| i.seq).collect();
        for seq in seqs {
            self.dismiss_island_seq(seq);
        }
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        self.make_way(0);
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
        self.make_way(0);
    }
    /// What a tray icon opens may lie where the bar is, and not all of it stays on top by itself. The bar goes below it, but
    /// not below a window that is there to stay.
    fn make_way(&mut self, front: isize) {
        let menu = self.tray_menu.as_ref().filter(|m| m.focus == MenuFocus::App && !wins::stays(front));
        for s in &mut self.screens {
            s.make_way(if menu.is_some_and(|m| m.input == s.input) { front } else { 0 });
        }
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
                self.make_way(front);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    /// Programs draw them for the taskbar of Windows, and some only in black.
    fn tray_pictures(&self) {
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with("tray:"));
        for (i, t) in self.st.tray.iter().enumerate() {
            let b = t.image.as_ref().map(|p| {
                let lit = self.st.pal.dark.then(|| os::image::for_dark(p)).flatten();
                Bitmap::new(p.w, p.h, lit.map_or_else(|| p.bgra.clone(), |l| l.bgra))
            });
            icons.insert(format!("tray:{i}"), b);
        }
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                // Without words of its own, an icon goes by the name of its program.
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    let id = self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default());
                    i.tip = self.st.app_name(&id);
                }
                self.st.tray = v;
                self.tray_pictures();
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body, icon } => {
                // Its icon may be one from before we started, which nobody told us about.
                let id = self.st.app_of(util::process_path(tray::window_pid(hwnd)).unwrap_or_default());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None, source: None, tray: icon, words: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
        if self.st.cfg.general.updates {
            // The only start there is when this was switched on after the program had started.
            self.later(Tick::Update, LOOK);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            let mut stripped_was = was.look.clone();
            stripped_was.glass_refraction = now.look.glass_refraction;
            stripped_was.glass_depth = now.look.glass_depth;
            stripped_was.glass_dispersion = now.look.glass_dispersion;
            stripped_was.glass_frost = now.look.glass_frost;
            stripped_was.glass_light_angle = now.look.glass_light_angle;
            stripped_was.glass_light_intensity = now.look.glass_light_intensity;
            stripped_was.glass_splay = now.look.glass_splay;
            stripped_was.glass_border = now.look.glass_border;
            let liquid_only = was.general.language == now.general.language && stripped_was == now.look && self.effective_material() == smooth_core::config::Material::Glass;
            let mut no_accent_was = was.look.clone();
            no_accent_was.accent = now.look.accent.clone();
            let accent_only = was.general.language == now.general.language && no_accent_was == now.look;
            if liquid_only {
                let liq = smooth_compose::Liquid {
                    refraction: now.look.glass_refraction,
                    depth: now.look.glass_depth,
                    dispersion: now.look.glass_dispersion,
                    frost: now.look.glass_frost,
                    light_angle: now.look.glass_light_angle,
                    light_intensity: now.look.glass_light_intensity,
                    splay: now.look.glass_splay,
                    border: now.look.glass_border,
                };
                for s in &mut self.screens {
                    s.update_liquid(liq);
                }
                self.dirty |= topic::VIEW;
            } else if accent_only {
                // Update accent palette live without tearing down/rebuilding Glass layers or backdrops.
                self.look();
                self.dirty = topic::ALL;
            } else {
                if was.look.font != now.look.font {
                    self.gfx.shared.set_family(&now.look.font);
                }
                self.look();
                if was.look.glass != now.look.glass || was.look.material != now.look.material {
                    self.sync_fullscreen_material();
                    self.wallpaper();
                    if self.effective_material() == smooth_core::config::Material::Glass && now.look.glass != Glass::Solid {
                        self.later(Tick::Glass, 16);
                    } else {
                        self.prune_glass_and_ram();
                    }
                } else if was.look.blur != now.look.blur && self.wallpaper_glass() {
                    self.after(Tick::Wallpaper, 60);
                }
                self.after(Tick::Restyle, 25);
            }
        }
        if was.games.blur_in_fullscreen != now.games.blur_in_fullscreen {
            self.sync_fullscreen_material();
        }
        if (was.bar.maximized_shade - now.bar.maximized_shade).abs() > f32::EPSILON {
            self.sync_maximized_shade(true);
        }
        if was.home.prefer_spotify != now.home.prefer_spotify {
            let _ = self.to.media.send(media::Cmd::PreferSpotify(now.home.prefer_spotify));
        }
        if was.bar.edge != now.bar.edge || self.with_bar(&was) != self.with_bar(&now) {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        } else if was.general.size != now.general.size {
            self.rescale();
        }
        let g = |c: &Config| {
            let g = &c.general;
            let hides: Vec<Hide> = self.st.displays.iter().map(|d| c.bar.hide_on(&d.key)).collect();
            (hides, g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.backing)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            // What is still on its way is about the town before.
            jobs::WEATHER.next();
            jobs::TOWNS.next();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            jobs::CALENDARS.next();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.status.keyboard != now.status.keyboard {
            self.look_at_keyboard();
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if now.alerts.island && !was.alerts.island {
            self.say(tr("Notification island"), tr("Notifications now appear here"));
        } else if !now.alerts.island && was.alerts.island {
            self.st.notif_islands.clear();
            self.st.notif_waiting.clear();
            self.cancel(Tick::NotifIsland);
            self.look_around();
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.widgets != now.widgets || (was.bar.order != now.bar.order && now.bar.zone(Island::Custom).is_some()) {
            self.after(Tick::Widgets, 0);
        }
        if was.bar.order != now.bar.order && now.bar.zone(Island::Steam).is_some() != was.bar.zone(Island::Steam).is_some() {
            self.after(Tick::Download, 0);
        }
        if was.bar.mouse_battery != now.bar.mouse_battery {
            self.after(Tick::Mouse, 0);
        }
        if was.bar.wallpaper_engine != now.bar.wallpaper_engine {
            self.st.wall_tab = WallTab::All;
            jobs::wallpapers(&self.link, now.bar.wallpaper_engine);
        }
        if was.home.lyrics != now.home.lyrics {
            self.st.lyrics = None;
            if now.home.lyrics {
                if let Some(t) = &self.st.track {
                    if !t.title.is_empty() {
                        let key = smooth_core::lyrics::key(&t.artist, &t.title);
                        if let Some(url) = smooth_core::lyrics::query_url(&t.title, &t.artist, t.duration) {
                            jobs::lyrics(&self.link, key, url);
                        }
                    }
                }
            }
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            jobs::GITHUB.next();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.bar.always_show != now.bar.always_show {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if now.bar.zone(Island::Disk).is_some() && (was.bar.zone(Island::Disk).is_none() || was.bar.disk != now.bar.disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.order != now.bar.order && !was.bar.zone(Island::Steam).is_some() {
            self.follow_steam();
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.swell != now.bar.swell || was.bar.icon_size != now.bar.icon_size || was.look.logo != now.look.logo {
            self.after(Tick::Restyle, 0);
        }
        if now.bar.zone(Island::Wallpaper).is_some() && was.bar.zone(Island::Wallpaper).is_none() {
            self.wallpaper();
        }
        self.dirty = topic::ALL;
    }

    /// Take over what somebody else wrote into the settings file, and leave the file as it is. What was changed in the program
    /// and is not written yet comes first.
    fn reread(&mut self) {
        let path = file(CONFIG);
        if self.unsaved.config || written(&path) == self.config_at {
            return;
        }
        // Not what is about to be replaced by our own newer one.
        self.writer.finish();
        let at = written(&path);
        if at.is_none() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return self.after(Tick::Reread, 1000) };
        self.config_at = at;
        if let Some(c) = Config::changed(&text) {
            self.set(|now| *now = c);
            self.unsaved.config = false;
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let (st, to) = (&self.st, &self.writer);
        let mut ok = true;
        if u.config {
            ok &= st.cfg.text().and_then(|t| to.write(file(CONFIG), t.into_bytes())).is_ok();
        }
        if u.todos {
            ok &= to.save(file(TODOS), &st.todos).is_ok();
        }
        if u.own {
            ok &= to.save(file(OWN), &st.own).is_ok();
        }
        if u.stash {
            ok &= to.save(file(STASH), &st.stash).is_ok();
        }
        if u.screen {
            ok &= to.save(file(SCREEN), &st.screen).is_ok();
        }
        if u.habits {
            ok &= to.save(file(HABITS), &st.habits).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }
    /// The same for a file that could not be written on the other thread.
    fn not_saved(&mut self, path: &Path) {
        let u = &mut self.unsaved;
        match path.file_name().and_then(|n| n.to_str()) {
            Some(CONFIG) => u.config = true,
            Some(TODOS) => u.todos = true,
            Some(OWN) => u.own = true,
            Some(STASH) => u.stash = true,
            Some(SCREEN) => u.screen = true,
            Some(HABITS) => u.habits = true,
            _ => return,
        }
        self.after(Tick::Save, 30_000);
    }
    /// Save, and wait for the disk: the program or the computer may be gone in a moment.
    pub fn save_now(&mut self) {
        self.save();
        self.writer.finish();
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.end_peek();
        // From now on nobody is told that this copy is running, so another one can take its place.
        win::destroy(self.host);
        self.screen_time();
        self.save_now();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        jobs::stop_glass();
        self.tray_hover.end();
        self.screens.clear();
        self.raw_walls.clear();
        smooth_compose::liquid_gpu::LiquidGpu::close();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Does a game have this screen? One that is not seen on any may have them all.
fn taken(covered: &[isize], screen: isize) -> bool {
    covered.is_empty() || covered.contains(&screen)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

/// The windows that can cover something. `behind`: those the desktop was raised over.
fn in_sight<'a>(wins: &'a [wins::Win], behind: &'a [isize]) -> impl Iterator<Item = &'a wins::Win> {
    wins.iter().filter(|w| !w.minimized && !behind.contains(&w.hwnd))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    /// Such as when Win brings the bar back over a game.
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn every_screen_has_its_own_wallpaper() {
        let picture = |c: u8| os::image::Pixels { w: 1, h: 1, bgra: vec![c, c, c, 255] };
        let mut have = HashMap::new();
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 20));
        assert!(!replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]), "nothing to draw again");
        // A slideshow changes one of them, then a screen is unplugged.
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(30))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 30));
        assert!(replace_pictures(&mut have, vec![(1, picture(10))]) && !have.contains_key(&2));
    }

    #[test]
    fn a_game_behind_the_desktop_covers_nothing() {
        let win = |hwnd, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 1 };
        let all = [win(1, true), win(2, false), win(3, false)];
        let seen = |behind: &[isize]| in_sight(&all, behind).map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((seen(&[]), seen(&[2])), (vec![2, 3], vec![3]));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn a_game_has_only_the_screens_it_covers() {
        assert!(taken(&[1], 1) && !taken(&[1], 2));
        assert!(taken(&[], 1) && taken(&[], 2));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
