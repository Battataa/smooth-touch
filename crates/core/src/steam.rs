//! What Steam writes down on this computer: the games, how far a download is, the favourites, the user's own status.
use crate::config::SteamCfg;
use crate::feeds::vdf;
use serde_json::Value;

/// A game in a library, installed or on its way there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    /// The number Steam knows it by.
    pub id: String,
    pub name: String,
    /// It can be played, even while an update is on its way.
    pub installed: bool,
    pub favourite: bool,
    pub load: Option<Load>,
    /// When it was played last, in seconds since 1970; 0 for never.
    pub played: i64,
    /// Where its files are; empty if they are not there.
    pub dir: String,
    /// Set for a program the user has added to the library that is not from Steam: where its icon is.
    pub added: Option<String>,
    /// The program itself, known only for what the user has added.
    pub exe: String,
    /// How long it has been played, in minutes.
    pub minutes: u64,
}
impl Game {
    /// Whether a running program belongs to it.
    fn owns(&self, exe: &str) -> bool {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        if self.added.is_some() {
            // Its folder may be anything, even one that is full of other programs.
            return !self.exe.is_empty() && same(&self.exe, exe);
        }
        !self.dir.is_empty() && exe.get(..self.dir.len()).is_some_and(|d| same(d, &self.dir)) && exe[self.dir.len()..].starts_with('\\')
    }
    /// The number its pictures and collections go by. A program that was added has a longer one to be started with.
    pub fn art(id: &str) -> String {
        id.parse::<u64>().ok().filter(|n| *n > u32::MAX as u64).map_or(id.into(), |n| (n >> 32).to_string())
    }
}

/// A download or an update that is not done yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// How much of the present step is done, 0–1.
    pub part: f32,
    pub step: Step,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Download,
    /// Everything is here and is being put in its place.
    Install,
    Paused,
}

/// What the user shows to friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offline,
    Online,
    Busy,
    Away,
    Invisible,
}

/// Everything the island and its panel need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// The program itself; empty when Steam is not on this computer.
    pub exe: String,
    pub games: Vec<Game>,
    pub status: Option<Status>,
    /// The numbers of the games that Steam says are running.
    pub running: Vec<String>,
}
impl Library {
    /// Which games are being played: what Steam says, and whatever has a window. `exes`: the programs of the open windows.
    pub fn playing(&self, exes: &[&str]) -> Vec<String> {
        let on = |g: &&Game| self.running.iter().any(|r| *r == g.id || *r == Game::art(&g.id)) || exes.iter().any(|e| g.owns(e));
        self.games.iter().filter(on).map(|g| g.id.clone()).collect()
    }
    /// The windows of a game, out of all those that are open.
    pub fn windows(&self, id: &str, open: &[(isize, &str)]) -> Vec<isize> {
        let game = self.games.iter().find(|g| g.id == id);
        open.iter().filter(|w| game.is_some_and(|g| g.owns(w.1))).map(|w| w.0).collect()
    }
}

// Bits of `StateFlags`.
const INSTALLED: u64 = 4;
const RUNNING: u64 = 1 << 8;
const PAUSED: u64 = 1 << 9;
const STARTED: u64 = 1 << 10;

