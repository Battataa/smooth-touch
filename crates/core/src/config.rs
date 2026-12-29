//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, std::hash::Hash, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, words, or each account on its own.
    Detail { Rings, Numbers, Names, Accounts }
);
choice!(
    /// How each account's ring is drawn on the bar.
    Ring { Single, Dual, Off }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// How a speed is told: megabytes or megabits a second.
    Rate { Bytes, Bits }
);
choice!(
    /// What stands beside the song in the pill: the sound itself, the buttons, or those and how far it is.
    Beside { Wave, Buttons, Playback }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// Surface material mode: classic frosted blur or iOS-style Liquid Glass.
    Material { Blur, Glass }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(
    /// How app icons react when pressed and launched.
    PressStyle { Bubbly, Macos, Windows }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// Size of the top notification island. `Auto` follows the app's general size.
    IslandSize { Auto, Small, Normal, Large }
);
choice!(
    /// Which screen shows the top notification island.
    IslandScreen { Main, Cursor, All }
);
choice!(
    /// Animation feel of the top notification island.
    IslandSpeed { Smooth, Fast, UltraSmooth }
);

impl IslandSize {
    pub fn factor(self) -> f32 {
        match self {
            IslandSize::Auto | IslandSize::Normal => 1.0,
            IslandSize::Small => 0.86,
            IslandSize::Large => 1.18,
        }
    }
}

choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Batteries,
    Tray,
    ShowDesktop,
    Custom,
    /// The games, and what Steam downloads.
    Steam,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Batteries,
        Island::Tray,
        Island::ShowDesktop,
        Island::Custom,
        Island::Steam,
    ];
    /// Those that measure the computer.
    pub fn measures(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub steam: SteamCfg,
    pub feeds: Feeds,
    pub ai: Ai,
    /// User-defined JSON metric widgets; empty means no fetching at all.
    pub widgets: Vec<WidgetCfg>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    /// Show seconds on the taskbar clock.
    pub clock_seconds: bool,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub material: Material,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// Soft dark shadow behind the bar and panels.
    pub shadow: bool,
    /// Spread and blur radius of the shadow, in logical pixels (0 – 64).
    pub shadow_radius: f32,
    /// Opacity multiplier of the shadow (0.0 – 1.0).
    pub shadow_opacity: f32,
    /// Blur radius for wallpaper backdrop and blur mode (0 – 24).
    pub blur: u32,
    /// Liquid Glass refraction strength (0 – 100).
    pub glass_refraction: f32,
    /// Liquid Glass bevel/lens depth in logical pixels (4 – 60).
    pub glass_depth: f32,
    /// Liquid Glass chromatic dispersion / RGB split (0 – 100).
    pub glass_dispersion: f32,
    /// Liquid Glass frost/diffusion blur radius (0 – 24).
    pub glass_frost: f32,
    /// Liquid Glass light direction in degrees (-180 – 180).
    pub glass_light_angle: f32,
    /// Liquid Glass specular highlight intensity (0 – 100).
    pub glass_light_intensity: f32,
    /// Liquid Glass inner bevel sheen spread (0 – 100).
    pub glass_splay: f32,
    /// Liquid Glass border hairline opacity (0 – 100; zero removes it).
    pub glass_border: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// Custom image path replacing the built-in Smooth logo; empty keeps the default.
    pub logo: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub press: PressStyle,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Islands that only the main screen shows.
    pub main_only: Vec<Island>,
    /// The islands that measure the computer share one.
    pub stats_together: bool,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// Only the start menu does that, above its button.
    pub start_at_logo: bool,
    pub hide: Hide,
    /// Darkens the empty space along the bar when a window is maximized (0.0 – 1.0).
    pub maximized_shade: f32,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// The island of the apps grows with its icons, so that they stay in it.
    pub swell: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// A wireless mouse's battery beside the laptop's, asked of its
    /// dongle every few minutes. Nothing is shown when no mouse answers.
    pub mouse_battery: bool,
    /// Show Wallpaper Engine projects inside the Wallpaper menu.
    pub wallpaper_engine: bool,
    pub disk: DiskShows,
    pub rate: Rate,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}
