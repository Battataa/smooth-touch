//! Whether the song that Spotify plays is among the liked ones, adding it to them and taking it out. Windows' media controls know nothing
//! of that, so it is read from, and pressed on, Spotify's own button, the way a screen reader does. No account is needed.
use crate::util::process_path;
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Cmd {
    /// Is the song with this title liked?
    Look(String),
    /// Add it to the liked ones, or take it out.
    Set(String, bool),
}
/// The title it is about, and whether it is liked. Without an answer Spotify shows no such button.
pub type Answer = (String, Option<bool>);

pub fn start(post: Post<Answer>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut asker: Option<IUIAutomation> = None;
        while let Ok(mut c) = rx.recv() {
            // An older question is not worth an answer, but what was pressed is always done.
            while matches!(c, Cmd::Look(_)) {
                let Ok(next) = rx.try_recv() else { break };
                c = next;
            }
            if asker.is_none() {
                asker = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
            }
            let Some(ui) = &asker else { continue };
            let (title, want) = match c {
                Cmd::Look(t) => (t, None),
                Cmd::Set(t, on) => (t, Some(on)),
            };
            let front = want.map(|_| Front::new());
            let shown = want.and_then(|_| windows().first().map(|h| Shown::new(*h)));
            let mut found = find(ui, &title);
            if let (Some(want), Some(b)) = (want, found.as_ref().filter(|b| want.is_some_and(|w| w != b.liked))) {
                let done = if want { open(&b.button).or_else(|_| press(&b.button)).is_ok() } else { take_out(ui, b, is_done).unwrap_or(false) };
                if done {
                    for _ in 0..5 {
                        std::thread::sleep(Duration::from_millis(250));
                        found = find(ui, &title);
                        if found.as_ref().is_some_and(|b| b.liked == want) {
                            break;
                        }
                    }
                }
            }
            drop(shown);
            drop(front);
            post((title, found.map(|b| b.liked)));
        }
    });
    tx
}

/// The button of the song that plays, and the window it is in.
struct Found {
    button: IUIAutomationElement,
    window: HWND,
    liked: bool,
}

fn press(b: &IUIAutomationElement) -> Result<()> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke() }
}
/// The button of the song says that it opens something, also where it adds the song at once, and takes no other press.
fn open(b: &IUIAutomationElement) -> Result<()> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)?.Expand() }
}

/// For a liked song the button opens a list of the playlists with a tick at those the song is in. The tick of the liked ones is
/// removed there, and no other is touched. Whatever is not as expected ends with the list closed and nothing changed.
fn take_out(ui: &IUIAutomation, b: &Found, last: fn(&str) -> bool) -> Result<bool> {
    unsafe {
        let root = ui.ElementFromHandle(b.window)?;
        let id = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("curation-sheet-list"))?;
        let list = || until(20, || root.FindFirst(TreeScope_Descendants, &id).ok());
        if root.FindFirst(TreeScope_Descendants, &id).is_ok() {
            // Spotify's user has it open and may be about to change something.
            return Ok(false);
        }
        open(&b.button)?;
        let Some(list) = list() else { return Ok(false) };
        let walker = ui.RawViewWalker()?;
        let sheet = walker.GetParentElement(&walker.GetParentElement(&list)?)?;
        let done = untick(ui, &list).unwrap_or(false) && until(10, || button(ui, &sheet, last)).is_some_and(|d| press(&d).is_ok());
        if !done {
            if let Some(c) = button(ui, &sheet, is_cancel) {
                let _ = press(&c);
            }
        }
        Ok(done)
    }
}

/// Spotify draws nothing while it is minimised: the list never comes, and the button goes on telling the old state. So its window is put behind all others meanwhile, and
/// minimised again afterwards. When it is restored later it has the size it had, or fills the screen as before.
struct Shown(Option<(HWND, WINDOWPLACEMENT)>);
impl Shown {
    fn new(h: HWND) -> Self {
        unsafe {
            let mut was = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            if !IsIconic(h).as_bool() || GetWindowPlacement(h, &mut was).is_err() {
                return Self(None);
            }
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            until(15, || (!IsIconic(h).as_bool()).then_some(()));
            std::thread::sleep(Duration::from_millis(150));
            Self(Some((h, was)))
        }
    }
}
impl Drop for Shown {
    fn drop(&mut self) {
        if let Some((h, mut was)) = self.0.take() {
            // Let the last press arrive before it stops again.
            std::thread::sleep(Duration::from_millis(250));
            was.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
            was.flags |= WPF_ASYNCWINDOWPLACEMENT;
            let _ = unsafe { SetWindowPlacement(h, &was) };
        }
    }
}