/// Reads one `appmanifest_….acf`.
pub fn game(text: &str) -> Option<Game> {
    let first = |k: &str| vdf(text, k).first().copied();
    let number = |k: &str| first(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let (id, name) = (first("appid")?, first("name")?);
    // What several games share is no game.
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || name.starts_with("Steamworks") {
        return None;
    }
    let flags = number("StateFlags");
    let part = |done: u64, all: u64| if all > 0 { (done as f64 / all as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let (down, all) = (number("BytesDownloaded"), number("BytesToDownload"));
    let load = (flags & (RUNNING | PAUSED | STARTED) != 0).then(|| {
        if flags & PAUSED != 0 {
            Load { part: part(down, all), step: Step::Paused }
        } else if all > 0 && down >= all {
            Load { part: part(number("BytesStaged"), number("BytesToStage")), step: Step::Install }
        } else {
            Load { part: part(down, all), step: Step::Download }
        }
    });
    Some(Game {
        id: id.into(),
        name: name.into(),
        installed: flags & INSTALLED != 0,
        favourite: false,
        load,
        played: number("LastPlayed") as i64,
        dir: first("installdir").unwrap_or_default().into(),
        added: None,
        exe: String::new(),
        minutes: 0,
    })
}

/// How many minutes each game has been played, from `localconfig.vdf`.
pub fn minutes(text: &str) -> std::collections::HashMap<String, u64> {
    let (mut path, mut last, mut out): (Vec<&str>, &str, _) = (vec![], "", std::collections::HashMap::new());
    for l in text.lines().map(str::trim) {
        match l {
            "{" => path.push(last),
            "}" => {
                path.pop();
            }
            _ => {
                let mut q = l.split('"').skip(1).step_by(2);
                last = q.next().unwrap_or("");
                let (true, Some(v), [.., steam, apps, id]) = (last.eq_ignore_ascii_case("Playtime"), q.next().and_then(|v| v.parse().ok()), &path[..]) else { continue };
                if steam.eq_ignore_ascii_case("Steam") && apps.eq_ignore_ascii_case("apps") {
                    // Programs from elsewhere have such high numbers that Steam writes them down as negative ones.
                    let id = id.parse::<i64>().map_or(id.to_string(), |n| if n < 0 { n + (1 << 32) } else { n }.to_string());
                    out.insert(id, v);
                }
            }
        }
    }
    out
}

/// Reads `shortcuts.vdf`: the programs from elsewhere that the user has added to the library.
pub fn shortcuts(file: &[u8]) -> Vec<Game> {
    #[derive(Default)]
    struct Entry {
        number: u32,
        hidden: bool,
        played: u32,
        name: String,
        exe: String,
        dir: String,
        icon: String,
    }
    // Every field is its kind, its name and its value. Lists may hold lists.
    fn text<'a>(b: &mut &'a [u8]) -> Option<std::borrow::Cow<'a, str>> {
        let n = b.iter().position(|c| *c == 0)?;
        let s = String::from_utf8_lossy(&b[..n]);
        *b = &b[n + 1..];
        Some(s)
    }
    let (mut b, mut depth, mut e, mut out) = (file, 0, Entry::default(), vec![]);
    let bare = |s: &str| s.trim().trim_matches('"').to_string();
    while let Some((kind, rest)) = b.split_first() {
        b = rest;
        if *kind == 8 {
            // The end of a list; that of an entry is the second from outside.
            if depth == 2 {
                let e = std::mem::take(&mut e);
                if e.number != 0 && !e.name.is_empty() && !e.hidden {
                    let icon = if e.icon.is_empty() { bare(&e.exe) } else { bare(&e.icon) };
                    out.push(Game {
                        id: ((e.number as u64) << 32 | 0x0200_0000).to_string(),
                        name: e.name,
                        installed: true,
                        played: e.played as i64,
                        dir: bare(&e.dir),
                        added: Some(icon),
                        exe: bare(&e.exe),
                        ..Default::default()
                    });
                }
            }
            depth -= 1;
            if depth <= 0 {
                break;
            }
            continue;
        }
        let Some(name) = text(&mut b) else { break };
        match kind {
            0 => depth += 1,
            1 => {
                let Some(v) = text(&mut b) else { break };
                let to = match name.to_lowercase().as_str() {
                    "appname" => &mut e.name,
                    "exe" => &mut e.exe,
                    "startdir" => &mut e.dir,
                    "icon" => &mut e.icon,
                    _ => continue,
                };
                if depth == 2 {
                    *to = v.into_owned();
                }
            }
            2 => {
                let Some((v, rest)) = b.split_first_chunk::<4>() else { break };
                b = rest;
                let v = u32::from_le_bytes(*v);
                match name.to_lowercase().as_str() {
                    _ if depth != 2 => {}
                    "appid" => e.number = v,
                    "ishidden" => e.hidden = v != 0,
                    "lastplaytime" => e.played = v,
                    _ => {}
                }
            }
            // Something newer than this program: what follows cannot be understood.
            _ => break,
        }
    }
    out
}

/// The numbers of the games marked as favourites, from `cloud-storage-namespace-1.json`.
pub fn favourites(json: &str) -> Vec<String> {
    let all: Value = serde_json::from_str(json).unwrap_or_default();
    let entry = all.as_array().into_iter().flatten().filter_map(|e| e.get(1)).find(|e| e["key"] == "user-collections.favorite" && e["is_deleted"] != true);
    let list: Value = entry.and_then(|e| serde_json::from_str(e["value"].as_str()?).ok()).unwrap_or_default();
    list["added"].as_array().into_iter().flatten().filter_map(|n| n.as_u64()).map(|n| n.to_string()).collect()
}

/// The status the user chose, from `localconfig.vdf`.
pub fn status(text: &str, account: u32) -> Option<Status> {
    let line = text.lines().find(|l| l.contains(&format!("\"FriendStoreLocalPrefs_{account}\"")))?;
    let digits: String = line.split("ePersonaState").nth(1)?.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    Some(match digits.parse::<u32>().ok()? {
        0 => Status::Offline,
        // Looking to trade or to play counts as being there.
        1 | 5 | 6 => Status::Online,
        2 => Status::Busy,
        3 | 4 => Status::Away,
        7 => Status::Invisible,
        _ => return None,
    })
}

/// How well a file in Steam's cache serves as an upright cover; the lowest is the best.
pub fn cover(file: &str) -> Option<u8> {
    let f = file.to_lowercase();
    if !(f.ends_with(".jpg") || f.ends_with(".png")) {
        return None;
    }
    ["library_capsule", "library_600x900", "library_header", "header"].iter().position(|p| f.starts_with(p)).map(|i| i as u8)
}
/// The same for a wide picture.
pub fn banner(file: &str) -> Option<u8> {
    cover(file).filter(|n| *n >= 2)
}

/// The games in the order they are shown: as the user arranged them, then favourites, then the rest by name.
pub fn arranged<'a>(games: &'a [Game], cfg: &SteamCfg) -> Vec<&'a Game> {
    // What is on its way is shown in any case: it is what the island is telling about.
    let mut v: Vec<_> = games.iter().filter(|g| !cfg.favourites_only || g.favourite || g.load.is_some()).filter(|g| !cfg.hidden.contains(&g.id)).collect();
    let name = |g: &Game| g.name.chars().flat_map(|c| crate::search::fold(c).to_lowercase()).collect::<String>();
    v.sort_by_cached_key(|g| (cfg.order.iter().position(|o| *o == g.id).unwrap_or(usize::MAX), !g.favourite, name(g)));
    v
}

