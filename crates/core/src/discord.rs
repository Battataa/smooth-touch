//! What Discord's window says, taken apart: its servers, its chats and who a message goes to.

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
/// Whether the field for messages is the one of that chat. `field` is what Discord calls it: `Message #general`. What a
/// notification says may be more than the name: `Ann (#general, Text Channels)`.
pub fn goes_to(field: &str, wanted: &str) -> bool {
    let Some((_, to)) = field.split_once(' ') else { return false };
    let to = to.trim();
    let bare = |s: &str| s.trim().trim_start_matches(['#', '@']).to_lowercase();
    if bare(to).is_empty() {
        return false;
    }
    match wanted.rsplit_once(" (").and_then(|(_, inside)| inside.strip_suffix(')')) {
        // The channel, not whoever wrote there.
        Some(inside) if inside.starts_with('#') => to.starts_with('#') && bare(inside.split(',').next().unwrap_or("")) == bare(to),
        Some(inside) => bare(inside) == bare(to) || bare(wanted) == bare(to),
        None => bare(wanted) == bare(to),
    }
}
/// Whether a message on the screen, `chat-messages-<channel>-<message>`, is in the chat at that path.
pub fn is_in(message: &str, path: &str) -> bool {
    let chat = path.rsplit('/').next().unwrap_or("");
    let id = message.strip_prefix("chat-messages-").and_then(|r| r.split_once('-'));
    link(path).is_some() && id.is_some_and(|(c, _)| c == chat)
}
/// Whether a message on the screen is the one a notification told of. Both have signs of their own around the words.
pub fn says(message: &str, note: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let start: String = bare(note).chars().take(60).collect();
    start.chars().count() >= 2 && bare(message).contains(&start)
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
    fn a_message_goes_to_nobody_else() {
        assert!(goes_to("Message #general", "#general") && goes_to("Message @Ann", "Ann"));
        assert!(goes_to("Message #general", "Ann (#general, Text Channels)"));
        assert!(goes_to("Message Tea club", "Ann (Tea club)"));
        for (field, wanted) in [
            ("Message @Anna", "Ann"),
            ("Message #general", "Ann (#general-2, Text)"),
            ("Message @general", "Ann (#general, Text)"),
            ("Message @Ann", "Ann (#general, Text)"),
            ("Message", "Ann"),
            ("Message #", ""),
        ] {
            assert!(!goes_to(field, wanted), "{field} is not {wanted}");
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
    fn the_right_chat_is_known_by_what_is_in_it() {
        let (id, path) = ("chat-messages-223456789012345678-323456789012345678", "/channels/@me/223456789012345678");
        assert!(is_in(id, path));
        assert!(!is_in(id, "/channels/@me/223456789012345679") && !is_in(id, "/channels/@me/323456789012345678"));
        assert!(!is_in("chat-messages-", path) && !is_in("", path) && !is_in(id, ""));
        assert!(says("Ann said: are you **there**?, , 9:09 PM", "Are you there?"));
        assert!(!says("Ann said: hello, , 9:09 PM", "are you there?") && !says("Ann said: hello", "") && !says("Ann", "?!"));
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