impl Home {
    pub const LYRICS_MIN: f32 = 100.0;
    pub const LYRICS_MAX: f32 = 400.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    /// Fetch synced lyrics from LRCLIB for the playing song. Off by default:
    /// it is the one media feature that sends a song title off the PC.
    pub lyrics: bool,
    /// With lyrics the pill keeps one width, whatever the length of the line that is sung.
    pub steady_lyrics: bool,
    /// That width, of the words alone.
    pub lyrics_width: f32,
    pub beside: Beside,
    /// The player also stands at the top of the quick settings, while there is something to play.
    pub in_quick: bool,
    /// Prefer Spotify when several media apps expose Windows SMTC sessions.
    pub prefer_spotify: bool,
    /// Opens from the date and the time too when they are clicked, not only from the pill.
    pub in_place: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// Play the Windows default notification sound on new notifications.
    pub sound: bool,
    /// Show notifications in an animated island at the top of the screen.
    pub island: bool,
    pub island_size: IslandSize,
    pub island_screen: IslandScreen,
    pub island_speed: IslandSpeed,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    /// Switch Liquid Glass to Blur and prune unused memory while a game or fullscreen app runs.
    pub blur_in_fullscreen: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamCfg {
    pub favourites_only: bool,
    /// The island is there only while Steam downloads something.
    pub only_downloads: bool,
    /// A row of the games played last, below the others.
    pub recent: bool,
    /// The user's own status, next to the name.
    pub status: bool,
    /// The order given to the games by dragging, by their numbers. Those that are gone keep their place; whoever is
    /// not in here comes last.
    pub order: Vec<String>,
    /// Games that are not shown, by their numbers.
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetCfg {
    pub name: String,
    /// Local JSON file path or an `https://` address.
    pub source: String,
    /// Dotted path, with numbers for arrays: `data.0.value`.
    pub path: String,
    pub unit: String,
    /// Optional `https://` page a click opens.
    pub link: String,
    pub refresh_minutes: u32,
}
impl Default for WidgetCfg {
    fn default() -> Self {
        Self { name: String::new(), source: String::new(), path: String::new(), unit: String::new(), link: String::new(), refresh_minutes: 15 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Talk to T3 Code in the panel of the limits.
    pub chat: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Read limits from the Antigravity CLI (`agy`).
    pub antigravity: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    /// Per-account rings on the bar: one limit, week (outer) + session (inner), or none.
    pub rings: Ring,
    /// Show each service's logo on the bar.
    pub logos: bool,
    /// Show account names beside rings on the bar.
    pub names: bool,
    /// Show percentage numbers on the bar.
    pub numbers: bool,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            clock_seconds: false,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            material: Material::Blur,
            glass: Glass::Live,
            tint: 0.62,
            shadow: true,
            shadow_radius: 34.0,
            shadow_opacity: 1.0,
            blur: 9,
            glass_refraction: 70.0,
            glass_depth: 23.0,
            glass_dispersion: 24.0,
            glass_frost: 0.0,
            glass_light_angle: -180.0,
            glass_light_intensity: 0.0,
            glass_splay: 40.0,
            glass_border: 9.0,
            accent: String::new(),
            logo: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            press: PressStyle::Bubbly,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Look {
    /// Switch Liquid Glass on. It looks best with a tint of its own, but one that somebody chose stays.
    pub fn enable_liquid(&mut self) {
        self.material = Material::Glass;
        if self.tint == Look::default().tint {
            self.tint = 0.66;
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            main_only: vec![],
            stats_together: false,
            floating_panels: false,
            start_at_logo: false,
            hide: Hide::Never,
            maximized_shade: 0.0,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            swell: true,
            middle_click_closes: false,
            labels: true,
            mouse_battery: true,
            wallpaper_engine: true,
            disk: DiskShows::Free,
            rate: Rate::Bytes,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            in_place: true,
            lyrics: false,
            steady_lyrics: true,
            beside: Beside::Wave,
            lyrics_width: 210.0,
            in_quick: false,
            prefer_spotify: true,
            focus_minutes: 25,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            island: false,
            island_size: IslandSize::Auto,
            island_screen: IslandScreen::Main,
            island_speed: IslandSpeed::Smooth,
            sound: false,
            codes: true,
            seconds: 6,
            agents: Agents::Off,
            shots: true,
            muted: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, blur_in_fullscreen: false, exes: vec![] }
    }
}
impl Default for SteamCfg {
    fn default() -> Self {
        Self { favourites_only: false, only_downloads: false, recent: true, status: true, order: vec![], hidden: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            chat: true,
            claude: true,
            codex: true,
            antigravity: false,
            sources: vec![],
            number: Number::Fullest,
            count: Count::Left,
            detail: Detail::Rings,
            rings: Ring::Single,
            logos: true,
            names: false,
            numbers: true,
            warn: true,
            accounts: BTreeMap::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            steam: section(&t, "steam"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            widgets: t.get("widgets").and_then(|v| v.clone().try_into::<Vec<WidgetCfg>>().ok()).unwrap_or_default(),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.island || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // The pill is where the news and most panels appear.
        let mut seen = std::collections::HashSet::from([Island::Pill]);
        self.bar.main_only.retain(|i| seen.insert(*i));
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.look.shadow_radius = if self.look.shadow_radius.is_finite() { self.look.shadow_radius.clamp(0.0, 64.0) } else { 34.0 };
        self.look.shadow_opacity = if self.look.shadow_opacity.is_finite() { self.look.shadow_opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.look.blur = self.look.blur.min(24);
        let clamp = |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        self.look.glass_refraction = clamp(self.look.glass_refraction, 0.0, 100.0, 70.0);
        self.look.glass_depth = clamp(self.look.glass_depth, 4.0, 60.0, 23.0);
        self.look.glass_dispersion = clamp(self.look.glass_dispersion, 0.0, 100.0, 24.0);
        self.look.glass_frost = clamp(self.look.glass_frost, 0.0, 24.0, 0.0);
        self.look.glass_light_angle = clamp(self.look.glass_light_angle, -180.0, 180.0, -180.0);
        self.look.glass_light_intensity = clamp(self.look.glass_light_intensity, 0.0, 100.0, 0.0);
        self.look.glass_splay = clamp(self.look.glass_splay, 0.0, 100.0, 40.0);
        self.look.glass_border = clamp(self.look.glass_border, 0.0, 100.0, 9.0);
        self.home.lyrics_width = clamp(self.home.lyrics_width, Home::LYRICS_MIN, Home::LYRICS_MAX, 210.0).round();
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        self.bar.maximized_shade = clamp(self.bar.maximized_shade, 0.0, 1.0, 0.0);
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.widgets.truncate(12);
        for w in &mut self.widgets {
            w.refresh_minutes = w.refresh_minutes.clamp(5, 1440);
        }
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn steam_is_off_until_asked_for() {
        let mut c = Config::default();
        assert!(!c.bar.order.contains(&Island::Steam) && c.steam.status && !c.steam.favourites_only);
        c.bar.order.push(Island::Steam);
        c.steam = SteamCfg { favourites_only: true, only_downloads: true, recent: false, status: false, order: vec!["620".into(), "10".into()], hidden: vec!["7".into()] };
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn liquid_glass_brings_its_tint_unless_one_was_chosen() {
        let mut l = Look::default();
        assert_eq!((l.material, l.tint), (Material::Blur, 0.62));
        l.enable_liquid();
        assert_eq!((l.material, l.tint), (Material::Glass, 0.66));
        let mut l = Look { tint: 0.4, ..Default::default() };
        l.enable_liquid();
        assert_eq!(l.tint, 0.4);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[bar]\nmaximized_shade = 2.5\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.bar.maximized_shade, c.alerts.seconds), (0.95, "", 1.0, 2));
        assert_eq!(Config::parse("[bar]\nmaximized_shade = -0.5\n").bar.maximized_shade, 0.0);
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn notification_island_config_round_trip() {
        let mut c = Config::default();
        assert!(!c.alerts.island);
        assert_eq!(c.alerts.island_size, IslandSize::Auto);
        assert_eq!(c.alerts.island_screen, IslandScreen::Main);
        assert_eq!(c.alerts.island_speed, IslandSpeed::Smooth);
        c.alerts.island = true;
        c.alerts.island_size = IslandSize::Large;
        c.alerts.island_screen = IslandScreen::Cursor;
        c.alerts.island_speed = IslandSpeed::UltraSmooth;
        c.home.notifications = false;
        c.alerts.in_pill = false;
        c.alerts.codes = false;
        assert!(c.reads_notifications());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
}
