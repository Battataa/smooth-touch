//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 700.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Motion => (g::SPEED, tr("Animations")),
        Page::Bar => (g::SCREEN, tr("Bar")),
        Page::Islands => (g::MORE, tr("Islands")),
        Page::Icons => (g::APPS, tr("App icons")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Music => (g::HEADPHONES, tr("Music")),
        Page::Steam => (g::DOWNLOAD, tr("Steam and network")),
        Page::Devices => (g::BLUETOOTH, tr("Devices")),
        Page::Ai => (g::BOLT, tr("AI and T3 Code")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::General => (g::SETTINGS, tr("General")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}
/// What the pages are gathered under in the menu.
fn groups() -> [(&'static str, &'static [Page]); 4] {
    use Page::*;
    [
        (tr("Look"), &[Look, Motion]),
        (tr("Bar and panels"), &[Bar, Islands, Icons, Home, Search]),
        (tr("Apps and connections"), &[Music, Steam, Devices, Ai, Feeds]),
        (tr("System"), &[General, Alerts, Keys, Privacy, About]),
    ]
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    const HEAD: f32 = 24.0;
    let groups = groups();
    // All of it fits, also where the window has to be lower.
    let each = ((nav.h - HEAD * groups.len() as f32) / Page::ALL.len() as f32).clamp(18.0, 34.0);
    for (name, pages) in groups {
        ui.text(name, nav.cut_top(HEAD).inset(11.0, 0.0).offset(0.0, 2.0), 11.5, 600, c.faint);
        for &x in pages {
            let r = nav.cut_top(each).inset(0.0, 1.0);
            let on = x == p;
            let (gl, name) = page(x);
            if on {
                ui.out.ring = Some((r, 10.0));
            }
            ui.spot(r, name, 10.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
            let mut q = r.inset(11.0, 0.0);
            ui.p.icon(gl, q.cut_left(18.0), 14.0, if on { c.accent } else { c.dim });
            q.cut_left(11.0);
            ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
            if x == Page::About && ui.st.update.newer().is_some() {
                ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
            }
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn collapse(&mut self, title: &str, sub: &str, open: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 28.0) {
            let q = r.inset(ROW_PAD, 0.0);
            let ch = if open { g::DOWN } else { g::RIGHT };
            self.ui.p.icon(ch, rect(q.right() - 18.0, q.cy() - 9.0, 18.0, 18.0), 13.0, self.ui.c.dim);
            self.ui.spot(r, title, ROW_RADIUS, act);
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => "GPU",
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Batteries => "Device batteries",
        Island::ShowDesktop => tr("Show desktop"),
        Island::Custom => "Custom widgets",
        Island::Steam => "Steam",
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            let mat_items = [
                ("Blur".to_string(), cfg.look.material == Material::Blur, Act::Set(Rc::new(|c: &mut Config| c.look.material = Material::Blur))),
                ("Glass".to_string(), cfg.look.material == Material::Glass, if cfg.look.material == Material::Glass { Act::None } else { Act::Open(What::Menu(Menu::GlassWarning)) }),
            ];
            l.choose(
                "Material",
                if cfg.look.material == Material::Glass { "Liquid Glass with bevel refraction, dispersion and directional light" } else { "Classic frosted blur surface" },
                &mat_items,
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            if cfg.look.material == Material::Glass {
                let open = st.glass_open;
                l.collapse("Liquid Glass options", "Refraction, depth, dispersion, frost, light and splay", open, Act::ToggleGlassOptions);
                if open {
                    for (title, sub, value, slide) in [
                        ("Refraction", "Curved-bevel lens bending", cfg.look.glass_refraction / 100.0, Slide::GlassRefraction),
                        ("Depth", "Thickness of the refractive edge", (cfg.look.glass_depth - 4.0) / 56.0, Slide::GlassDepth),
                        ("Dispersion", "RGB chromatic split along the rim", cfg.look.glass_dispersion / 100.0, Slide::GlassDispersion),
                        ("Frost", "Diffusion blur inside the glass", cfg.look.glass_frost / 24.0, Slide::GlassFrost),
                        ("Light angle", "Direction of the specular highlight", (cfg.look.glass_light_angle + 180.0) / 360.0, Slide::GlassLightAngle),
                        ("Light intensity", "Brightness of the rim highlight", cfg.look.glass_light_intensity / 100.0, Slide::GlassLightIntensity),
                        ("Splay", "Inner bevel sheen spread", cfg.look.glass_splay / 100.0, Slide::GlassSplay),
                        ("Border", "Hairline rim opacity (0 removes it)", cfg.look.glass_border / 100.0, Slide::GlassBorder),
                    ] {
                        if let Some(q) = l.row(title, sub, 230.0) {
                            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                            l.ui.slider(r, value, None, title, slide);
                        }
                    }
                }
            } else if cfg.look.glass != Glass::Solid {
                if let Some(q) = l.row("Blur", "Backdrop diffusion radius (0 disables blur)", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, cfg.look.blur as f32 / 24.0, None, "Blur", Slide::Blur);
                }
            }
            l.toggle("Shadow", "Soft dark glow behind the bar and panels", cfg.look.shadow, |c| c.look.shadow ^= true);
            if cfg.look.shadow {
                if let Some(q) = l.row("Shadow radius", "How far the shadow spreads and blurs", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, cfg.look.shadow_radius / 64.0, None, "Shadow radius", Slide::ShadowRadius);
                }
                if let Some(q) = l.row("Shadow opacity", "How dark the shadow is", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, cfg.look.shadow_opacity, None, "Shadow opacity", Slide::ShadowOpacity);
                }
            }
            if let Some(q) = l.row("Darken when maximized", "Darkens the space beside the bar behind a maximized app", 250.0) {
                let op = cfg.bar.maximized_shade.clamp(0.0, 1.0);
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                l.ui.slider(slider, op, None, "Darken when maximized", Slide::MaximizedShade);
                let label = if op <= 0.005 { "Off".to_string() } else { format!("{}%", (op * 100.0).round() as u32) };
                let color = l.ui.c.text;
                l.ui.right(&label, rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            accent(l);
            if cfg.look.logo.is_empty() {
                l.button("Logo", "Replace the Smooth logo with your own image", "Choose…", Act::ChooseLogo);
            } else {
                l.button("Logo", &smooth_platform::util::file_stem(&cfg.look.logo), "Original logo", Act::Set(Rc::new(|c| c.look.logo.clear())));
            }
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
        }
        Page::Motion => {
            l.toggle(tr("Spring animations"), "", cfg.look.style == MotionStyle::Springy, |c| {
                c.look.style = if c.look.style == MotionStyle::Calm { MotionStyle::Springy } else { MotionStyle::Calm };
            });
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.pick(
                "Press style",
                "How app icons respond when pressed",
                picks!(cfg.look.press, look.press; "Bubbly" => PressStyle::Bubbly, "macOS" => PressStyle::Macos, "Windows" => PressStyle::Windows),
            );
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            if !cfg.bar.floating_panels {
                l.toggle("Open Start above the logo", "As a panel of its own instead of in the pill in the middle", cfg.bar.start_at_logo, |c| c.bar.start_at_logo ^= true);
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
        }
        Page::Islands => {
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.iter().filter(|i| i.measures()).count() > 1 {
                l.toggle("Computer stats in one pill", "Memory, processor, GPU, disks and network as buttons next to each other", cfg.bar.stats_together, |c| c.bar.stats_together ^= true);
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            if cfg.bar.order.contains(&Island::Wallpaper) {
                l.toggle("Wallpaper Engine", "Show Wallpaper Engine projects in the Wallpaper menu", cfg.bar.wallpaper_engine, |c| c.bar.wallpaper_engine ^= true);
            }
            if cfg.bar.all_screens {
                l.section(tr("On the other screens"));
                l.note(tr("The main screen shows every island you chose above. The pill is on all of them."));
                for i in Island::ALL.iter().copied().filter(|i| *i != Island::Pill && cfg.bar.order.contains(i)) {
                    let on = !cfg.bar.main_only.contains(&i);
                    l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.main_only.push(i) } else { c.bar.main_only.retain(|x| *x != i) })));
                }
            }
        }
        Page::Icons => {
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            if cfg.bar.magnify {
                l.toggle(tr("Grow the island with its icons"), tr("They keep the same room on every side"), cfg.bar.swell, |c| c.bar.swell ^= true);
            }
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.toggle(tr("Open the brief where I click"), tr("From the date and time too, not only from the middle"), cfg.home.in_place, |c| c.home.in_place ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Music => {
            l.section("Player");
            l.toggle(tr("Music"), "In the pill and the home panel", cfg.home.media, |c| c.home.media ^= true);
            l.toggle("Prefer Spotify", "Follow Spotify when multiple media players are open", cfg.home.prefer_spotify, |c| c.home.prefer_spotify ^= true);
            l.pick(
                "Beside the song",
                "What the pill shows while music plays",
                picks!(cfg.home.beside, home.beside; "Sound" => Beside::Wave, "Buttons" => Beside::Buttons, "Buttons + bar" => Beside::Playback),
            );
            l.toggle("Player in quick settings", "The song and its buttons at the top of Win+A, while there is something to play", cfg.home.in_quick, |c| c.home.in_quick ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.section("Lyrics");
            l.toggle("Lyrics", "Synced words from LRCLIB; sends the song title and artist", cfg.home.lyrics, |c| c.home.lyrics ^= true);
            if cfg.home.lyrics {
                l.toggle("Keep the pill one width", "It does not grow and shrink with every line of the lyrics", cfg.home.steady_lyrics, |c| c.home.steady_lyrics ^= true);
                if cfg.home.steady_lyrics {
                    if let Some(q) = l.row("Pill width", "", 250.0) {
                        let width = cfg.home.lyrics_width;
                        let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                        l.ui.slider(slider, (width - Home::LYRICS_MIN) / (Home::LYRICS_MAX - Home::LYRICS_MIN), None, "Pill width", Slide::LyricsWidth);
                        let color = l.ui.c.text;
                        l.ui.right(&format!("{} px", width as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
                    }
                }
            }
        }
        Page::Steam => {
            let on = cfg.bar.order.contains(&Island::Steam);
            l.switch(
                island_name(Island::Steam),
                "Your games and downloads on the bar",
                on,
                Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Steam) } else { c.bar.order.push(Island::Steam) })),
            );
            if on {
                l.pick("Show it", "", picks!(cfg.steam.only_downloads, steam.only_downloads; tr("Always") => false, "While downloading" => true));
                l.toggle(tr("Only favourites"), tr("Only the games you marked as favourites in Steam"), cfg.steam.favourites_only, |c| c.steam.favourites_only ^= true);
                l.toggle(tr("Recently played"), tr("A row below the other games"), cfg.steam.recent, |c| c.steam.recent ^= true);
                l.toggle(tr("Show my status"), "", cfg.steam.status, |c| c.steam.status ^= true);
                for g in l.ui.st.steam.games.iter().filter(|g| cfg.steam.hidden.contains(&g.id)) {
                    let k = g.id.clone();
                    l.button(&g.name, tr("Hidden from the Steam panel"), tr("Show again"), Act::Set(Rc::new(move |c| c.steam.hidden.retain(|x| *x != k))));
                }
            }
            l.section(tr("Network"));
            let on = cfg.bar.order.contains(&Island::Network);
            l.switch(
                island_name(Island::Network),
                "On the bar, how fast it is right now",
                on,
                Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Network) } else { c.bar.order.push(Island::Network) })),
            );
            l.pick("Speeds in", "For downloads and the network", picks!(cfg.bar.rate, bar.rate; "MB/s" => Rate::Bytes, "Mbps" => Rate::Bits));
        }
        Page::Devices => {
            l.button("Wi-Fi", "", tr("Open"), Act::Open(What::Quick(Quick::Wifi)));
            l.button("Bluetooth", "", tr("Open"), Act::Open(What::Quick(Quick::Bluetooth)));
            l.button(tr("Sound"), "", tr("Open"), Act::Open(What::Quick(Quick::Sound)));
            l.toggle("Mouse battery", "A wireless mouse's charge beside the laptop's, asked of its dongle every few minutes", cfg.bar.mouse_battery, |c| c.bar.mouse_battery ^= true);
        }
        Page::Ai => {
            l.section("T3 Code");
            l.toggle("Chat with T3 Code", "In the panel of the AI limits. T3 Code has to be installed and open", cfg.ai.chat, |c| c.ai.chat ^= true);
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            if st.found.antigravity {
                l.toggle("Antigravity", "Reads your limits from the Antigravity CLI", cfg.ai.antigravity, |c| c.ai.antigravity ^= true);
            } else {
                l.row("Antigravity", "Not on this PC. Install the Antigravity CLI to read its limits", 0.0);
            }
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names, "Accounts" => Detail::Accounts),
            );
            if cfg.ai.detail == Detail::Accounts {
                l.pick(
                    "Rings",
                    if cfg.ai.rings == Ring::Dual { "Outer: week, inner: session" } else { "" },
                    picks!(cfg.ai.rings, ai.rings; "Off" => Ring::Off, "Single" => Ring::Single, "Dual" => Ring::Dual),
                );
                l.toggle("Show logo", "", cfg.ai.logos, |c| c.ai.logos ^= true);
                l.toggle("Show name", "", cfg.ai.names, |c| c.ai.names ^= true);
                l.toggle("Show percentage", "", cfg.ai.numbers, |c| c.ai.numbers ^= true);
            }
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section("Custom widgets");
            if cfg.widgets.is_empty() {
                l.note("Add [[widgets]] entries to config.toml: name, source (JSON file or https address), path, unit and link. At most twelve, refreshed at most every five minutes.");
            } else {
                for w in &cfg.widgets {
                    l.row(&w.name, &w.source, 0.0);
                }
            }
            let on = cfg.bar.order.contains(&Island::Custom);
            l.switch("Show this island", "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Custom) } else { c.bar.order.push(Island::Custom) })));
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle("Show seconds on clock", "Displays seconds on the taskbar clock", cfg.general.clock_seconds, |c| c.general.clock_seconds ^= true);
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            l.toggle("Switch Glass to Blur in fullscreen", "Uses lighter Blur and prunes memory when a game or fullscreen app is active", cfg.games.blur_in_fullscreen, |c| {
                c.games.blur_in_fullscreen ^= true
            });
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle("Notification sound", "Plays the Windows default notification sound", cfg.alerts.sound, |c| c.alerts.sound ^= true);
            if cfg.alerts.sound {
                l.button("Change notification sound", "Opens Windows Sound settings (Notification)", tr("Open settings"), Act::OpenSoundSettings);
            }
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("Notification island"));
            l.toggle(tr("Notification island"), tr("Animated island at the top of the screen"), cfg.alerts.island, |c| c.alerts.island ^= true);
            if cfg.alerts.island {
                l.pick(
                    tr("Island size"),
                    "",
                    picks!(cfg.alerts.island_size, alerts.island_size; tr("Auto") => IslandSize::Auto, tr("Small") => IslandSize::Small, tr("Normal") => IslandSize::Normal, tr("Large") => IslandSize::Large),
                );
                l.pick(
                    tr("Show island on"),
                    "",
                    picks!(cfg.alerts.island_screen, alerts.island_screen; tr("Main screen") => IslandScreen::Main, tr("Active screen") => IslandScreen::Cursor, tr("Every screen") => IslandScreen::All),
                );
                l.pick(
                    tr("Animation speed"),
                    "",
                    picks!(cfg.alerts.island_speed, alerts.island_speed; tr("Fast") => IslandSpeed::Fast, tr("Smooth") => IslandSpeed::Smooth, tr("Ultra smooth") => IslandSpeed::UltraSmooth),
                );
                l.button(tr("Test notification"), "", tr("Send"), Act::TestNotification);
            }
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + X", "System tools"),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.note("What you write or attach in the T3 Code chat goes to T3 Code, and from there to the AI you chose. If you dictate, Windows sends the sound to Microsoft.");
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn hue_wheel_bitmap(size: u32) -> std::rc::Rc<smooth_compose::Bitmap> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<u32, std::rc::Rc<smooth_compose::Bitmap>>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    CACHE.with(|cache| {
        if let Some(b) = cache.borrow().get(&size) {
            return b.clone();
        }
        let s = size as usize;
        let mut bgra = vec![0u8; s * s * 4];
        let half = (size as f32) / 2.0;
        let radius = half - 1.0;
        for y in 0..s {
            for x in 0..s {
                let dx = x as f32 + 0.5 - half;
                let dy = y as f32 + 0.5 - half;
                let dist = dx.hypot(dy);
                if dist <= radius + 1.0 {
                    let aa = (radius + 0.5 - dist).clamp(0.0, 1.0);
                    let sat = (dist / radius).clamp(0.0, 1.0);
                    let hue = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                    let col = smooth_core::color::Color::from_hsv(hue, sat, 1.0);
                    let i = (y * s + x) * 4;
                    // Premultiplied BGRA.
                    bgra[i] = (col.b * aa * 255.0).round() as u8;
                    bgra[i + 1] = (col.g * aa * 255.0).round() as u8;
                    bgra[i + 2] = (col.r * aa * 255.0).round() as u8;
                    bgra[i + 3] = (aa * 255.0).round() as u8;
                }
            }
        }
        let bmp = smooth_compose::Bitmap::new(size, size, bgra);
        cache.borrow_mut().insert(size, bmp.clone());
        bmp
    })
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let is_custom = !cur.is_empty() && cur != "windows";
    let custom_col = smooth_core::color::Color::parse(&cur).unwrap_or(st.accent);
    let wheel_open = st.accent_open;

    if let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 132.0) {
        let c = l.ui.c;
        let mut x = q.right();

        // 1. Custom colour wheel toggle button (rainbow wheel ring + live swatch center).
        let wr = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 34.0;
        let mini = hue_wheel_bitmap(64);
        l.ui.p.image(&mini, wr.center(22.0, 22.0), 11.0, 1.0);
        if is_custom {
            l.ui.p.circle(wr.cx(), wr.cy(), 5.5, custom_col);
            l.ui.p.ring(wr.cx(), wr.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        } else if wheel_open {
            l.ui.p.ring(wr.cx(), wr.cy(), 12.6, 1.8, 1.0, c.accent, c.accent);
        }
        l.ui.spot(wr, "Custom colour wheel", 13.0, Act::ToggleAccentWheel).role = Role::Radio(is_custom);

        // 2. Windows system accent (`W`).
        let win_r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 34.0;
        let win_col = st.look.accent.map(|v| smooth_core::color::readable(smooth_core::color::rgb(v))).unwrap_or(st.accent);
        l.ui.p.circle(win_r.cx(), win_r.cy(), 10.0, win_col);
        l.ui.center("W", win_r, 11.0, 600, smooth_core::color::rgb(0x101014));
        if cur == "windows" {
            l.ui.p.ring(win_r.cx(), win_r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        l.ui.spot(win_r, tr("As in Windows"), 13.0, Act::Set(Rc::new(|c| c.look.accent = "windows".into()))).role = Role::Radio(cur == "windows");

        // 3. Automatic wallpaper accent (`A`).
        let auto_r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        l.ui.p.circle(auto_r.cx(), auto_r.cy(), 10.0, st.accent);
        l.ui.center("A", auto_r, 11.0, 600, smooth_core::color::rgb(0x101014));
        if cur.is_empty() {
            l.ui.p.ring(auto_r.cx(), auto_r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        l.ui.spot(auto_r, tr("Automatic"), 13.0, Act::Set(Rc::new(|c| c.look.accent.clear()))).role = Role::Radio(cur.is_empty());
    }

    // Inline expandable HSV colour wheel + brightness slider + live hex readout.
    if wheel_open {
        let mut r = l.a.cut_top(168.0);
        l.a.cut_top(6.0);
        if !l.dry {
            let c = l.ui.c;
            l.ui.p.fill(r, 14.0, c.card);
            r = r.inset(16.0, 14.0);
            let wheel_sz = r.h.min(140.0);
            let wheel = r.cut_left(wheel_sz).center(wheel_sz, wheel_sz);
            let bmp = hue_wheel_bitmap(224);
            l.ui.p.image(&bmp, wheel, wheel_sz / 2.0, 1.0);

            // Show current hue/sat marker dot.
            let active = if is_custom { custom_col } else { st.accent };
            let (h, s, v) = active.hsv();
            let rad = wheel_sz / 2.0 - 1.0;
            let ang = h.to_radians();
            let mx = wheel.cx() + ang.cos() * s * rad;
            let my = wheel.cy() + ang.sin() * s * rad;
            l.ui.p.circle(mx, my, 8.5, smooth_core::color::Color::BLACK.alpha(0.35));
            l.ui.p.circle(mx, my, 7.0, active);
            l.ui.p.ring(mx, my, 7.0, 2.0, 1.0, smooth_core::color::Color::WHITE, smooth_core::color::Color::WHITE);
            l.ui.spot(wheel, "Colour wheel", wheel_sz / 2.0, Act::AccentWheel).glow = None;

            r.cut_left(20.0);
            // Right column: swatch + editable #RRGGBB hex field + brightness slider.
            let mut top = r.cut_top(38.0);
            let sw = top.cut_left(36.0).center(34.0, 34.0);
            l.ui.p.circle(sw.cx(), sw.cy(), 17.0, active);
            l.ui.p.ring(sw.cx(), sw.cy(), 17.0, 1.2, 1.0, c.line, c.line);
            top.cut_left(12.0);
            let hex_r = rect(top.x, top.cy() - 16.0, 128.0_f32.min(top.w), 32.0);
            l.ui.field(hex_r, Field::AccentHex, "#RRGGBB", None, 13.5);

            r.cut_top(18.0);
            l.ui.text("Brightness", r.cut_top(20.0), 12.0, 600, c.dim);
            r.cut_top(4.0);
            let norm_v = ((v - 0.25) / 0.75).clamp(0.0, 1.0);
            l.ui.slider(r.cut_top(30.0), norm_v, None, "Brightness", Slide::AccentValue);
        }
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_page_is_in_the_menu_once() {
        let mut all: Vec<Page> = groups().iter().flat_map(|g| g.1).copied().collect();
        assert_eq!(all, Page::ALL);
        all.dedup();
        assert_eq!(all.len(), Page::ALL.len());
    }
}
