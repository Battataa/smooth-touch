//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use crate::win;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{feeds, quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Whether an entry of a menu is done at once, without a window or a panel that would want the keyboard.
fn brings_nothing(a: &Act) -> bool {
    matches!(
        a,
        Act::None
            | Act::Pin(_)
            | Act::Unpin(_)
            | Act::StartPin(..)
            | Act::ResetIcon(_)
            | Act::HideApp(_)
            | Act::CloseApp(_)
            | Act::EndTask(_)
            | Act::EndProcess(_)
            | Act::Set(_)
            | Act::Only(_)
            | Act::RestartExplorer
            | Act::Keyboard(_)
    )
}

impl App {
    pub fn run_dialog(&mut self) {
        self.close(false);
        util::thread("run", || {
            taskbar::run_dialog();
        });
    }
    /// Switch something of the network on or off. Answers from before that do not count.
    fn switch(&mut self, c: net::Cmd) {
        self.switched += 1;
        let _ = self.to.net.send(c);
    }
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        let chosen = at.slot == Slot::Menu;
        if chosen {
            self.close_menu();
        }
        let done = chosen && brings_nothing(&a);
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                let mut x = at.x;
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if let Slot::Bar(i) = at.slot {
                    if self.shown.panel.as_ref().is_some_and(|p| grows_from(&self.st, p) != Some(i)) {
                        let was = self.screen(at.monitor).and_then(|s| s.island(i));
                        // The keyboard goes back to the same window, only later.
                        let before = self.before;
                        self.close(false);
                        self.before = before;
                        if let Some((was, is)) = was.zip(self.screen(at.monitor).and_then(|s| s.resting_island(&self.st, i))) {
                            x = crate::layout::follow_island(x, was, is);
                        }
                    }
                }
                self.open_menu(What::Menu(m), at.monitor, x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                // The brief opens where it was clicked, and moves there if it is open in the other place.
                let own = at.slot == Slot::Bar(Island::Status) && w == What::Home && self.st.cfg.home.in_place && !self.st.cfg.bar.floating_panels;
                let island = own.then_some(Island::Status);
                // Each button of that island closes its own panel only, and leads from one to the next.
                let open = match &self.shown.panel {
                    Some(p) if at.slot == Slot::Bar(Island::Status) => p.monitor == at.monitor && crate::views::bar::button_of(&self.st, &p.what) == crate::views::bar::button_of(&self.st, &w),
                    _ => self.is_open(&w, at.monitor),
                };
                if open && !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.at == island) {
                    if w == What::Widget(Island::Steam) && self.st.download.is_some() {
                        return self.act(Act::Downloads, at);
                    }
                    self.close(true)
                } else {
                    let from = (floats(&self.st, &w) || matches!(w, What::Widget(Island::Apps))).then_some(at.from);
                    self.open_in(w, Some(at.monitor), from, island)
                }
            }
            Act::Close => self.close(true),
            // The menu has the keyboard at the moment.
            Act::Keyboard(id) => self.type_with(if self.before != 0 { self.before } else { wins::foreground() }, id),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st).to_vec();
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ChooseLogo => {
                self.close(false);
                jobs::choose_icon(&self.link, "__logo__".into());
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                if matches!(self.panel(), Some(What::Windows(_))) {
                    // It may ask whether to save first, so its picture stays until it is really gone.
                    self.after(Tick::Windows, 200);
                    return;
                }
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                match c {
                    media::Cmd::Toggle => {
                        // Do not wait for the player to answer.
                        if let Some(t) = &mut self.st.track {
                            (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                            self.dirty |= topic::MEDIA;
                        }
                    }
                    media::Cmd::Shuffle => {
                        if let Some(t) = &mut self.st.track {
                            t.shuffle = !t.shuffle;
                            self.dirty |= topic::MEDIA;
                        }
                    }
                    media::Cmd::Repeat => {
                        if let Some(t) = &mut self.st.track {
                            t.repeat = t.repeat.next();
                            self.dirty |= topic::MEDIA;
                        }
                    }
                    _ => {}
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Only(key) => {
                self.st.only = key;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::AiTab(tab) => {
                self.st.t3_chat.tab = tab;
                self.st.t3_chat.picked = true;
                match tab {
                    AiTab::Chat => {
                        self.set_field(Some(Field::T3Chat));
                        let target = if self.st.t3_chat.composing_new { None } else { self.st.t3_chat.active_thread.clone() };
                        jobs::t3_load(&self.link, target);
                        self.after(Tick::Agents, 500);
                    }
                    AiTab::Limits => {
                        self.stop_dictation();
                        self.set_field(None);
                        self.after(Tick::Limits, 0);
                    }
                }
                self.dirty |= topic::T3CHAT | topic::LIMITS | topic::VIEW;
            }
            Act::T3Thread(id) => {
                self.st.t3_chat.composing_new = false;
                self.st.t3_chat.active_thread = Some(id.clone());
                self.st.t3_chat.error = None;
                self.set_field(Some(Field::T3Chat));
                jobs::t3_load(&self.link, Some(id));
                self.dirty |= topic::T3CHAT | topic::VIEW;
            }
            Act::T3New => {
                self.st.t3_chat.composing_new = true;
                self.st.t3_chat.messages.clear();
                self.st.t3_chat.error = None;
                if self.st.t3_chat.new_project.is_none() {
                    self.st.t3_chat.new_project = self.st.t3_chat.projects.first().map(|p| p.id.clone());
                }
                self.set_field(Some(Field::T3Chat));
                self.dirty |= topic::T3CHAT | topic::VIEW;
            }
            Act::T3Project(pid) => {
                self.st.t3_chat.new_project = Some(pid);
                self.dirty |= topic::T3CHAT;
            }
            Act::T3Provider(pid) => {
                self.st.t3_chat.new_provider = pid;
                self.dirty |= topic::T3CHAT;
            }
            Act::T3Capture => {
                let mon = self.screens.iter().find(|s| s.m.id == at.monitor).or_else(|| self.screens.first());
                if let Some(s) = mon {
                    let exclude: Vec<isize> = self.screens.iter().map(|sc| sc.show).collect();
                    jobs::t3_capture(&self.link, s.m.x, s.m.y, s.m.w, s.m.h, exclude);
                }
            }
            Act::T3ClearAttach => {
                self.st.t3_chat.attached_shot = None;
                self.dirty |= topic::T3CHAT;
            }
            Act::T3Dictate => {
                if self.dictation.is_some() || self.st.t3_chat.listening {
                    self.stop_dictation();
                } else {
                    self.set_field(Some(Field::T3Chat));
                    self.st.t3_chat.error = None;
                    self.st.t3_chat.listening = true;
                    self.st.t3_chat.partial_speech.clear();
                    self.dictation = Some(smooth_platform::speech::Dictation::start(self.link.post(jobs::Msg::T3Speech)));
                    self.dirty |= topic::T3CHAT;
                }
            }
            Act::T3Copy(idx, text) => {
                if self.copy(&text) {
                    self.st.t3_chat.copied = Some((idx, Instant::now() + Duration::from_millis(1600)));
                    self.after(Tick::Agents, 1650);
                    self.dirty |= topic::T3CHAT;
                }
            }
            Act::T3OpenExternal => {
                if let Some(id) = self.st.t3_chat.active_thread.clone() {
                    self.act(Act::Agent(id), at);
                } else if let Some(t3) = self.st.t3().cloned() {
                    self.app(&t3.id, at.monitor);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.note(id).cloned();
                if let Some(n) = note.as_ref().filter(|n| n.link.is_none() && n.words.is_some() && !n.aumid.is_empty()) {
                    self.put_away(id);
                    self.close(false);
                    return jobs::click(&self.link, n.clone(), self.st.sender(n), self.st.active);
                }
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if n.tray.as_ref().is_some_and(tray::balloon_clicked) => {
                        // Not every program listens. Then its window has to do.
                        let front = wins::foreground();
                        let there = n.tray.as_ref().is_some_and(|i| tray::owner_pid(i) == tray::window_pid(front));
                        if !n.aumid.is_empty() && !there {
                            self.unanswered = Some((self.st.sender(&n), front));
                            self.later(Tick::Answer, 1000);
                        }
                    }
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::IslandDismiss(seq) => {
                let id = self.st.notif_islands.iter().find(|i| i.seq == seq).map_or(0, |i| i.toast.note.id);
                if id != 0 {
                    self.to.notes(notify::Cmd::Remove(id));
                    self.st.notes.retain(|n| n.id != id);
                }
                self.dismiss_island_seq(seq);
            }
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dismiss_all_islands();
                self.dirty |= topic::NOTES;
            }
            Act::TestNotification => self.say(tr("Notification island"), tr("Notifications now appear here")),
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy_code(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                // The one for a to-do may have to leave.
                self.set_field(None);
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.chose(&h);
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                // As in Windows, Shift with Restart leads to the recovery options.
                let shift = win::held(VK_SHIFT);
                self.close(false);
                self.save_now();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(shift),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                self.switch(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Airplane(on) => {
                self.st.net.airplane = Some(on);
                if on {
                    for x in [&mut self.st.net.wifi, &mut self.st.net.bluetooth] {
                        *x = x.map(|_| false);
                    }
                }
                self.switch(net::Cmd::Airplane(on));
                self.dirty |= topic::NET;
            }
            Act::Hotspot(on) => {
                self.st.net.hotspot = Some(on);
                self.switch(net::Cmd::Hotspot(on));
                self.dirty |= topic::NET;
            }
            Act::Vpn(name, on) => {
                let _ = self.to.net.send(net::Cmd::Vpn(name, on));
            }
            Act::Night(on) => {
                self.st.night = Some(on);
                // Windows may miss one of two changes made at the same time.
                self.later(Tick::Night, 150);
                self.dirty |= topic::POWER;
            }
            Act::AllDark(on) => {
                self.st.all_dark = on;
                util::thread("dark mode", move || util::set_all_dark(on));
                self.dirty |= topic::POWER;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                self.switch(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Device(id, connect) => {
                let _ = self.to.net.send(net::Cmd::Ask(id, connect));
            }
            Act::Connect(ssid, ask) => {
                (self.st.wifi_open, self.st.wifi_forget, self.st.wifi_show) = (None, None, false);
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Network(ssid) => {
                let open = (self.st.wifi_open.as_ref() != Some(&ssid)).then_some(ssid);
                self.set_field(None);
                self.forget_password();
                self.st.wifi_open = open;
                self.dirty |= topic::VIEW;
            }
            Act::Disconnect => {
                self.st.wifi_open = None;
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::ShowPassword => {
                self.st.wifi_show ^= true;
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::AskForget(ssid) => {
                self.st.wifi_forget = ssid;
                self.dirty |= topic::VIEW;
            }
            Act::Forget(ssid) => {
                (self.st.wifi_open, self.st.wifi_forget) = (None, None);
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Forget(ssid));
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            // Shown only once it is true: somebody relies on not being heard.
            Act::Quiet(on) => {
                let _ = self.to.audio.send(audio::Cmd::MuteMicrophones(on));
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),
            Act::CleanMemory => {
                if !self.st.cleaning_memory {
                    self.st.cleaning_memory = true;
                    self.dirty |= topic::STATS;
                    jobs::clean_memory(&self.link);
                }
            }

            Act::Wallpaper(p) => {
                if smooth_core::wallpaper_engine::is_project(&p) && smooth_platform::wallpaper_engine::is_elevated_mismatch() {
                    self.say("Wallpaper Engine runs as administrator", "Run Smooth as administrator or lower Wallpaper Engine priority");
                    return;
                }
                let (x, y) = self.screen(at.monitor).map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
                let single = self.screens.len() <= 1;
                if single {
                    self.st.wall_active.clear();
                }
                self.st.mark_wall_used(&p);
                self.dirty |= topic::WALL;
                let idx = (!single).then(|| self.shown.panel.as_ref().map(|x| x.monitor)).flatten().and_then(|m| self.screens.iter().position(|s| s.m.id == m)).map(|i| i as u32);
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p, x, y, idx);
                });
                self.after(Tick::Wallpaper, 400);
                jobs::wallpapers(&self.link, self.st.cfg.bar.wallpaper_engine);
            }
            Act::GpuTab(t) => {
                self.st.gpu_tab = t;
                self.dirty |= topic::STATS;
                self.after(Tick::Stats, 0);
            }
            Act::WallTab(t) => {
                self.st.wall_tab = t;
                self.dirty |= topic::WALL;
            }
            Act::WallEngine(cmd) => match cmd {
                WallCmd::Pause => {
                    self.st.wall_paused = true;
                    self.dirty |= topic::WALL;
                    util::thread("we pause", || {
                        smooth_platform::wallpaper_engine::control("pause");
                    });
                }
                WallCmd::Play => {
                    self.st.wall_paused = false;
                    self.dirty |= topic::WALL;
                    util::thread("we play", || {
                        smooth_platform::wallpaper_engine::control("play");
                    });
                }
                WallCmd::Open => {
                    self.expect();
                    self.close(false);
                    util::thread("we open", || {
                        smooth_platform::wallpaper_engine::open_ui();
                    });
                }
            },
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::RunDialog => self.run_dialog(),
            Act::Terminal(admin) => {
                self.expect();
                self.close(false);
                util::thread("terminal", move || {
                    let alias = std::env::var_os("LOCALAPPDATA").map(|dir| std::path::PathBuf::from(dir).join(r"Microsoft\WindowsApps\wt.exe"));
                    if let Some(wt) = alias.filter(|p| p.exists()) {
                        util::run(&wt.to_string_lossy(), "", admin);
                    } else if let Ok(root) = std::env::var("SystemRoot") {
                        util::run(&format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"), "", admin);
                    }
                });
            }
            Act::Game(id) => {
                let open: Vec<(isize, &str)> = self.st.wins.iter().map(|w| (w.hwnd, w.exe.as_str())).collect();
                match smooth_core::tasks::to_show(&self.st.steam.windows(&id, &open), self.st.active) {
                    Some(w) => {
                        self.close(false);
                        wins::activate(w);
                    }
                    // Running without a window: Steam knows better what to do.
                    None => self.launch(crate::views::steam::app(&id), false),
                }
            }
            Act::SteamStatus(s) => {
                if let Some(to) = crate::views::steam::status_link(s) {
                    self.st.steam_status = Some((s, self.st.steam.status, Instant::now() + Duration::from_secs(180)));
                    self.dirty |= topic::STEAM;
                    self.act(Act::Url(to.into()), at);
                }
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::OpenSoundSettings => {
                self.expect();
                self.close(false);
                util::thread("open-sound", notify::open_sound_settings);
            }
            Act::SteamHold(on) => {
                // It does so within a second; the next look shows what has come of it.
                if let Some(p) = &mut self.st.download {
                    (p.paused, p.speed) = (on, 0.0);
                }
                self.dirty |= topic::STEAM;
                util::thread("steam hold", move || smooth_platform::download::hold(on));
                self.cancel(Tick::Download);
                self.after(Tick::Download, 2000);
            }
            Act::Downloads => {
                // Steam takes a moment to answer a link, but its window can come at once.
                let own = |w: &&wins::Win| w.title == "Steam" && ["\\steamwebhelper.exe", "\\steam.exe"].iter().any(|e| w.exe.to_lowercase().ends_with(e));
                let window = self.st.wins.iter().find(own).map(|w| w.hwnd);
                match window {
                    Some(h) => {
                        self.close(false);
                        wins::activate(h);
                    }
                    None => {
                        self.expect();
                        self.close(false);
                    }
                }
                util::thread("open", || {
                    util::open("steam://open/downloads");
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Install => {
                if let Err(e) = crate::install::begin() {
                    self.say(tr("That did not work"), &e.message());
                }
            }
            Act::KeepSettings => {
                self.close(false);
                jobs::keep_settings(&self.link, self.st.cfg.clone());
            }
            Act::LoadSettings => {
                self.close(false);
                jobs::load_settings(&self.link);
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::EnableLiquidGlass => {
                self.st.glass_open = true;
                self.set(|c| c.look.enable_liquid());
                self.dirty |= topic::VIEW;
            }
            Act::ToggleGlassOptions => {
                self.st.glass_open = !self.st.glass_open;
                self.dirty |= topic::VIEW;
            }
            Act::ToggleAccentWheel => {
                self.st.accent_open = !self.st.accent_open;
                if self.st.accent_open {
                    let cur = smooth_core::color::Color::parse(&self.st.cfg.look.accent).unwrap_or(self.st.accent);
                    self.st.drafts.insert(Field::AccentHex, smooth_core::edit::TextBox::new(&cur.hex().to_uppercase()));
                }
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::AccentWheel => {}
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run(&util::explorer(), "", false);
                }
            }),
        }
        if done {
            self.leave_menu();
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| wins::minimized(w[i]));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    /// The program behind a notification has heard of the click, or it could not be told.
    pub fn clicked(&mut self, id: u32, app: &str, front: isize, told: bool) {
        self.dismiss(id);
        let own = |h: isize| self.st.owner.get(&h).is_some_and(|o| o == app);
        // Nothing came forward, but it has a window that could.
        let waits = self.st.active == front && !own(front) && self.st.wins.iter().any(|w| own(w.hwnd));
        if !told || waits {
            self.show(app);
        }
    }
    pub fn dismiss(&mut self, id: u32) {
        // Windows may have filed the message of a tray icon under a number of its own.
        let shown = self.st.toast.as_ref().map(|t| &t.note).filter(|n| n.id == 0 && id == 0);
        if let Some(filed) = shown.and_then(|c| self.st.notes.iter().find(|n| self.st.same_message(c, n))).map(|n| n.id) {
            self.to.notes(notify::Cmd::Remove(filed));
            self.st.notes.retain(|n| n.id != filed);
        }
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
        }
        self.put_away(id);
    }
    /// Show it no longer, though Windows still has it.
    fn put_away(&mut self, id: u32) {
        if id != 0 {
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        let seqs: Vec<u64> = self.st.notif_islands.iter().filter(|i| i.toast.note.id == id).map(|i| i.seq).collect();
        for seq in seqs {
            self.dismiss_island_seq(seq);
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let (x, y, place) = screen.on_desktop((at.x, at.y), at.from);
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, place);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn copy_code(&self, t: &str) -> bool {
        self.run.hands_off || clipboard::write_secret(self.link_host(), t)
    }
    /// Remember what was picked for what was typed.
    pub fn chose(&mut self, h: &Hit) {
        if let Some(what) = crate::search::habit(h) {
            let typed = self.st.draft(Field::Search).to_string();
            self.st.habits.learn(&typed, what, util::now());
            self.unsaved.habits = true;
            self.after(Tick::Save, 500);
        }
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Find => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                        self.written = Some(self.st.own.len() - 1);
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.st.wifi_show = false;
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                if let Some(url) = smooth_core::feeds::calendar(&text) {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                } else if !text.is_empty() {
                    self.say(tr("Only addresses that start with https:// work"), "");
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::AccentHex | Field::Github => self.set_field(None),
            Field::T3Chat => {
                if self.st.t3_chat.sending {
                    return;
                }
                let interim = std::mem::take(&mut self.st.t3_chat.partial_speech);
                self.stop_dictation();
                let text = match (text.is_empty(), interim.trim().is_empty()) {
                    (false, false) => format!("{text} {}", interim.trim()),
                    (true, false) => interim.trim().to_string(),
                    _ => text,
                };
                let shot = self.st.t3_chat.attached_shot.take();
                if text.is_empty() && shot.is_none() {
                    return;
                }
                let payload = match (&shot, text.is_empty()) {
                    (Some(p), true) => format!("Look at this picture of my screen: {p}"),
                    (Some(p), false) => format!("{text}\n\n[Picture of my screen: {p}]"),
                    (None, _) => text.clone(),
                };
                let shown = match (&shot, text.is_empty()) {
                    (Some(_), true) => "📎 Picture of the screen".to_string(),
                    (Some(_), false) => format!("{text}\n📎 Picture of the screen"),
                    (None, _) => text,
                };
                self.st.t3_chat.messages.push(smooth_core::agents::ChatMessage { id: "pending".into(), role: smooth_core::agents::ChatRole::User, text: shown, streaming: false });
                self.st.t3_chat.sending = true;
                self.st.t3_chat.error = None;
                let target = if self.st.t3_chat.composing_new { None } else { self.st.t3_chat.active_thread.clone() };
                let proj = self.st.t3_chat.new_project.clone();
                let prov = self.st.t3_chat.new_provider.as_deref().and_then(|pid| self.st.t3_chat.providers.iter().find(|p| p.id == pid).map(|p| (p.id.clone(), p.model.clone())));
                clear(self);
                jobs::t3_send(&self.link, target, proj, prov, payload);
                self.after(Tick::Agents, 450);
                self.dirty |= topic::T3CHAT | topic::VIEW;
            }
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::AccentHex => {
                if let Some(col) = smooth_core::color::Color::parse(&t) {
                    let hex = col.hex();
                    self.st.drafts.insert(Field::AccentHex, smooth_core::edit::TextBox::new(&hex.to_uppercase()));
                    self.set(|c| c.look.accent = hex);
                } else {
                    let cur = smooth_core::color::Color::parse(&self.st.cfg.look.accent).unwrap_or(self.st.accent);
                    self.st.drafts.insert(Field::AccentHex, smooth_core::edit::TextBox::new(&cur.hex().to_uppercase()));
                }
            }
            Field::Github => {
                let name = feeds::github_user(&t).to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            // Our own copies do not come by like those of others.
            if self.st.cfg.feeds.clipboard {
                self.keep(StashKind::Text(hex.clone()));
            }
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
