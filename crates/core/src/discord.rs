//! What Discord's window says, taken apart: its servers, its chats and the voice buttons.
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub name: String,
    pub unread: bool,
    pub mentions: u32,
    /// It is the one that is open.
    pub here: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    /// Where it is: `/channels/<server>/<channel>`.
    pub path: String,
    pub name: String,
    pub server: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub there: bool,
    /// `None` when its button is not to be seen.
    pub muted: Option<bool>,
    pub deaf: Option<bool>,
    /// The voice channel the user is in.
    pub call: Option<String>,
    pub servers: Vec<Server>,
    pub chat: Option<Chat>,
}

/// The bar of servers. Discord builds only the part of it that is to be seen, so what was seen before is kept, each at its place.
#[derive(Default)]
pub struct Rail {
    at: BTreeMap<u32, Server>,
    of: u32,
}
impl Rail {
    /// What is to be seen now, each with its place, counted from 1, out of `of`. `open` is the server that is open.
    pub fn see(&mut self, of: u32, mut seen: Vec<(u32, Server)>, open: &str) {
        if seen.is_empty() {
            return;
        }
        // Discord of old says no places.
        if of == 0 || seen.iter().any(|s| s.0 == 0) {
            self.at.clear();
            (1..).zip(&mut seen).for_each(|(n, s)| s.0 = n);
        }
        let old = std::mem::take(&mut self.at);
        // Where those that are still there were before: whoever came or went moved the others along.
        let moved: Vec<(u32, u32)> = old.iter().filter_map(|(p, o)| Some((*p, seen.iter().find(|s| s.1.name == o.name)?.0))).collect();
        // None of them, and another number: that is another account.
        if !moved.is_empty() || self.of == of {
            for (p, mut s) in old {
                if seen.iter().any(|n| n.1.name == s.name) {
                    continue;
                }
                let by = moved.iter().min_by_key(|m| m.0.abs_diff(p)).map_or(0, |m| m.1 as i64 - m.0 as i64);
                let Ok(to) = u32::try_from(p as i64 + by) else { continue };
                if (1..=of).contains(&to) {
                    s.here = s.name == open;
                    self.at.insert(to, s);
                }
            }
        }
        self.at.extend(seen);
        self.of = of;
    }
    pub fn all(&self) -> Vec<Server> {
        self.at.values().cloned().collect()
    }
}

/// Whether the user is muted and deafened. Two places tell of it, and each can lag behind: Discord's window says nothing new while
/// it is minimised, and its file is written a little later. So whoever changed last is believed, and so is what was pressed.
#[derive(Default)]
pub struct Voice {
    now: Option<(bool, bool)>,
    window: Option<(bool, bool)>,
    file: Option<(bool, bool)>,
}
impl Voice {
    pub fn now(&self) -> Option<(bool, bool)> {
        self.now
    }
    /// What each says at this moment, if it can be asked.
    pub fn heard(&mut self, window: Option<(bool, bool)>, file: Option<(bool, bool)>) {
        if self.now.is_none() {
            self.now = file.or(window);
        }
        for (new, old) in [(window, &mut self.window), (file, &mut self.file)] {
            if new.is_some() && new != *old {
                if old.is_some() {
                    self.now = new;
                }
                *old = new;
            }
        }
    }
    pub fn pressed(&mut self, now: (bool, bool)) {
        self.now = Some(now);
    }
    /// The file has had the time to follow a press by now.
    pub fn settle(&mut self) {
        self.now = self.file.or(self.now);
    }
}
/// What Discord has written down: muted, and deafened. Who hears nothing is not heard either.
pub fn saved(file: &str) -> Option<(bool, bool)> {
    let all: serde_json::Value = serde_json::from_str(file).ok()?;
    let v: serde_json::Value = serde_json::from_str(all.get("libdiscord.voice.self_mute_deaf")?.as_str()?).ok()?;
    let deaf = v.get("deaf")?.as_bool()?;
    Some((v.get("mute")?.as_bool()? || deaf, deaf))
}