/// Spotify comes to the front when its list opens. What had the keyboard before gets it back.
struct Front(HWND);
impl Front {
    fn new() -> Self {
        Self(unsafe { GetForegroundWindow() })
    }
}
impl Drop for Front {
    fn drop(&mut self) {
        let now = unsafe { GetForegroundWindow() };
        if now != self.0 && !self.0.is_invalid() && windows().contains(&now) {
            crate::util::foreground(self.0);
        }
    }
}

fn untick(ui: &IUIAutomation, list: &IUIAutomationElement) -> Result<bool> {
    unsafe {
        let boxes = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_CheckBoxControlTypeId.0))?;
        let walker = ui.RawViewWalker()?;
        let ours = || -> Option<IUIAutomationElement> {
            let all = list.FindAll(TreeScope_Descendants, &boxes).ok()?;
            let mut here = vec![];
            for i in 0..all.Length().ok()? {
                let row = all.GetElement(i).ok()?;
                let mut part = walker.GetFirstChildElement(&row).and_then(|inner| walker.GetFirstChildElement(&inner));
                while let Ok(p) = part {
                    if p.CurrentAutomationId().is_ok_and(|id| is_liked_list(&id.to_string())) {
                        here.push(row);
                        break;
                    }
                    part = walker.GetNextSiblingElement(&p);
                }
            }
            if here.len() == 1 {
                here.pop()
            } else {
                None
            }
        };
        let Some(row) = until(10, ours) else { return Ok(false) };
        let tick = row.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?;
        if tick.CurrentToggleState()? != ToggleState_On {
            return Ok(false);
        }
        tick.Toggle()?;
        Ok(until(10, || tick.CurrentToggleState().ok().filter(|s| *s == ToggleState_Off)).is_some())
    }
}

/// The one button in there that looks like this.
fn button(ui: &IUIAutomation, sheet: &IUIAutomationElement, like: fn(&str) -> bool) -> Option<IUIAutomationElement> {
    unsafe {
        let buttons = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
        let all = sheet.FindAll(TreeScope_Descendants, &buttons).ok()?;
        let mut here: Vec<_> = (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).filter(|b| b.CurrentClassName().is_ok_and(|c| like(&c.to_string()))).collect();
        if here.len() == 1 {
            here.pop()
        } else {
            None
        }
    }
}

/// Try up to so many times, 60 ms apart.
fn until<T>(times: u32, mut get: impl FnMut() -> Option<T>) -> Option<T> {
    for i in 0..times {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(60));
        }
        if let Some(t) = get() {
            return Some(t);
        }
    }
    None
}

/// The liked songs have the number of a list made by Spotify. All others in there are of the user's own making, or a friend's.
fn is_liked_list(id: &str) -> bool {
    id.starts_with("listrow-subtitle-spotify:playlist:37i9dQZF1") || id.starts_with("listrow-subtitle-spotify:collection")
}
fn is_done(class: &str) -> bool {
    class.contains("button-primary")
}
fn is_cancel(class: &str) -> bool {
    class.contains("button-tertiary--small")
}

/// What a button of Spotify is like.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Liked,
    NotLiked,
    Other,
}
/// Told by how it looks: the words on it are in the language of Spotify. `role`: a switch hides the song from a mix.
fn kind(class: &str, role: &str) -> Kind {
    let has = |part: &str| class.contains(part);
    if role == "switch" || !has("button-tertiary--icon-only-small") || !has("button-tertiary--condensed") {
        Kind::Other
    } else if has("text-bright-accent") {
        Kind::Liked
    } else {
        Kind::NotLiked
    }
}
/// Whether this is the part of the bar that names the song. A row of a list is named by its song too, but is no region.
fn names(region: &str, role: &str, title: &str) -> bool {
    role == "region" && !title.is_empty() && region.contains(title)
}

fn find(ui: &IUIAutomation, title: &str) -> Option<Found> {
    // Spotify describes its window only once it has been asked to.
    for wait in [0, 250, 600] {
        std::thread::sleep(Duration::from_millis(wait));
        if let Some(b) = windows().into_iter().find_map(|h| look(ui, h, title).ok().flatten()) {
            return Some(b);
        }
    }
    None
}

