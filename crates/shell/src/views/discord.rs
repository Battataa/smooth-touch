//! The Discord island and its panel: the voice buttons, what was written lately, and the ways to chats and servers.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const VOICE: f32 = 58.0;
const GAP: f32 = 10.0;
const ROW: f32 = 48.0;
const LINE: f32 = 36.0;
const TITLE: f32 = 26.0;
/// The field for an answer, with a line above it that says to whom.
const WRITE: f32 = 62.0;
/// How many chats are remembered.
pub const RECENT: usize = 5;
const NOTES: usize = 5;

/// What Discord has said and nobody has looked at yet, the newest first.
pub fn notes(st: &State) -> Vec<&Note> {
    st.notes.iter().filter(|n| n.app == "Discord" || n.aumid.to_ascii_lowercase().contains("discord")).take(NOTES).collect()
}
/// Its icon is that of the program.
pub fn mark(ui: &mut Ui, r: Rect) {
    match ui.st.apps.iter().find(|a| a.name == "Discord").map(|a| a.id.clone()) {
        Some(id) => ui.picture(&IconRef::App(id), r.center(20.0, 20.0)),
        None => ui.p.icon(g::CHAT, r, 16.0, ui.c.dim),
    }
}
/// The two voice buttons: what they show, what they are called, and what a press does.
pub fn voice(st: &State) -> [Option<(char, bool, &'static str, Act)>; 2] {
    let l = &st.discord.look;
    [
        l.muted.map(|on| (if on { g::MIC_OFF } else { g::MIC }, on, if on { "Unmute" } else { "Mute" }, Act::DiscordMute(!on))),
        l.deaf.map(|on| (g::HEADPHONES, on, if on { "Undeafen" } else { "Deafen" }, Act::DiscordDeafen(!on))),
    ]
}
/// There is no picture of crossed out headphones, so the line is drawn.
pub fn sign(ui: &Ui, glyph: char, off: bool, r: Rect, size: f32, col: Color) {
    ui.p.icon(glyph, r, size, col);
    if off && glyph == g::HEADPHONES {
        let d = size * 0.5;
        for i in 0..=24 {
            let t = d * (i as f32 / 12.0 - 1.0);
            ui.p.circle(r.cx() + t, r.cy() + t, 0.85, col);
        }
    }
}
/// What the island says, in words.
pub fn detail(st: &State) -> String {
    let l = &st.discord.look;
    let mentions: u32 = l.servers.iter().map(|s| s.mentions).sum();
    let mut v: Vec<String> = l.call.iter().cloned().collect();
    v.extend((mentions > 0).then(|| if mentions == 1 { "1 mention".to_string() } else { format!("{mentions} mentions") }));
    v.join(", ")
}

/// How high the list is.
fn list(st: &State) -> f32 {
    let d = &st.discord;
    let part = |n: usize, row: f32| if n == 0 { 0.0 } else { TITLE + n as f32 * row + 6.0 };
    part(notes(st).len(), ROW) + part(d.recent.len(), LINE) + part(d.look.servers.len(), LINE)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let write = if st.discord.reply.is_some() { WRITE + GAP } else { 0.0 };
    let list = if st.discord.look.there { list(st).max(LINE) } else { 90.0 };
    (360.0, (PAD * 2.0 + HEAD + GAP + VOICE + GAP + write + list).min(ctx.h - 90.0).min(620.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(GAP);
    let d = &st.discord;
    if let Some(app) = st.apps.iter().find(|x| x.name == "Discord") {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::WINDOW, "Open Discord", Act::App(app.id.clone()));
    }
    mark(ui, head.cut_left(26.0));
    head.cut_left(6.0);
    ui.text("Discord", head, 15.0, 600, c.text);
    if !d.look.there {
        return ui.empty(a, g::CHAT, "Discord is not running", "");
    }
    let r = a.cut_top(VOICE);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(12.0, 9.0);
    if d.look.call.is_some() {
        let b = q.cut_right(40.0);
        ui.p.fill(b, 20.0, c.bad.alpha(0.22));
        ui.p.icon(g::HANG_UP, b, 16.0, c.bad);
        ui.spot(b, "Leave the call", 20.0, Act::DiscordLeave).tip = Some("Leave the call".into());
        q.cut_right(8.0);
    }
    for (glyph, off, label, act) in voice(st).into_iter().flatten().rev() {
        let b = q.cut_right(40.0);
        ui.plate(b, 20.0, if off { c.bad.alpha(0.22) } else { c.track });
        sign(ui, glyph, off, b, 16.0, if off { c.bad } else { c.text });
        ui.spot(b, label, 20.0, act).tip = Some(label.into());
        q.cut_right(8.0);
    }
    let (title, sub) = match &d.look.call {
        Some(call) => (call.as_str(), "In a voice channel"),
        None if d.look.muted.is_none() => ("Voice", "Discord shows no voice buttons"),
        None => ("Voice", "Not in a call"),
    };
    ui.text(title, rect(q.x, q.y + 1.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(sub, rect(q.x, q.y + 21.0, q.w, 17.0), 12.0, 400, c.dim);
    if let Some(to) = &d.reply {
        let mut w = a.cut_bottom(WRITE);
        a.cut_bottom(GAP);
        let mut line = w.cut_top(24.0);
        ui.icon_button(line.cut_right(24.0), g::CLOSE, tr("Cancel"), Act::DiscordReply(None));
        ui.text(&format!("To {}", to.name), line, 12.5, 600, c.dim);
        w.cut_top(2.0);
        let send = w.cut_right(36.0);
        w.cut_right(6.0);
        ui.field(w, Field::Reply, "Write a message", None, 13.0);
        let ready = !st.draft(Field::Reply).trim().is_empty();
        ui.p.fill(send, 18.0, if ready { c.accent } else { c.track });
        ui.p.icon(g::SEND, send, 15.0, if ready { c.on_accent } else { c.faint });
        if ready {
            let label = "Put it into Discord's message field";
            ui.spot(send, label, 18.0, Act::Submit(Field::Reply)).tip = Some(label.into());
        }
    }
    ui.out.body = Some((a, list(st)));
}

fn heading(ui: &Ui, a: &mut Rect, s: &str) {
    ui.text(s, a.cut_top(TITLE), 12.5, 600, ui.c.dim);
}
/// The button at the end of a line, to write there.
fn answer(ui: &mut Ui, r: &mut Rect, to: Reply) {
    let b = r.cut_right(30.0).center(28.0, 28.0);
    let label = format!("Write to {}", to.name);
    ui.icon_button(b, g::SEND, &label, Act::DiscordReply(Some(to)));
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let d = &st.discord;
    let notes = notes(st);
    if !notes.is_empty() {
        heading(ui, &mut a, "New messages");
        for n in &notes {
            let mut r = a.cut_top(ROW);
            ui.spot(r.inset(0.0, 1.0), &format!("{}. {}", n.title, n.body), 12.0, Act::NoteOpen(n.id));
            r.cut_left(6.0);
            ui.sender(n, r.cut_left(32.0).center(30.0, 30.0));
            r.cut_left(10.0);
            answer(ui, &mut r, Reply { name: n.title.clone(), to: ReplyTo::Note(n.id) });
            ui.text(&n.title, rect(r.x, r.y + 5.0, r.w - 6.0, 19.0), 13.0, 600, c.text);
            ui.text(&n.body.replace('\n', " "), rect(r.x, r.y + 24.0, r.w - 6.0, 18.0), 12.0, 400, c.dim);
        }
        a.cut_top(6.0);
    }
    if !d.recent.is_empty() {
        heading(ui, &mut a, "Recent chats");
        for x in &d.recent {
            let mut r = a.cut_top(LINE);
            ui.spot(r.inset(0.0, 1.0), &x.name, 12.0, Act::DiscordChat(x.path.clone()));
            r.cut_left(8.0);
            answer(ui, &mut r, Reply { name: x.name.clone(), to: ReplyTo::Chat(x.path.clone()) });
            let w = (ui.p.measure(&x.name, 13.0, 600).ceil() + 2.0).min(r.w * 0.62);
            ui.text(&x.name, r.cut_left(w), 13.0, 600, c.text);
            r.cut_left(8.0);
            ui.text(&x.server, r, 12.0, 400, c.faint);
        }
        a.cut_top(6.0);
    }
    if !d.look.servers.is_empty() {
        heading(ui, &mut a, "Servers");
        for s in &d.look.servers {
            let mut r = a.cut_top(LINE);
            let hit = r.inset(0.0, 1.0);
            if s.here {
                ui.plate(hit, 12.0, c.card);
            }
            ui.spot(hit, &s.name, 12.0, Act::DiscordServer(s.name.clone()));
            r.cut_left(8.0);
            let b = r.cut_left(26.0).center(24.0, 24.0);
            ui.plate(b, 8.0, c.track);
            let first: String = s.name.chars().find(|x| x.is_alphanumeric()).map(|x| x.to_uppercase().collect()).unwrap_or_default();
            ui.center(&first, b, 12.0, 600, c.dim);
            r.cut_left(10.0);
            let mut end = r.cut_right(34.0);
            if s.mentions > 0 {
                let b = end.cut_right(30.0).center(26.0, 18.0);
                ui.p.fill(b, 9.0, c.bad);
                ui.center(&if s.mentions > 99 { "99+".into() } else { s.mentions.to_string() }, b, 11.0, 600, Color::WHITE);
            } else if s.unread {
                ui.p.circle(end.right() - 15.0, end.cy(), 3.5, c.text);
            }
            ui.text(&s.name, r, 13.0, if s.unread { 600 } else { 400 }, if s.unread || s.here { c.text } else { c.dim });
        }
    }
}
/// Whether the panel is what somebody looks at.
pub fn open(w: Option<&What>) -> bool {
    w == Some(&What::Widget(Island::Discord))
}