/// What is said before a name: whether there is something new, and how often the user is mentioned.
fn news(label: &str) -> (bool, u32, &str) {
    let Some((first, rest)) = label.split_once(", ") else { return (false, 0, label) };
    if ["unread", "unread messages"].iter().any(|w| first.eq_ignore_ascii_case(w)) {
        return (true, 0, rest);
    }
    match first.split_once(' ') {
        Some((n, "mention" | "mentions")) if n.parse::<u32>().is_ok() => {
            // Both can be said, one after the other.
            (true, n.parse().unwrap_or(0), news(rest).2)
        }
        _ => (false, 0, label),
    }
}
pub fn server(label: &str, here: bool) -> Server {
    let (unread, mentions, name) = news(label.trim());
    Server { name: name.into(), unread, mentions, here }
}
/// `unread, general (text channel)` is `general`.
pub fn channel(label: &str) -> &str {
    let name = news(label.trim()).2;
    name.rsplit_once(" (").filter(|(_, kind)| kind.ends_with(')')).map_or(name, |x| x.0)
}
/// The chat and its server, from the title of the window.
pub fn title(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_suffix(" - Discord")?.trim();
    // `(3) #general`: how many are new.
    let s = s.strip_prefix('(').and_then(|r| r.split_once(") ")).filter(|(n, _)| n.parse::<u32>().is_ok()).map_or(s, |x| x.1);
    let (chat, server) = s.split_once(" | ").unwrap_or((s, ""));
    (!chat.is_empty()).then_some((chat, server))
}
/// The link to a chat. Nothing but numbers goes into it.
pub fn link(path: &str) -> Option<String> {
    let id = |s: &str| (15..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = path.strip_prefix("/channels/")?.split('/');
    let (server, chat) = (parts.next()?, parts.next()?);
    ((server == "@me" || id(server)) && id(chat) && parts.next().is_none()).then(|| format!("discord://-{path}"))
}
/// The one seen now comes first.
pub fn remember(all: &mut Vec<Chat>, c: &Chat, most: usize) -> bool {
    if all.first() == Some(c) {
        return false;
    }
    all.retain(|x| x.path != c.path);
    all.insert(0, c.clone());
    all.truncate(most);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_told_from_what_is_new() {
        let s = |l| {
            let s = server(l, false);
            (s.name, s.unread, s.mentions)
        };
        assert_eq!(s("Unread messages, Ann | Games"), ("Ann | Games".into(), true, 0));
        assert_eq!(s("1 mention, Rust, but fun"), ("Rust, but fun".into(), true, 1));
        assert_eq!(s("12 mentions, unread messages, Rust"), ("Rust".into(), true, 12));
        assert_eq!(s("Tea, cake"), ("Tea, cake".into(), false, 0), "a comma of its own");
        assert_eq!((channel("unread, general (text channel)"), channel("rules")), ("general", "rules"));
        assert_eq!(channel("plans (old) (text channel)"), "plans (old)");
    }
    #[test]
    fn the_title_names_the_chat() {
        assert_eq!(title("#general | Ann | Games - Discord"), Some(("#general", "Ann | Games")));
        assert_eq!(title("(3) @Ann - Discord"), Some(("@Ann", "")));
        assert_eq!((title("Discord"), title("Discord Updater"), title(" - Discord")), (None, None, None));
    }
    #[test]
    fn a_link_holds_only_numbers() {
        assert_eq!(link("/channels/123456789012345678/223456789012345678").as_deref(), Some("discord://-/channels/123456789012345678/223456789012345678"));
        assert!(link("/channels/@me/223456789012345678").is_some());
        for x in ["", "/channels/1/2", "/channels/123456789012345678", "/channels/@me/223456789012345678/x", "/settings/account", "/channels/@me/22345678901234567\" x"] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn who_is_muted_is_told_by_whoever_changed_last() {
        let (on, off) = (Some((true, false)), Some((false, false)));
        let mut v = Voice::default();
        v.heard(off, off);
        assert_eq!(v.now(), off);
        // Pressed while the window is minimised: it goes on saying the old.
        v.pressed((true, false));
        v.heard(off, off);
        assert_eq!(v.now(), on);
        v.heard(off, on);
        v.settle();
        assert_eq!(v.now(), on);
        // The window comes back and catches up, and then the user unmutes in Discord itself.
        v.heard(on, on);
        assert_eq!(v.now(), on);
        v.heard(off, on);
        assert_eq!(v.now(), off, "the window is first");
        v.heard(off, off);
        assert_eq!(v.now(), off);
        // By a shortcut, while the window is minimised.
        v.heard(off, on);
        assert_eq!(v.now(), on);
        // A press that came to nothing.
        v.pressed((false, false));
        v.heard(off, on);
        v.settle();
        assert_eq!(v.now(), on);
        let mut old = Voice::default();
        old.heard(on, None);
        old.pressed((false, false));
        old.settle();
        assert_eq!(old.now(), off, "without a file the press counts");
    }
    #[test]
    fn what_is_written_down_is_read() {
        let f = |m, d| saved(&format!(r#"{{"x":"1","libdiscord.voice.self_mute_deaf":"{{\"mute\":{m},\"deaf\":{d}}}"}}"#));
        assert_eq!((f(false, false), f(true, false), f(false, true)), (Some((false, false)), Some((true, false)), Some((true, true))));
        assert_eq!((saved(""), saved("{}"), saved(r#"{"libdiscord.voice.self_mute_deaf":"{"}"#)), (None, None, None));
    }
    #[test]
    fn servers_stay_in_order_when_they_scroll_out_of_sight() {
        let v = |from: u32, names: &str| names.chars().zip(from..).map(|(c, p)| (p, Server { name: c.into(), ..Default::default() })).collect::<Vec<_>>();
        let names = |r: &Rail| r.all().iter().map(|s| s.name.clone()).collect::<String>();
        let mut r = Rail::default();
        r.see(8, v(1, "abc"), "");
        r.see(8, v(6, "fgh"), "a");
        assert_eq!(names(&r), "abcfgh", "those between were never seen");
        assert!(r.all()[0].here);
        r.see(8, v(3, "cdef"), "d");
        assert_eq!(names(&r), "abcdefgh");
        assert!(!r.all()[0].here);
        r.see(8, vec![], "");
        assert_eq!(names(&r), "abcdefgh", "a page without the bar says nothing");
        // One is new at the top, and then one of those out of sight is gone.
        r.see(9, v(1, "xab"), "");
        assert_eq!(names(&r), "xabcdefgh");
        r.see(8, v(5, "efgh"), "");
        r.see(8, v(1, "xacd"), "");
        assert_eq!(names(&r), "xacdefgh");
        r.see(3, v(1, "pq"), "");
        assert_eq!(names(&r), "pq", "another account");
        r.see(0, v(0, "ab"), "");
        r.see(0, v(0, "bc"), "");
        assert_eq!(names(&r), "bc", "without places only what is to be seen");
    }
    #[test]
    fn the_newest_chat_is_first_and_there_once() {
        let c = |n: &str| Chat { path: n.into(), name: n.into(), server: String::new() };
        let mut v = vec![];
        assert!(["a", "b", "c", "a"].iter().all(|n| remember(&mut v, &c(n), 2)));
        assert!(!remember(&mut v, &c("a"), 2));
        assert_eq!(v, [c("a"), c("c")]);
    }
}