fn look(ui: &IUIAutomation, window: HWND, title: &str) -> Result<Option<Found>> {
    unsafe {
        let want = ui.CreateCacheRequest()?;
        for p in [UIA_ClassNamePropertyId, UIA_AriaRolePropertyId] {
            want.AddProperty(p)?;
        }
        let buttons = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
        let all = ui.ElementFromHandle(window)?.FindAllBuildCache(TreeScope_Descendants, &buttons, &want)?;
        let walker = ui.RawViewWalker()?;
        let mut here = vec![];
        for i in 0..all.Length()? {
            let b = all.GetElement(i)?;
            let kind = kind(&b.CachedClassName()?.to_string(), &b.CachedAriaRole()?.to_string());
            if kind == Kind::Other {
                continue;
            }
            let Ok(parent) = walker.GetParentElement(&b) else { continue };
            if names(&parent.CurrentName()?.to_string(), &parent.CurrentAriaRole()?.to_string(), title) {
                here.push(Found { button: b, window, liked: kind == Kind::Liked });
            }
        }
        // With more than one of them it is not clear which is which, and nothing is pressed on a guess.
        Ok(if here.len() == 1 { here.pop() } else { None })
    }
}

/// Those of Spotify, also while it is minimised.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let (mut class, mut pid) = ([0u16; 32], 0);
        unsafe {
            let n = GetClassNameW(h, &mut class) as usize;
            if String::from_utf16_lossy(&class[..n]).starts_with("Chrome_WidgetWin") && GetWindowTextLengthW(h) > 0 {
                GetWindowThreadProcessId(h, Some(&mut pid));
                if process_path(pid).is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\spotify.exe")) {
                    (*(l.0 as *mut Vec<HWND>)).push(h);
                }
            }
        }
        true.into()
    }
    let mut out: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_button_is_told_by_its_looks() {
        let small = "e-1-legacy-button e-1-button-tertiary--icon-only-small e-1-button-tertiary--condensed";
        assert_eq!(kind(&format!("{small} encore-internal-color-text-bright-accent"), "button"), Kind::Liked);
        assert_eq!(kind(&format!("{small} encore-internal-color-text-subdued"), "button"), Kind::NotLiked);
        assert_eq!(kind(&format!("{small} encore-internal-color-text-subdued"), "switch"), Kind::Other, "hides the song");
        assert_eq!(kind("e-1-legacy-button e-1-button-tertiary--icon-only-small", "button"), Kind::Other, "shuffle");
        assert!(names("Now playing: A Song by B", "region", "A Song"));
        assert!(!names("A Song", "group", "A Song"), "a row of a list");
        assert!(!names("Now playing: A Song by B", "region", "Another"));
        assert!(!names("Now playing", "region", ""));
    }
    #[test]
    fn only_the_liked_ones_lose_their_tick() {
        assert!(is_liked_list("listrow-subtitle-spotify:playlist:37i9dQZF1F0000000000000"));
        assert!(!is_liked_list("listrow-subtitle-spotify:playlist:4Lmjjk1q0000000000000"));
        assert!(!is_liked_list(""));
        let cancel = "e-1-legacy-button-tertiary e-1-button-tertiary--small e-1-button-tertiary--condensed";
        let done = "encore-text-body-small-bold e-1-legacy-button-primary e-1-legacy-button";
        assert!(is_done(done) && !is_done(cancel) && is_cancel(cancel) && !is_cancel(done));
        let small = "e-1-button-tertiary--icon-only-small e-1-button-tertiary--condensed";
        assert!(!is_cancel(small) && !is_done(small));
    }
    /// Goes all the way except for the last press, and takes it back: nothing changes. `SONG` has to be a liked one.
    #[test]
    #[ignore]
    fn the_list_opens_and_is_left_alone() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let before = GetForegroundWindow();
            let front = Front::new();
            let shown = windows().first().map(|h| Shown::new(*h));
            let b = find(&ui, &std::env::var("SONG").unwrap()).unwrap();
            assert!(b.liked);
            let id = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("curation-sheet-list")).unwrap();
            let row = || ui.ElementFromHandle(b.window).unwrap().FindFirst(TreeScope_Descendants, &id).is_ok();
            assert!(!take_out(&ui, &b, |_| false).unwrap());
            std::thread::sleep(Duration::from_millis(500));
            assert!(!row(), "the list is closed again");
            drop(shown);
            drop(front);
            assert!(find(&ui, &std::env::var("SONG").unwrap()).unwrap().liked);
            assert!(GetForegroundWindow() == before, "the keyboard is back");
        }
    }
    /// Only looks, unless `SET` is `yes` or `no`: `cargo test -p smooth-platform liked -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn what_plays_now() {
        let (tx, rx) = channel();
        let ask = start(std::sync::Arc::new(move |a| drop(tx.send(a))));
        let title = std::env::var("SONG").unwrap();
        let t = std::time::Instant::now();
        ask.send(match std::env::var("SET").as_deref() {
            Ok("yes") => Cmd::Set(title, true),
            Ok("no") => Cmd::Set(title, false),
            _ => Cmd::Look(title),
        })
        .unwrap();
        println!("{:?} after {:?}", rx.recv_timeout(Duration::from_secs(12)), t.elapsed());
    }
}
