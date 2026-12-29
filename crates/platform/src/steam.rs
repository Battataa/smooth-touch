//! The Steam library, read from the files Steam keeps on this computer. Nothing is asked of Steam or the network.
use crate::apps::{steam_libs, wait_loop, Source};
use crate::image::{self, Pixels};
use crate::util::{reg_keys, reg_text, reg_u32};
use crate::Post;
use smooth_core::steam::{self, Library, Status};
use std::path::{Component, Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const KEY: &str = r"Software\Valve\Steam";
const PROCESS: &str = r"Software\Valve\Steam\ActiveProcess";

fn root() -> Option<PathBuf> {
    reg_text(HKEY_CURRENT_USER, KEY, "SteamPath").filter(|p| !p.is_empty()).map(|p| PathBuf::from(p.replace('/', "\\")))
}
/// The account that is signed in, 0 for nobody.
fn signed_in() -> u32 {
    let of = |name| reg_u32(HKEY_CURRENT_USER, PROCESS, name).unwrap_or(0);
    if of("pid") == 0 {
        0
    } else {
        of("ActiveUser")
    }
}
fn entries(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path())
}
fn cloud(user: &Path) -> PathBuf {
    user.join(r"config\cloudstorage")
}
const COLLECTIONS: &str = "cloud-storage-namespace-1.json";
/// The folder of the account that is signed in, or of the one that was here last.
fn user(root: &Path, account: u32) -> Option<PathBuf> {
    let all = root.join("userdata");
    let own = all.join(account.to_string());
    if account != 0 && own.is_dir() {
        return Some(own);
    }
    entries(&all).filter_map(|p| Some((cloud(&p).join(COLLECTIONS).metadata().ok()?.modified().ok()?, p))).max().map(|p| p.1)
}

/// Slow; for a worker thread.
pub fn library() -> Library {
    let mut l = root().map_or(Library::default(), |r| read(&r, &steam_libs(), signed_in()));
    l.running = running();
    l
}
/// What Steam says is running. After a crash of Steam that may be wrong, so it only counts while Steam is there.
fn running() -> Vec<String> {
    if reg_u32(HKEY_CURRENT_USER, PROCESS, "pid").unwrap_or(0) == 0 {
        return vec![];
    }
    let apps = format!(r"{KEY}\Apps");
    let mut v = reg_keys(HKEY_CURRENT_USER, &apps);
    v.retain(|id| reg_u32(HKEY_CURRENT_USER, &format!(r"{apps}\{id}"), "Running") == Some(1));
    v.extend(reg_u32(HKEY_CURRENT_USER, KEY, "RunningAppID").filter(|id| *id != 0).map(|id| id.to_string()));
    v.sort();
    v.dedup();
    v
}
/// Whether there is anything of a download: its folder, or the lists of what has arrived.
fn begun(downloading: &Path, id: &str) -> bool {
    let list = format!("state_{id}_");
    downloading.join(id).is_dir() || entries(downloading).any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&list)))
}
fn read(root: &Path, libs: &[PathBuf], account: u32) -> Library {
    let exe = root.join("steam.exe");
    if !exe.is_file() {
        return Library::default();
    }
    let user = user(root, account);
    let liked = user.as_ref().and_then(|u| std::fs::read_to_string(cloud(u).join(COLLECTIONS)).ok()).map(|t| steam::favourites(&t)).unwrap_or_default();
    let mut games: Vec<steam::Game> = vec![];
    for f in libs.iter().flat_map(|l| entries(&l.join("steamapps"))) {
        if !f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("appmanifest_")) || f.extension().is_none_or(|e| e != "acf") {
            continue;
        }
        let Some(mut g) = std::fs::read_to_string(&f).ok().and_then(|t| steam::game(&t)) else { continue };
        // Of an installation that was called off Steam leaves the manifest, and that still says it is paused.
        if !g.installed && g.load.is_some_and(|l| l.step == steam::Step::Paused) && !begun(&f.with_file_name("downloading"), &g.id) {
            continue;
        }
        g.favourite = liked.contains(&g.id);
        // The manifest names the folder only; it must not lead anywhere else.
        let plain = Path::new(&g.dir).components().eq([Component::Normal(g.dir.as_ref())]);
        let dir = f.with_file_name("common").join(&g.dir);
        g.dir = if plain && dir.is_dir() { dir.to_string_lossy().replace('/', "\\") } else { String::new() };
        if !games.iter().any(|o| o.id == g.id) {
            games.push(g);
        }
    }
    for mut g in user.as_ref().and_then(|u| std::fs::read(u.join(r"config\shortcuts.vdf")).ok()).map(|f| steam::shortcuts(&f)).unwrap_or_default() {
        g.favourite = liked.contains(&steam::Game::art(&g.id)) || liked.contains(&g.id);
        if !Path::new(&g.dir).is_dir() {
            g.dir.clear();
        }
        games.push(g);
    }
    let config = user.as_ref().and_then(|u| std::fs::read_to_string(u.join(r"config\localconfig.vdf")).ok()).unwrap_or_default();
    let minutes = steam::minutes(&config);
    for g in &mut games {
        g.minutes = minutes.get(&steam::Game::art(&g.id)).copied().unwrap_or(0);
    }
    // The order of a folder means nothing, and must not look like a change.
    games.sort_by(|a, b| a.id.cmp(&b.id));
    let status = match (account, &user) {
        (0, _) | (_, None) => Some(Status::Offline),
        _ => steam::status(&config, account),
    };
    Library { exe: exe.to_string_lossy().into_owned(), games, status, running: vec![] }
}

