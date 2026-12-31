//! One contact owns a gesture until release or implicit capture loss.
use super::{App, Button, Grab, Instant, Slot, Tick, What};
use crate::state::{Act, Pill, Slide};
use crate::surface::Place;
use crate::views::topic;
use smooth_core::{
    config::{Edge, Island},
    stash::Sort,
    tablet::{self, Card, Reveal},
    touch::{coast, Axis, Gesture},
};
use smooth_platform::pointer::{Phase, Touch};
use smooth_platform::{media, wins};

#[derive(Default)]
pub struct State {
    pub(super) pen: Option<(i32, i32, u32)>,
    pub(super) ink: bool,
    pub(crate) pane_open: bool,
    pub(crate) checks: u8,
    finger: Option<Finger>,
    handle: Option<(isize, u32, i32, bool)>,
    momentum: Option<Throw>,
    pub(super) dispatch: bool,
}
impl State {
    pub(crate) fn active(&self) -> bool {
        self.finger.is_some() || self.handle.is_some()
    }
}
struct Target {
    h: isize,
    slot: Slot,
    what: What,
    agenda: Option<f32>,
}
struct Throw {
    target: Target,
    speed: f32,
    last: Instant,
}
struct Finger {
    target: Target,
    id: u32,
    start: (i32, i32),
    raw: (i32, i32),
    hit: Option<(Place, String)>,
    g: Gesture,
    mode: Mode,
}
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Apps,
    Media,
    Scrub(Option<isize>, f32),
    Card(isize),
    Wait,
    Brake,
    Drag,
    Pan,
    Pull,
    Collapse,
    Filter,
    Calendar,
    Ignore,
}