/// Those of them that were played not too long ago, the last one first.
pub fn recent<'a>(games: &[&'a Game], now: i64) -> Vec<&'a Game> {
    const LONG: i64 = 60 * 86400;
    let mut v: Vec<_> = games.iter().copied().filter(|g| g.installed && g.played > now - LONG).collect();
    v.sort_by_key(|g| std::cmp::Reverse(g.played));
    v
}

/// The download the island tells about: one that moves rather than one that waits, and the furthest of those.
pub fn current(games: &[Game]) -> Option<(&Game, Load)> {
    games.iter().filter_map(|g| Some((g, g.load?))).min_by(|a, b| (a.1.step == Step::Paused).cmp(&(b.1.step == Step::Paused)).then(b.1.step.cmp(&a.1.step)).then(b.1.part.total_cmp(&a.1.part)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manifest(flags: u64, down: (u64, u64), stage: (u64, u64)) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Hill Climb\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"{}\"\n\t\"BytesDownloaded\"\t\t\"{}\"\n\t\"BytesToStage\"\t\t\"{}\"\n\t\"BytesStaged\"\t\t\"{}\"\n}}",
            down.1, down.0, stage.1, stage.0
        )
    }
    #[test]
    fn a_download_goes_through_its_steps() {
        let g = |f, d, s| game(&manifest(f, d, s)).unwrap();
        let done = g(4, (90, 90), (200, 200));
        assert_eq!((done.name.as_str(), done.installed, done.load), ("Hill Climb", true, None));
        assert_eq!(g(1026, (25, 100), (10, 200)).load, Some(Load { part: 0.25, step: Step::Download }));
        assert!(!g(1026, (25, 100), (10, 200)).installed);
        // An update to a game that can still be played.
        assert!(g(4 | 2 | 256 | 1024, (0, 0), (0, 0)).installed);
        assert_eq!(g(1026, (100, 100), (150, 200)).load, Some(Load { part: 0.75, step: Step::Install }));
        assert_eq!(g(2 | 512, (50, 100), (0, 200)).load, Some(Load { part: 0.5, step: Step::Paused }));
        assert_eq!(g(6, (0, 100), (0, 200)).load, None, "an update that has not begun");
    }
    #[test]
    fn what_is_no_game_is_left_out() {
        assert_eq!(game("\"appid\" \"228980\"\n\"name\" \"Steamworks Common Redistributables\""), None);
        assert_eq!(game("\"appid\" \"..\\x\"\n\"name\" \"Odd\""), None);
        assert_eq!(game(""), None);
    }
    #[test]
    fn knows_what_is_being_played() {
        let game = |id: &str, dir: &str| Game { id: id.into(), dir: dir.into(), ..Default::default() };
        let own = Game { added: Some(String::new()), exe: r"D:\Own\b.exe".into(), ..game("12884901888033554432", r"D:\Own") };
        let mut l = Library { games: vec![game("1", r"C:\Common\Łódź"), game("2", r"C:\Common\Łódź 2"), game("3", ""), own], ..Default::default() };
        assert!(l.playing(&["", r"C:\Common\x.exe", r"D:\Own\other.exe"]).is_empty());
        assert_eq!(l.playing(&[r"c:\common\łódź 2\bin\x.exe"]), ["2"]);
        assert_eq!(l.playing(&[r"d:\own\B.exe"]), ["12884901888033554432"]);
        assert_eq!(l.windows("1", &[(5, r"C:\Common\Łódź\a.exe"), (6, r"C:\Common\Łódź 2\a.exe"), (7, "")]), [5]);
        l.running = vec!["3".into(), "3000000000".into()];
        l.games[3].id = ((3000000000u64 << 32) | 0x0200_0000).to_string();
        assert_eq!(l.playing(&[]), ["3", &l.games[3].id]);
    }
    #[test]
    fn reads_how_long_games_were_played() {
        let t = r#""UserLocalConfigStore"
{
    "Software"
    {
        "Valve"
        {
            "Steam"
            {
                "apps"
                {
                    "620"
                    {
                        "cloud"
                        {
                            "Playtime"  "1"
                        }
                        "Playtime"  "125"
                        "Playtime2wks"  "12"
                    }
                    "-1294967296"
                    {
                        "Playtime"  "2750"
                    }
                }
            }
        }
    }
    "apps"
    {
        "620"
        {
            "Playtime"  "9"
        }
    }
}"#;
        let m = minutes(t);
        assert_eq!((m.len(), m["620"], m["3000000000"]), (2, 125, 2750));
        assert!(minutes("}\n}\n\"Playtime\" \"1\"").is_empty());
    }
    #[test]
    fn reads_programs_from_elsewhere() {
        let text = |k: &str, v: &str| [&[1], k.as_bytes(), &[0], v.as_bytes(), &[0]].concat();
        let number = |k: &str, v: u32| [&[2], k.as_bytes(), &[0], &v.to_le_bytes()[..]].concat();
        let list = |k: &str, v: Vec<Vec<u8>>| [&[0], k.as_bytes(), &[0], &v.concat()[..], &[8]].concat();
        let entry = |n: &str, id: u32, name: &str, hidden: u32| {
            let tags = list("tags", vec![text("0", "favorite")]);
            list(
                n,
                vec![
                    number("appid", id),
                    text("AppName", name),
                    text("Exe", r#""D:\A b\a.exe""#),
                    text("StartDir", r#""D:\A b\""#),
                    text("icon", ""),
                    number("IsHidden", hidden),
                    number("LastPlayTime", 1_700_000_000),
                    tags,
                ],
            )
        };
        let mut file = list("shortcuts", vec![entry("0", 3000000000, "Łódź 3", 0), entry("1", 5, "Secret", 1), entry("2", 7, "Next", 0)]);
        file.push(8);
        let v = shortcuts(&file);
        assert_eq!(v.iter().map(|g| (g.name.as_str(), g.installed, g.played)).collect::<Vec<_>>(), [("Łódź 3", true, 1_700_000_000), ("Next", true, 1_700_000_000)]);
        assert_eq!((v[0].id.as_str(), Game::art(&v[0].id).as_str(), Game::art("620").as_str()), ("12884901888033554432", "3000000000", "620"));
        assert_eq!((v[0].dir.as_str(), v[0].added.as_deref()), (r"D:\A b\", Some(r"D:\A b\a.exe")));
        // Cut off anywhere it still ends well.
        for n in 0..file.len() {
            shortcuts(&file[..n]);
        }
    }
    #[test]
    fn reads_favourites() {
        let j = r#"[["user-collections.hidden",{"key":"user-collections.hidden","value":"{\"added\":[7]}"}],
            ["user-collections.favorite",{"key":"user-collections.favorite","timestamp":1,"value":"{\"id\":\"favorite\",\"added\":[620,10],\"removed\":[]}"}]]"#;
        assert_eq!(favourites(j), ["620", "10"]);
        assert!(favourites(&j.replace("\"timestamp\":1", "\"is_deleted\":true")).is_empty());
        assert!(favourites("").is_empty() && favourites("[[1],2]").is_empty());
    }
    #[test]
    fn reads_the_own_status() {
        let t = "\t\"FriendStoreLocalPrefs_5\"\t\t\"{\\\"ePersonaState\\\":7,\\\"strNonFriendsAllowedToMsg\\\":\\\"\\\"}\"";
        assert_eq!(status(t, 5), Some(Status::Invisible));
        assert_eq!(status(&t.replace(":7", ":3"), 5), Some(Status::Away));
        assert_eq!(status(t, 6), None, "somebody else's");
        assert_eq!(status(&t.replace(":7", ":99"), 5), None);
    }
    #[test]
    fn upright_covers_come_first() {
        let mut v = ["library_hero.jpg", "header.jpg", "logo.png", "library_600x900.jpg", "library_capsule_polish.jpg", "library_capsule.txt"];
        v.sort_by_key(|f| cover(f).unwrap_or(99));
        assert_eq!(v[..3], ["library_capsule_polish.jpg", "library_600x900.jpg", "header.jpg"]);
        assert_eq!(cover("library_hero_blur.jpg"), None);
        assert!(banner("library_header_polish.jpg") < banner("header.jpg") && banner("library_600x900.jpg").is_none());
    }
    #[test]
    fn the_order_of_the_user_comes_first() {
        let cfg = |order: &[&str], favourites_only| SteamCfg { order: order.iter().map(|s| s.to_string()).collect(), favourites_only, ..Default::default() };
        let g = |id: &str, name: &str, favourite| Game { id: id.into(), name: name.into(), installed: true, favourite, ..Default::default() };
        let mut all = vec![g("1", "Zoo", false), g("2", "Érable", false), g("3", "Maze", true), g("4", "Fox", false)];
        let ids = |v: Vec<&Game>| v.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(arranged(&all, &cfg(&[], false))), ["3", "2", "4", "1"]);
        assert_eq!(ids(arranged(&all, &cfg(&["1", "9", "4"], false))), ["1", "4", "3", "2"]);
        assert_eq!(ids(arranged(&all, &cfg(&[], true))), ["3"]);
        all[3].load = Some(Load { part: 0.1, step: Step::Download });
        assert_eq!(ids(arranged(&all, &cfg(&[], true))), ["3", "4"], "a download is not hidden");
        let hidden = SteamCfg { hidden: vec!["2".into(), "4".into()], ..Default::default() };
        assert_eq!(ids(arranged(&all, &hidden)), ["3", "1"], "unless the user hides it");
    }
    #[test]
    fn what_was_played_last_comes_first() {
        let day = 86400;
        let g = |id: &str, ago: i64, installed| Game { id: id.into(), installed, played: 1000 * day - ago * day, ..Default::default() };
        let all = [g("1", 5, true), g("2", 1, true), g("3", 90, true), g("4", 0, false), Game { installed: true, ..Default::default() }];
        let v = recent(&all.iter().collect::<Vec<_>>(), 1000 * day);
        assert_eq!(v.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["2", "1"]);
        let g = game("\"appid\" \"7\"\n\"name\" \"A\"\n\"installdir\" \"A B\"\n\"LastPlayed\" \"1700000000\"").unwrap();
        assert_eq!((g.played, g.dir.as_str()), (1_700_000_000, "A B"));
    }
    #[test]
    fn the_island_tells_about_what_moves() {
        let g = |id: &str, part, step| Game { id: id.into(), load: Some(Load { part, step }), ..Default::default() };
        let v = [g("1", 0.9, Step::Paused), g("2", 0.2, Step::Download), g("3", 0.4, Step::Download), Game::default()];
        assert_eq!(current(&v).unwrap().0.id, "3");
        assert_eq!(current(&v[..1]).unwrap().0.id, "1");
        assert!(current(&v[3..]).is_none());
    }
}