/// The upright cover of a game: the user's own, or the one Steam keeps for its library.
pub fn cover(id: &str, px: u32) -> Option<Pixels> {
    find_cover(&root()?, signed_in(), id, false).and_then(|p| image::load(&p.to_string_lossy(), px).ok())
}
/// The same, but wide.
pub fn banner(id: &str, px: u32) -> Option<Pixels> {
    find_cover(&root()?, signed_in(), id, true).and_then(|p| image::load(&p.to_string_lossy(), px).ok())
}
fn find_cover(root: &Path, account: u32, id: &str, wide: bool) -> Option<PathBuf> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id = &steam::Game::art(id);
    if let Some(u) = user(root, account) {
        let up = if wide { "" } else { "p" };
        let own = ["png", "jpg", "jpeg"].iter().map(|e| u.join(format!(r"config\grid\{id}{up}.{e}"))).find(|p| p.is_file());
        if own.is_some() {
            return own;
        }
    }
    let cache = root.join(r"appcache\librarycache");
    // Newer Steam keeps each picture in a folder named after its contents; older ones stay behind.
    let dir = cache.join(id);
    let all = entries(&dir).flat_map(|p| if p.is_dir() { entries(&p).collect() } else { vec![p] });
    let rank = |p: &PathBuf| if wide { steam::banner(&p.file_name()?.to_string_lossy()) } else { steam::cover(&p.file_name()?.to_string_lossy()) };
    let age = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok().map(std::cmp::Reverse);
    let best = all.filter_map(|p| Some((rank(&p)?, age(&p)?, p))).min().map(|b| b.2);
    best.or_else(|| Some(cache.join(format!("{id}_{}.jpg", if wide { "header" } else { "library_600x900" }))).filter(|p| p.is_file()))
}

