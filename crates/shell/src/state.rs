//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, ChatMessage, Phase, Project, ProviderOption};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AiTab {
    Chat,
    #[default]
    Limits,
}

#[derive(Clone, Debug, Default)]
pub struct T3ChatState {
    pub tab: AiTab,
    /// Somebody chose that, so it stays.
    pub picked: bool,
    pub threads: Vec<Agent>,
    pub projects: Vec<Project>,
    pub providers: Vec<ProviderOption>,
    pub active_thread: Option<String>,
    pub composing_new: bool,
    pub new_project: Option<String>,
    pub new_provider: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub sending: bool,
    pub error: Option<String>,
    pub attached_shot: Option<String>,
    pub listening: bool,
    pub partial_speech: String,
    pub copied: Option<(usize, Instant)>,
    pub server_online: bool,
}

/// The panel of the graphics card: who uses it, or how it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuTab {
    #[default]
    Programs,
    Card,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallTab {
    #[default]
    All,
    Engine,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallCmd {
    Pause,
    Play,
    Open,
}

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The month, and what is planned on a day of it.
    Calendar,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    NotifIsland(u64),
    Settings(Page),
    Welcome(u8),
}
impl What {
    /// Whether both belong to the same button: the switches have pages of their own.
    pub fn same(&self, o: &What) -> bool {
        self == o || matches!((self, o), (What::Quick(_), What::Quick(_)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// A game in the Steam panel, by its number.
    Game(String),
    /// What friends see.
    Status,
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    System,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// Warns about GPU usage before switching to Liquid Glass.
    GlassWarning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Look,
    Motion,
    Bar,
    Islands,
    Icons,
    Home,
    Search,
    Music,
    Steam,
    Devices,
    Ai,
    Feeds,
    General,
    Alerts,
    Keys,
    Privacy,
    About,
}
impl Page {
    /// In the order of the menu.
    pub const ALL: [Page; 17] = [
        Page::Look,
        Page::Motion,
        Page::Bar,
        Page::Islands,
        Page::Icons,
        Page::Home,
        Page::Search,
        Page::Music,
        Page::Steam,
        Page::Devices,
        Page::Ai,
        Page::Feeds,
        Page::General,
        Page::Alerts,
        Page::Keys,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    AccentHex,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Message composer for the attached T3 Code taskbar drawer.
    T3Chat,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    ShadowRadius,
    ShadowOpacity,
    Blur,
    GlassRefraction,
    GlassDepth,
    GlassDispersion,
    GlassFrost,
    GlassLightAngle,
    GlassLightIntensity,
    GlassSplay,
    GlassBorder,
    AccentValue,
    IconSize,
    MaximizedShade,
    LyricsWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ChooseLogo,
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    AiTab(AiTab),
    T3Thread(String),
    T3New,
    T3Project(String),
    T3Provider(Option<String>),
    T3Capture,
    T3ClearAttach,
    T3Dictate,
    T3Copy(usize, String),
    T3OpenExternal,
    NoteDismiss(u32),
    IslandDismiss(u64),
    NotesClear,
    TestNotification,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    WallTab(WallTab),
    GpuTab(GpuTab),
    WallEngine(WallCmd),
    ScreenDay(i64),
    RunDialog,
    Terminal(bool),
    Url(String),
    SteamHold(bool),
    /// Its downloads, in the window it has open if there is one.
    Downloads,
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    /// Go back to a game that is running.
    Game(String),
    /// Change what friends on Steam see.
    SteamStatus(smooth_core::steam::Status),
    Update,
    ColorPicker,
    /// Confirms enabling Liquid Glass after the resource warning.
    EnableLiquidGlass,
    /// Opens the Windows Sound settings directly on the Sounds tab.
    OpenSoundSettings,
    /// Expands or collapses the Liquid Glass tuning sliders in Settings.
    ToggleGlassOptions,
    /// Expands or collapses the inline Accent colour wheel in Settings.
    ToggleAccentWheel,
    /// Pressed on the inline Accent HSV colour wheel.
    AccentWheel,
    /// Runs Free up RAM + Clear Standby RAM.
    CleanMemory,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}

#[derive(Clone, Debug)]
pub struct NotifIsland {
    pub toast: Toast,
    pub phase: smooth_core::island::Phase,
    pub until: Instant,
    pub hold: Duration,
    /// `None` shows on every screen (`IslandScreen::All`).
    pub monitor: Option<isize>,
    pub seq: u64,
}

impl NotifIsland {
    pub fn shows_on(&self, monitor: isize) -> bool {
        self.monitor.is_none_or(|m| m == monitor)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,
    pub thumb_failed: RefCell<HashSet<isize>>,

    pub track: Option<os::media::Track>,
    pub lyrics: Option<(String, smooth_core::lyrics::Lyrics)>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub peripheral_batteries: Option<Vec<smooth_core::battery::Peripheral>>,
    pub mouse: Option<os::mouse::Mouse>,
    pub mouse_stale: bool,
    pub download: Option<smooth_core::download::Progress>,
    pub download_picture: Option<(Arc<Pixels>, Rc<Bitmap>)>,
    /// How fast it has been, a look every two seconds.
    pub download_speeds: VecDeque<f32>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,
    pub net_apps: Vec<os::stats::NetApp>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    pub notif_islands: Vec<NotifIsland>,
    pub notif_seq: u64,
    /// Those that wait for a picture of what is behind them, and for how long each is shown.
    pub notif_waiting: Vec<(Toast, Duration)>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub t3_chat: T3ChatState,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub readings: Vec<smooth_core::widgets::Reading>,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<(String, String)>,
    pub wall_active: Vec<String>,
    pub wall_recent: Vec<String>,
    pub wall_engine: bool,
    pub wall_engine_running: bool,
    pub wall_paused: bool,
    pub wall_tab: WallTab,
    pub gpu_tab: GpuTab,
    /// What the driver told last.
    pub card: Option<os::gpu::Card>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub steam: smooth_core::steam::Library,
    /// The games that are being played.
    pub playing: Vec<String>,
    /// A status just chosen, what Steam's files said before, and how long to trust it: they follow a little later.
    pub steam_status: Option<(smooth_core::steam::Status, Option<smooth_core::steam::Status>, Instant)>,
    /// The game that is being moved to another place, and where in the panel it was picked up.
    pub lifted: Option<(String, f32, f32)>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
    pub glass_open: bool,
    pub accent_open: bool,
    /// True while the pointer is hovering over the center pill.
    pub pill_hover: bool,
    /// Animated opacity (0.0 – 1.0) for the hover-only music buttons on the pill.
    pub pill_btn_alpha: f32,
    /// Temporarily force Blur material (without changing saved settings) during fullscreen/games.
    pub force_blur: bool,
    /// True while a background RAM + standby cleanup pass is running.
    pub cleaning_memory: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            t3_chat: T3ChatState::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            thumb_failed: Default::default(),
            track: None,
            lyrics: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            peripheral_batteries: None,
            mouse: None,
            mouse_stale: false,
            download: None,
            download_picture: None,
            download_speeds: Default::default(),
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            net_apps: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            notif_islands: vec![],
            notif_seq: 0,
            notif_waiting: vec![],
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            readings: vec![],
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            wall_active: vec![],
            wall_recent: vec![],
            wall_engine: false,
            wall_engine_running: false,
            wall_paused: false,
            wall_tab: WallTab::All,
            gpu_tab: GpuTab::Programs,
            card: None,
            recent: vec![],
            timer: None,
            steam: Default::default(),
            steam_status: None,
            playing: vec![],
            lifted: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
            glass_open: false,
            accent_open: false,
            pill_hover: false,
            pill_btn_alpha: 0.0,
            force_blur: false,
            cleaning_memory: false,
        }
    }
    pub fn device_batteries(&self) -> &[smooth_core::battery::Peripheral] {
        self.peripheral_batteries.as_deref().unwrap_or_default()
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    /// Current synced lyric line for the active track, when lyrics are enabled.
    pub fn lyric(&self) -> Option<&str> {
        if !self.cfg.home.lyrics {
            return None;
        }
        let t = self.track.as_ref()?;
        let (key, lyr) = self.lyrics.as_ref()?;
        if *key != smooth_core::lyrics::key(&t.artist, &t.title) {
            return None;
        }
        lyr.at(t.now())
    }
    pub fn is_wall_active(&self, path: &str) -> bool {
        self.wall_active.iter().any(|x| smooth_core::wallpaper_engine::same_path(x, path))
    }
    pub fn is_wall_recent(&self, path: &str) -> bool {
        !self.is_wall_active(path) && self.wall_recent.iter().any(|x| smooth_core::wallpaper_engine::same_path(x, path))
    }
    pub fn mark_wall_used(&mut self, path: &str) {
        self.wall_active.retain(|x| !smooth_core::wallpaper_engine::same_path(x, path));
        self.wall_active.insert(0, path.to_string());
        self.wall_recent.retain(|x| !smooth_core::wallpaper_engine::same_path(x, path));
        self.wall_recent.insert(0, path.to_string());
        self.wall_recent.truncate(30);
    }
    /// Wallpapers visible for the current tab, with active first and recent items directly behind.
    pub fn shown_wallpapers(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .wallpapers
            .iter()
            .filter(|(p, _)| {
                let engine = smooth_core::wallpaper_engine::is_project(p);
                if !self.cfg.bar.wallpaper_engine {
                    return !engine;
                }
                if self.wall_engine_running {
                    return engine;
                }
                match self.wall_tab {
                    WallTab::All => true,
                    WallTab::Engine => engine,
                    WallTab::Windows => !engine,
                }
            })
            .cloned()
            .collect();
        out.sort_by_key(|(p, _)| {
            if self.is_wall_active(p) {
                (0usize, 0usize)
            } else if let Some(i) = self.wall_recent.iter().position(|x| smooth_core::wallpaper_engine::same_path(x, p)) {
                (1, i)
            } else {
                (2, usize::MAX)
            }
        });
        out
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn clock_now(&self) -> String {
        if self.cfg.general.clock_seconds {
            smooth_core::date::clock_secs(self.now, self.h24())
        } else {
            self.clock(minutes(self.now))
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// Whether the bar of a screen has an island, if there is room for it.
    pub fn on_screen(&self, i: Island, monitor: isize) -> bool {
        self.chosen(i, monitor) && self.host(i, monitor) == i
    }
    fn chosen(&self, i: Island, monitor: isize) -> bool {
        monitor == self.main || !self.cfg.bar.main_only.contains(&i)
    }
    /// What the bar of a screen measures in one island, in the order of its buttons. The first of them is that island.
    pub fn stats_on(&self, monitor: isize) -> Vec<Island> {
        let b = &self.cfg.bar;
        let all: Vec<_> = b.order.iter().copied().filter(|i| b.stats_together && i.measures() && self.chosen(*i, monitor)).collect();
        if all.len() > 1 {
            all
        } else {
            vec![]
        }
    }
    /// The island in which another one is a button, or that one itself.
    pub fn host(&self, i: Island, monitor: isize) -> Island {
        let all = self.stats_on(monitor);
        if all.contains(&i) {
            all[0]
        } else {
            i
        }
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// What the pill of one screen is about. Notifications, and the codes in them, are for the main one.
    pub fn pill(&self, monitor: isize) -> Pill {
        let (now, main) = (Instant::now(), monitor == self.main);
        let toast = (main && !self.cfg.alerts.island).then(|| self.toast.as_ref().map(|t| t.until).filter(|t| *t > now)).flatten();
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if main && self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn only_the_main_screen_shows_notifications() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        (st.main, st.monitor) = (1, 2);
        let until = Instant::now() + Duration::from_secs(60);
        st.code = Some(Code { digits: "482913".into(), from: "Bank".into(), copied: false, until });
        assert_eq!((st.pill(1), st.pill(2)), (Pill::Code, Pill::Idle));
        let note = os::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Hello".into(), body: String::new(), at: 0, face: None, link: None, words: None };
        st.toast = Some(Toast { note, until, to: To::Sender });
        assert_eq!((st.pill(1), st.pill(2)), (Pill::Toast, Pill::Idle));
        // The volume is no notification.
        st.volume_until = Some(until);
        assert_eq!((st.pill(1), st.pill(2)), (Pill::Volume, Pill::Volume));
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(st.main), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(st.main), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
