//! Whether the song that Spotify plays is among the liked ones, and adding it to them. Windows' media controls know nothing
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
    Add(String),
}
/// The title it is about, and whether it is liked. Without an answer Spotify shows no such button.
pub type Answer = (String, Option<bool>);

pub fn start(post: Post<Answer>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut asker: Option<IUIAutomation> = None;
        while let Ok(mut c) = rx.recv() {
            // An older question is not worth an answer, but a song is always added.
            while matches!(c, Cmd::Look(_)) {
                let Ok(next) = rx.try_recv() else { break };
                c = next;
            }
            if asker.is_none() {
                asker = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
            }
            let Some(ui) = &asker else { continue };
            let (title, add) = match c {
                Cmd::Look(t) => (t, false),
                Cmd::Add(t) => (t, true),
            };
            let mut found = find(ui, &title);
            if let (true, Some((button, false))) = (add, &found) {
                let pressed = unsafe { button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) };
                if pressed.is_ok() {
                    for _ in 0..5 {
                        std::thread::sleep(Duration::from_millis(250));
                        found = find(ui, &title);
                        if matches!(found, Some((_, true))) {
                            break;
                        }
                    }
                }
            }
            post((title, found.map(|f| f.1)));
        }
    });
    tx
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

fn find(ui: &IUIAutomation, title: &str) -> Option<(IUIAutomationElement, bool)> {
    // Spotify describes its window only once it has been asked to.
    for wait in [0, 250, 600] {
        std::thread::sleep(Duration::from_millis(wait));
        if let Some(b) = windows().into_iter().find_map(|h| look(ui, h, title).ok().flatten()) {
            return Some(b);
        }
    }
    None
}

fn look(ui: &IUIAutomation, window: HWND, title: &str) -> Result<Option<(IUIAutomationElement, bool)>> {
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
                here.push((b, kind == Kind::Liked));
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
    /// Only looks: `cargo test -p smooth-platform liked -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn what_plays_now() {
        let (tx, rx) = channel();
        let ask = start(std::sync::Arc::new(move |a| drop(tx.send(a))));
        let title = std::env::var("SONG").unwrap();
        let t = std::time::Instant::now();
        ask.send(Cmd::Look(title)).unwrap();
        println!("{:?} after {:?}", rx.recv_timeout(Duration::from_secs(5)), t.elapsed());
    }
}