/// Reports whenever Steam has written down something that matters here; sleeps in between.
pub fn watch(post: Post<()>) {
    crate::util::thread("steam-watch", move || {
        let Some(root) = root() else { return };
        // Downloads and their progress are in the manifests, which Steam writes again as it goes.
        let mut sources: Vec<Source> = steam_libs().iter().filter_map(|l| Source::writes(&l.join("steamapps"))).take(16).collect();
        // What is called off goes from here a while after its manifest was written.
        sources.extend(steam_libs().iter().filter_map(|l| Source::dir(&l.join(r"steamapps\downloading"), false)).take(16));
        if let Some(u) = user(&root, signed_in()) {
            sources.extend([Source::writes(&u.join("config")), Source::writes(&cloud(&u))].into_iter().flatten());
        }
        // Whether Steam runs, who is signed in, and which game was started last.
        sources.extend(Source::values(HKEY_CURRENT_USER, KEY));
        sources.extend(Source::values(HKEY_CURRENT_USER, PROCESS));
        wait_loop(sources, None, post);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_library_from_its_files() {
        let root = std::env::temp_dir().join(format!("smooth-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |p: &str, t: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        let libs = [root.clone(), root.join("other")];
        assert_eq!(read(&root, &libs, 5), Library::default(), "no Steam here");
        put("steam.exe", "");
        let manifest = |id: u32, flags: u32| format!("\"appid\" \"{id}\"\n\"name\" \"Game {id}\"\n\"StateFlags\" \"{flags}\"\n\"BytesToDownload\" \"100\"\n\"BytesDownloaded\" \"40\"\n");
        put(r"steamapps\appmanifest_20.acf", &(manifest(20, 4) + "\"installdir\" \"Twenty\"\n"));
        put(r"steamapps\common\Twenty\a.exe", "");
        put(r"steamapps\appmanifest_30.acf.tmp", &manifest(30, 4));
        put(r"other\steamapps\appmanifest_10.acf", &manifest(10, 1026));
        put(r"userdata\5\config\cloudstorage\cloud-storage-namespace-1.json", r#"[["user-collections.favorite",{"key":"user-collections.favorite","value":"{\"added\":[20]}"}]]"#);
        put(r"userdata\5\config\localconfig.vdf", r#""FriendStoreLocalPrefs_5" "{\"ePersonaState\":1}""#);
        let l = read(&root, &libs, 5);
        assert_eq!(l.games.iter().map(|g| (g.id.as_str(), g.installed, g.favourite, g.load.map(|l| l.part))).collect::<Vec<_>>(), [("10", false, false, Some(0.4)), ("20", true, true, None)]);
        assert_eq!(l.status, Some(Status::Online));
        assert_eq!((l.games[0].dir.as_str(), l.games[1].dir.clone()), ("", root.join(r"steamapps\common\Twenty").to_string_lossy().into_owned()));
        // One that is paused has its files; without them it was called off.
        put(r"steamapps\appmanifest_40.acf", &manifest(40, 514));
        let there = || read(&root, &libs, 5).games.iter().any(|g| g.id == "40");
        assert!(!there());
        put(r"steamapps\downloading\state_400_401.patch", "");
        assert!(!there(), "that is another game");
        put(r"steamapps\downloading\state_40_41.patch", "");
        assert!(there());
        std::fs::remove_file(root.join(r"steamapps\downloading\state_40_41.patch")).unwrap();
        put(r"steamapps\downloading\40\a.bin", "");
        assert!(there());
        std::fs::remove_file(root.join(r"steamapps\appmanifest_40.acf")).unwrap();
        // Without Steam running the favourites are still known.
        let l = read(&root, &libs, 0);
        assert!(l.games[1].favourite && l.status == Some(Status::Offline));

        assert_eq!(find_cover(&root, 5, "20", false), None);
        let named = |p: Option<PathBuf>| p.map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        put(r"appcache\librarycache\20\header.jpg", "");
        assert_eq!(named(find_cover(&root, 5, "20", false)).as_deref(), Some("header.jpg"));
        put(r"appcache\librarycache\20\0a1b\library_capsule.jpg", "");
        assert_eq!(named(find_cover(&root, 5, "20", false)).as_deref(), Some("library_capsule.jpg"));
        put(r"userdata\5\config\grid\20p.png", "");
        assert_eq!(named(find_cover(&root, 5, "20", false)).as_deref(), Some("20p.png"));
        assert_eq!(named(find_cover(&root, 5, "20", true)).as_deref(), Some("header.jpg"));
        assert_eq!(find_cover(&root, 5, r"..\20", false), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