impl App {
    pub(super) fn invoke_keyboard(&mut self, h: isize) {
        smooth_platform::pointer::show_keyboard(h);
        self.touch.checks = 8;
        self.later(Tick::Pane, 70);
    }
    pub(crate) fn check_keyboard(&mut self) {
        if self.st.cfg.touch.auto_keyboard {
            self.touch.pane_open = false;
            self.touch.checks = 0;
            for s in &mut self.screens {
                if s.keyboard_top.take().is_some() {
                    self.dirty |= crate::views::topic::ALL;
                }
            }
            return;
        }
        let pane = smooth_platform::pointer::pane();
        self.touch.pane_open = pane.is_some();
        for s in &mut self.screens {
            let top = pane.filter(|r| r.left < s.m.x + s.m.w && r.right > s.m.x && r.top > s.m.y && r.top < s.m.y + s.m.h).map(|r| r.top);
            if s.keyboard_top != top {
                s.keyboard_top = top;
                self.dirty |= crate::views::topic::ALL;
            }
        }
        if self.touch.checks > 0 {
            self.touch.checks -= 1;
            self.after(Tick::Pane, 110);
        }
    }
    fn target_index(&self, t: &Target) -> Option<usize> {
        let n = self.index(t.h)?;
        (self.screens[n].surface(t.slot)?.what == t.what).then_some(n)
    }
    fn pan(&mut self, t: &Target, by: f32) -> bool {
        let Some(n) = self.target_index(t) else { return false };
        if let Some(max) = t.agenda {
            let old = self.st.agenda_scroll.min(max);
            self.st.agenda_scroll = (old + by).clamp(0., max);
            if self.st.agenda_scroll == old {
                return false;
            }
            self.dirty |= crate::views::topic::VIEW;
            return true;
        }
        self.screens[n].with(&self.st, self.motion, t.slot, |cx, s| s.page.pan(cx, &t.what, by)).is_some_and(|r| r.unwrap_or(false))
    }
    pub fn coast_touch(&mut self) {
        let Some(mut m) = self.touch.momentum.take() else { return };
        let now = Instant::now();
        let by = coast(&mut m.speed, (now - m.last).as_secs_f32());
        if self.pan(&m.target, by) && m.speed.abs() > 18. {
            m.last = now;
            self.touch.momentum = Some(m);
            self.after(Tick::Coast, 16);
        }
    }
    fn contact_press(&mut self, f: &Finger, button: Button, click: bool) {
        let (x, y) = f.start;
        // A result or notification can change while a tap is pending.
        let Some(n) = self.target_index(&f.target) else { return };
        let s = &self.screens[n];
        let (sx, sy) = (x + s.m.x, y + s.m.y);
        let (a, b) = s.point(x, y);
        let Some((slot, p)) = s.hit(&self.st, a, b) else { return };
        if slot != f.target.slot || p.and_then(|p| Some((p, s.spot(slot, p)?.0.label.as_str()))) != f.hit.as_ref().map(|(p, l)| (*p, l.as_str())) {
            return;
        }
        self.touch.dispatch = true;
        self.press(f.target.h, button, sx, sy);
        if click {
            self.release(f.target.h, button, sx, sy);
            if let Some(n) = self.index(f.target.h) {
                self.point(n, None);
            }
        }
        self.touch.dispatch = false;
    }
    pub fn hold_touch(&mut self) {
        if let Some(f) = self.touch.finger.take() {
            if f.mode == Mode::Wait && self.target_index(&f.target).is_some() {
                if let Some(n) = self.index(f.target.h) {
                    self.screens[n].glint(f.target.slot, None);
                }
                self.contact_press(&f, Button::Right, true);
            } else {
                self.touch.finger = Some(f);
            }
        }
    }
    pub(crate) fn cancel_touch(&mut self) {
        self.cancel(Tick::TouchHold);
        self.cancel(Tick::Coast);
        self.touch.momentum = None;
        if let Some((h, ..)) = self.touch.handle.take() {
            if let Some(n) = self.index(h) {
                self.screens[n].glint(Slot::Bar(Island::Pill), None);
                self.screens[n].pull_bar(0., self.motion.follow());
            }
        }

        if let Some(f) = self.touch.finger.take() {
            if let Some(n) = self.index(f.target.h) {
                self.screens[n].glint(f.target.slot, None);
            }
            if matches!(f.mode, Mode::Card(_)) {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            if f.mode == Mode::Drag {
                self.let_go();
            }
            if f.mode == Mode::Pull {
                self.pull_surface(&f.target, 0.);
            }
            if f.mode == Mode::Collapse {
                if let Some(n) = self.index(f.target.h) {
                    self.screens[n].pull_bar(0., self.motion.follow());
                }
            }
        }
    }
    fn pull_surface(&self, t: &Target, dy: f32) {
        if let Some(n) = self.index(t.h) {
            let s = &self.screens[n];
            if let Some(surface) = s.surface(t.slot) {
                let _ = surface.glass.lift((0.0, dy * s.scale), if dy == 0. { self.motion.follow() } else { None });
            }
        }
    }
    pub(super) fn touch_input(&mut self, h: isize, t: Touch) {
        let Some(n) = self.index(h) else { return };
        let s = &self.screens[n];
        let k = s.m.scale;
        let pen = self.touch.pen.map(|(x, y, ms)| (t.ms.wrapping_sub(ms), ((t.x - x) as f32).hypot((t.y - y) as f32) / k));
        if self.st.tablet && self.st.cfg.touch.palm_rejection && t.phase != Phase::Cancel && tablet::palm(t.contact.0 as f32 / k, t.contact.1 as f32 / k, pen) {
            if self.touch.finger.as_ref().is_some_and(|f| f.id == t.id) || self.touch.handle.is_some_and(|(_, id, _, _)| id == t.id) {
                self.cancel_touch();
            }
            return;
        }
        if let Some((owner, id, y, dragged)) = self.touch.handle {
            if (owner, id) != (h, t.id) {
                return;
            }
            if t.phase == Phase::Cancel {
                return self.cancel_touch();
            }
            let dir = if self.st.cfg.bar.edge == Edge::Bottom { 1. } else { -1. };
            let travel = (y - t.y) as f32 * dir / k;
            let monitor = s.m.id;
            if t.phase == Phase::Up {
                self.touch.handle = None;
                s.glint(Slot::Bar(Island::Pill), None);
                s.pull_bar(0., self.motion.follow());
                let action = if !dragged && travel.abs() < 10. { Reveal::Bar } else { tablet::reveal(travel) };
                match action {
                    Reveal::Cancel => {
                        self.revealed = None;
                        self.cancel(Tick::TouchHide);
                    }
                    Reveal::Bar => {
                        self.revealed = Some(monitor);
                        self.later(Tick::TouchHide, 4500);
                    }
                    Reveal::Switcher => {
                        self.revealed = None;
                        self.cancel(Tick::TouchHide);
                        self.windows();
                        self.switch_all = self.st.wins.iter().map(|w| w.hwnd).collect();
                        self.st.switch.clone_from(&self.switch_all);
                        self.st.selected = 0;
                        self.st.drafts.remove(&crate::state::Field::Filter);
                        self.open(What::Switcher, Some(monitor), None);
                    }
                }
                self.look_around();
            } else if travel > 5. {
                self.touch.handle = Some((owner, id, y, dragged || travel > 10.));
                s.pull_bar(dir * (54. - travel).clamp(0., 54.), None);
                self.revealed = Some(monitor);
                self.later(Tick::TouchHide, 4500);
                self.aside();
                self.screens[n].glint(Slot::Bar(Island::Pill), Some(self.screens[n].point(t.x - self.screens[n].m.x, t.y - self.screens[n].m.y)));
            }
            return;
        }
        if t.phase == Phase::Down && s.handle && !self.touch.active() && matches!(self.grab, Grab::None) {
            let (x, y) = s.desktop_point(t.x, t.y);
            let on_handle = match s.hit(&self.st, x, y) {
                None => true,
                Some((Slot::Bar(Island::Pill), place)) => {
                    let act = place.and_then(|p| s.spot(Slot::Bar(Island::Pill), p)).map(|(spot, _)| &spot.act);
                    matches!(act, None | Some(Act::RevealBar | Act::None))
                }
                _ => false,
            };
            if on_handle {
                self.touch.handle = Some((h, t.id, t.y, false));
                return;
            }
        }
        if t.phase == Phase::Down {
            if self.touch.active() || !matches!(self.grab, Grab::None) {
                return;
            }
            let stopped = self.touch.momentum.is_some();
            self.cancel_touch();
            let Some(n) = self.index(h) else { return };
            let s = &self.screens[n];
            let raw = (t.x - s.m.x, t.y - s.m.y);
            let start = if self.st.tablet { s.touch_point(&self.st, raw) } else { raw };
            self.last = (t.x, t.y);
            let (x, y) = s.point(start.0, start.1);
            let Some((slot, place)) = s.hit(&self.st, x, y) else {
                if !self.covered.contains(&s.m.id) {
                    self.revealed = Some(s.m.id);
                    self.later(Tick::TouchHide, 2500);
                    self.look_around();
                }
                return;
            };
            let surface = s.surface(slot).unwrap();
            s.glint(slot, Some((x, y)));
            let what = surface.what.clone();
            let hit = place.and_then(|p| Some((p, s.spot(slot, p)?.0.label.clone())));
            let act_down = place.and_then(|p| s.spot(slot, p)).map(|(spot, _)| &spot.act);
            let kb_drag = what == What::Keyboard && matches!(act_down, None | Some(Act::KeyDrag));
            let agenda = surface.page.out.day.filter(|(r, _)| r.contains(x - surface.rect.x, y - surface.rect.y)).map(|(_, max)| max);
            let finger = Finger {
                target: Target { h, slot, what, agenda },
                id: t.id,
                start,
                raw,
                hit,
                g: Gesture::new(t.ms),
                mode: if kb_drag {
                    Mode::Drag
                } else if stopped {
                    Mode::Brake
                } else {
                    Mode::Wait
                },
            };
            if kb_drag {
                // Start keyboard drag immediately on finger-down (zero deadzone, works horizontally & vertically).
                self.contact_press(&finger, Button::Left, false);
                self.touch.finger = Some(finger);
            } else {
                self.touch.finger = Some(finger);
                if !stopped {
                    self.after(Tick::TouchHold, 550);
                }
            }
            return;
        }
        if !self.touch.finger.as_ref().is_some_and(|f| f.id == t.id && f.target.h == h) {
            return;
        }
        if t.phase == Phase::Cancel {
            return self.cancel_touch();
        }
        let mut f = self.touch.finger.take().unwrap();
        let end = t.phase == Phase::Up;
        let Some(n) = self.index(h) else {
            self.cancel(Tick::TouchHold);
            return;
        };
        let s = &self.screens[n];
        let (x, y) = (t.x - s.m.x, t.y - s.m.y);
        s.glint(f.target.slot, (!end).then(|| s.point(x, y)));
        let (dx, dy) = s.point(x - f.raw.0, y - f.raw.1);
        let mut step = f.g.sample(dx, dy, t.ms);
        let dir = if self.st.cfg.bar.edge == Edge::Bottom { 1. } else { -1. };
        if f.mode != Mode::Drag && self.target_index(&f.target).is_none() {
            self.touch.finger = Some(f);
            return self.cancel_touch();
        }
        if end || f.g.axis != Axis::Pending {
            self.cancel(Tick::TouchHold);
        }
        if matches!(f.mode, Mode::Wait | Mode::Brake) && f.g.axis != Axis::Pending {
            let slot = f.target.slot;
            let s = &self.screens[n];
            let (a, b) = s.point(f.start.0, f.start.1);
            let act = s.hit(&self.st, a, b).and_then(|(_, p)| s.spot(slot, p?)).map(|(spot, _)| &spot.act);
            let horizontal = f.g.axis == Axis::Horizontal;
            let surface = s.surface(slot).unwrap();
            let in_list = surface.page.out.body.is_some_and(|(r, _)| r.contains(a - surface.rect.x, b - surface.rect.y));
            let calendar = surface.page.out.leaves.is_some_and(|r| r.contains(a - surface.rect.x, b - surface.rect.y));
            let can_pan = match f.target.agenda {
                Some(max) => {
                    if dy > 0. {
                        self.st.agenda_scroll > 0.
                    } else {
                        self.st.agenda_scroll < max
                    }
                }
                None => in_list && surface.page.can_pan(-dy),
            };
            step = dy;
            let tablet = if self.st.tablet {
                match (&f.target.what, act) {
                    (What::Switcher, Some(Act::Window(win))) => Some(Mode::Card(*win)),
                    (What::Island(Island::Apps), _) if horizontal => Some(Mode::Apps),
                    (What::Island(Island::Pill), _) if horizontal && self.st.pill(s.m.id) == Pill::Media => Some(Mode::Media),
                    (What::Island(Island::Status), _) if horizontal && self.st.cfg.touch.direct_scrub_sliders => {
                        let light = self.st.screens.iter().find(|l| l.monitor == s.m.id && a >= surface.rect.cx());
                        Some(Mode::Scrub(light.map(|l| l.monitor), light.map_or(self.st.sound.volume, |l| l.level)))
                    }
                    (What::Island(Island::Utility), _) => Some(Mode::Ignore),
                    (What::Island(_), _) if !horizontal && dy * dir > 0. && self.st.cfg.touch.compact_bar && self.revealed == Some(s.m.id) => Some(Mode::Collapse),
                    _ => None,
                }
            } else {
                None
            };
            f.mode = if f.target.what == What::Keyboard && matches!(act, None | Some(Act::KeyDrag | Act::KeyTap(smooth_core::touch_kb::KeyAction::Space))) {
                self.contact_press(&f, Button::Left, false);
                if matches!(self.grab, Grab::None) {
                    Mode::Ignore
                } else {
                    Mode::Drag
                }
            } else if let Some(mode) = tablet {
                mode
            } else if matches!(f.target.what, What::Island(_)) || matches!(act, Some(Act::Window(_))) || horizontal && matches!(act, Some(Act::Slide(_))) {
                self.contact_press(&f, Button::Left, false);
                if matches!(self.grab, Grab::None) {
                    Mode::Ignore
                } else {
                    Mode::Drag
                }
            } else if horizontal {
                if calendar {
                    Mode::Calendar
                } else if f.target.what == What::Clips {
                    Mode::Filter
                } else {
                    Mode::Ignore
                }
            } else if dy * dir > 0. && !can_pan && matches!(f.target.what, What::Home | What::Quick(_) | What::Start | What::Clips) {
                Mode::Pull
            } else if calendar && f.target.agenda.is_none() {
                Mode::Ignore
            } else {
                Mode::Pan
            };
        }
        match f.mode {
            Mode::Apps if end => {
                let list: Vec<_> = self.st.tasks_on(self.screens[n].m.id).into_iter().flat_map(|t| t.windows).collect();
                let index = list.iter().position(|w| *w == self.st.active).unwrap_or(0);
                if let Some(i) = tablet::cycle(index, list.len(), dx) {
                    self.close(false);
                    wins::activate(list[i]);
                }
            }
            Mode::Media if end && dx.abs() >= 52. => {
                let _ = self.to.media.send(if dx < 0. { media::Cmd::Next } else { media::Cmd::Prev });
            }
            Mode::Scrub(m, start) => {
                let value = tablet::scrub(start, dx);
                self.slide_to(&m.map_or(Slide::Volume, Slide::Brightness), value);
                self.st.scrub_light = m.map(|_| value);
                self.volume_shown();
            }
            Mode::Card(win) => {
                let s = &self.screens[n];
                let action = tablet::card(dx, dy, x as f32 / s.scale, s.ctx.w);
                let target = if let Card::Snap(right) = action { wins::split(s.m.id, right) } else { None };
                if end {
                    self.shown.cargo = None;
                    if self.panel() == Some(&What::Switcher) && self.st.switch.contains(&win) && wins::exists(win) {
                        if action == Card::Close {
                            wins::close(win);
                            self.st.switch.retain(|w| *w != win);
                            self.switch_all.retain(|w| *w != win);
                            self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                            self.after(Tick::Windows, 300);
                            if self.st.switch.is_empty() {
                                self.end_switch(true);
                            }
                        } else if let Some(place) = target {
                            self.end_switch(false);
                            if wins::move_to(win, &place) {
                                wins::activate(win);
                            }
                        }
                    }
                    self.dirty |= topic::VIEW;
                } else {
                    self.shown.cargo = Some(crate::overlay::Cargo { win, at: (t.x, t.y), grip: (115., 85.), home: Default::default(), to: target });
                    let s = &mut self.screens[n];
                    let _ = s.haul(&self.st, self.motion, self.shown.cargo.as_ref(), 0);
                    s.card_feedback(dy, (t.x, t.y));
                }
            }
            Mode::Wait if end => self.contact_press(&f, Button::Left, true),
            Mode::Drag => {
                self.touch.dispatch = true;
                self.moved(h, t.x, t.y);
                self.touch.dispatch = false;
                if end {
                    if matches!(self.grab, Grab::Press { .. }) {
                        self.let_go()
                    } else {
                        self.touch.dispatch = true;
                        self.release(h, Button::Left, t.x, t.y);
                        self.touch.dispatch = false;
                    }
                }
            }
            Mode::Pan => {
                self.pan(&f.target, -step);
                if end && !self.motion.reduced && f.g.speed.abs() > 80. {
                    self.touch.momentum = Some(Throw { target: f.target, speed: -f.g.speed, last: Instant::now() });
                    self.after(Tick::Coast, 16);
                    return;
                }
            }
            Mode::Pull => {
                if end {
                    self.pull_surface(&f.target, 0.);
                    if f.g.dismiss(dir) {
                        self.close(true);
                    }
                } else {
                    self.pull_surface(&f.target, dir * (dy * dir).clamp(0., 180.));
                }
            }
            Mode::Collapse => {
                let s = &self.screens[n];
                if end {
                    s.pull_bar(0., self.motion.follow());
                    if dy * dir >= 24. || f.g.dismiss(dir) {
                        self.revealed = None;
                        self.cancel(Tick::TouchHide);
                        self.look_around();
                    }
                } else {
                    s.pull_bar(dir * (dy * dir).clamp(0., 60.), None);
                }
            }
            Mode::Calendar if end && dx.abs() > 45. => {
                let direction = if dx < 0. { 1 } else { -1 };
                self.st.day = if self.st.month { self.st.day.add_months(direction) } else { self.st.day.add(direction as i64 * 7) };
                self.st.agenda_scroll = 0.;
                self.dirty |= crate::views::topic::VIEW;
            }
            Mode::Filter if end && dx.abs() > 45. => {
                let i = Sort::ALL.iter().position(|v| *v == self.st.sort).unwrap_or(0);
                let next = if dx < 0. { (i + 1).min(Sort::ALL.len() - 1) } else { i.saturating_sub(1) };
                self.sort_clips(Sort::ALL[next]);
            }
            _ => {}
        }
        if !end {
            self.touch.finger = Some(f);
        }
    }
}
