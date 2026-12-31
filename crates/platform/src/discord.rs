//! Discord's voice buttons, servers and chats, read from its own window and pressed there, the way a screen reader does. Its
//! interface for other programs takes only those that Discord has approved.
use crate::util::process_path;
use crate::{wins, Post};
use smooth_core::discord::{self, Chat, Look};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MUTE: &str = "user-panel-mute";
const DEAFEN: &str = "user-panel-deafen";
const SERVER: &str = "rail-guild";
const CHANNEL: &str = "sidebar-channel";
const CALL: &str = "rtc-channel";
const LEAVE: &str = "rtc-disconnect";
const WRITE: &str = "chat-composer";

pub enum Cmd {
    /// How things are. Without `all` only the voice buttons, which is much less work for Discord.
    Look {
        all: bool,
    },
    Mute(bool),
    Deafen(bool),
    Leave,
    /// Show the server with that name.
    Server(String),
    /// Put words into the field for messages, once the chat with that name is open. They are not sent.
    Write {
        to: String,
        text: String,
    },
}
pub enum Answer {
    Look(Look),
    /// Whether the words are in the field now, and the words.
    Wrote(bool, String),
}

/// What was found last time. It stays good until Discord builds that part of its window anew.
struct Known {
    window: HWND,
    mute: IUIAutomationElement,
    deafen: IUIAutomationElement,
}

pub fn start(post: Post<Answer>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut asker: Option<IUIAutomation> = None;
        let mut known: Option<Known> = None;
        let mut last = Look::default();
        // Another title is another chat.
        let mut titled = String::new();
        while let Ok(mut c) = rx.recv() {
            // An older question is not worth an answer, but what was pressed is always done.
            while let Cmd::Look { all } = c {
                let Ok(next) = rx.try_recv() else { break };
                c = match next {
                    Cmd::Look { all: more } => Cmd::Look { all: all || more },
                    next => next,
                };
            }
            if asker.is_none() {
                asker = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
            }
            let Some(ui) = &asker else { continue };
            let Some(window) = window() else {
                known = None;
                last = Look::default();
                if let Cmd::Write { text, .. } = c {
                    post(Answer::Wrote(false, text));
                }
                post(Answer::Look(last.clone()));
                continue;
            };
            if known.as_ref().is_some_and(|k| k.window != window) {
                known = None;
            }
            // Discord begins to tell what is in its window only once somebody has asked.
            if known.is_none() {
                known = until(8, 120, || find(ui, window).ok());
            }
            let mut all = false;
            match c {
                Cmd::Look { all: a } => all = a,
                Cmd::Mute(on) | Cmd::Deafen(on) => {
                    if let Some(k) = &known {
                        let b = if matches!(c, Cmd::Mute(_)) { &k.mute } else { &k.deafen };
                        if state(b).is_some_and(|is| is != on) && toggle(b).is_ok() {
                            until(10, 40, || (state(b) == Some(on)).then_some(()));
                        }
                    }
                }
                Cmd::Leave => {
                    if let Ok(b) = one(ui, window, LEAVE) {
                        let _ = unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) };
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    all = true;
                }
                Cmd::Server(name) => {
                    let _ = select(ui, window, &name);
                    wins::activate(window.0 as isize);
                    std::thread::sleep(Duration::from_millis(300));
                    all = true;
                }
                Cmd::Write { to, text } => {
                    let done = write(ui, window, &to, &text).unwrap_or(false);
                    post(Answer::Wrote(done, text));
                    all = true;
                }
            }
            let now = title(window);
            all |= now != titled;
            titled = now;
            last = look(ui, window, &mut known, all, last);
            post(Answer::Look(last.clone()));
        }
    });
    tx
}

fn until<T>(times: u32, ms: u64, f: impl Fn() -> Option<T>) -> Option<T> {
    for i in 0..times {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(ms));
        }
        if let Some(x) = f() {
            return Some(x);
        }
    }
    None
}
fn state(b: &IUIAutomationElement) -> Option<bool> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok()?.CurrentToggleState().ok().map(|s| s == ToggleState_On) }
}
fn toggle(b: &IUIAutomationElement) -> Result<()> {
    unsafe { b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle() }
}
fn one(ui: &IUIAutomation, window: HWND, id: &str) -> Result<IUIAutomationElement> {
    unsafe { ui.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id))?) }
}
/// Discord of old gives its buttons no names of their own; there they are told by what is written on them, in English.
fn named(ui: &IUIAutomation, window: HWND, name: &str) -> Result<IUIAutomationElement> {
    unsafe {
        let is =
            ui.CreateAndCondition(&ui.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name))?, &ui.CreatePropertyCondition(UIA_IsTogglePatternAvailablePropertyId, &VARIANT::from(true))?)?;
        ui.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &is)
    }
}
fn find(ui: &IUIAutomation, window: HWND) -> Result<Known> {
    let mute = one(ui, window, MUTE).or_else(|_| named(ui, window, "Mute"))?;
    let deafen = one(ui, window, DEAFEN).or_else(|_| named(ui, window, "Deafen"))?;
    Ok(Known { window, mute, deafen })
}

fn look(ui: &IUIAutomation, window: HWND, known: &mut Option<Known>, all: bool, last: Look) -> Look {
    let voice = |k: &Known| Some((state(&k.mute)?, state(&k.deafen)?));
    let mut now = known.as_ref().and_then(voice);
    if now.is_none() {
        *known = find(ui, window).ok();
        now = known.as_ref().and_then(voice);
    }
    let mut l = Look { there: true, muted: now.map(|n| n.0), deaf: now.map(|n| n.1), ..last };
    if all {
        if let Ok((servers, call, chat)) = lists(ui, window) {
            (l.servers, l.call, l.chat) = (servers, call, chat);
        }
    }
    l
}
type Lists = (Vec<discord::Server>, Option<String>, Option<Chat>);
/// Everything in one question, with the answers along with it.
fn lists(ui: &IUIAutomation, window: HWND) -> Result<Lists> {
    unsafe {
        let ids = [SERVER, CHANNEL, CALL].iter().map(|id| ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(*id))).collect::<Result<Vec<_>>>()?;
        let any = ui.CreateOrCondition(&ui.CreateOrCondition(&ids[0], &ids[1])?, &ids[2])?;
        let ask = ui.CreateCacheRequest()?;
        for p in [UIA_AutomationIdPropertyId, UIA_NamePropertyId, UIA_ValueValuePropertyId, UIA_SelectionItemIsSelectedPropertyId] {
            ask.AddProperty(p)?;
        }
        let found = ui.ElementFromHandle(window)?.FindAllBuildCache(TreeScope_Descendants, &any, &ask)?;
        let (mut servers, mut call, mut chat) = (vec![], None, None);
        let title = title(window);
        let open = discord::title(&title);
        for i in 0..found.Length()? {
            let e = found.GetElement(i)?;
            let name = e.CachedName()?.to_string();
            match e.CachedAutomationId()?.to_string().as_str() {
                SERVER => servers.push(discord::server(&name, e.GetCachedPropertyValue(UIA_SelectionItemIsSelectedPropertyId).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false))),
                CALL => call = Some(name),
                _ => {
                    let Some((is, server)) = open.filter(|(n, _)| chat.is_none() && n.trim_start_matches(['#', '@']) == discord::channel(&name)) else { continue };
                    let path = e.GetCachedPropertyValue(UIA_ValueValuePropertyId).ok().and_then(|v| BSTR::try_from(&v).ok()).unwrap_or_default().to_string();
                    chat = discord::link(&path).map(|_| Chat { path, name: is.into(), server: server.into() });
                }
            }
        }
        Ok((servers, call, chat))
    }
}
fn select(ui: &IUIAutomation, window: HWND, name: &str) -> Result<()> {
    unsafe {
        let all = ui.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(SERVER))?)?;
        for i in 0..all.Length()? {
            let e = all.GetElement(i)?;
            if discord::server(&e.CurrentName()?.to_string(), false).name == name {
                return e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select();
            }
        }
        Err(E_FAIL.into())
    }
}
/// Only into the field of the right chat, and only while that is empty: what stands there is the user's own.
fn write(ui: &IUIAutomation, window: HWND, to: &str, text: &str) -> Result<bool> {
    unsafe {
        let right = || one(ui, window, WRITE).ok().filter(|f| f.CurrentName().is_ok_and(|n| discord::goes_to(&n.to_string(), to)));
        let Some(field) = until(30, 120, right) else { return Ok(false) };
        let value = field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
        let there = || value.CurrentValue().map(|v| v.to_string().trim().to_string()).unwrap_or_default();
        let before = there();
        if !before.is_empty() && before != field.CurrentName()?.to_string().trim() {
            return Ok(false);
        }
        let _ = field.SetFocus();
        value.SetValue(&BSTR::from(text))?;
        Ok(until(8, 60, || (there() == text.trim()).then_some(())).is_some())
    }
}

fn title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Its main window, also while it is minimised or hidden in the tray.
fn window() -> Option<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        unsafe {
            if GetWindowTextLengthW(h) > 0 && title(h).ends_with("Discord") {
                GetWindowThreadProcessId(h, Some(&mut pid));
                let ours = |p: String| {
                    let p = p.to_ascii_lowercase();
                    [r"\discord.exe", r"\discordptb.exe", r"\discordcanary.exe"].iter().any(|e| p.ends_with(e))
                };
                if process_path(pid).is_some_and(ours) {
                    *(l.0 as *mut Option<HWND>) = Some(h);
                    return false.into();
                }
            }
        }
        true.into()
    }
    let mut out: Option<HWND> = None;
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reads the Discord that is running and says nothing of what is in it. It presses nothing.
    #[test]
    #[ignore]
    fn reads_discord() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let w = window().expect("Discord is running");
            let mut known: Option<Known> = None;
            let t = std::time::Instant::now();
            known = known.or_else(|| until(8, 120, || find(&ui, w).ok()));
            println!("found {} after {:?}", known.is_some(), t.elapsed());
            for (all, wait) in [(true, 0), (false, 0), (false, 8000), (true, 0), (false, 15000), (true, 0)] {
                std::thread::sleep(Duration::from_millis(wait));
                let t = std::time::Instant::now();
                let l = look(&ui, w, &mut known, all, Look::default());
                println!(
                    "all {all} {:?}: muted {:?} deaf {:?} call {} servers {} unread {} here {} chat {}",
                    t.elapsed(),
                    l.muted,
                    l.deaf,
                    l.call.is_some(),
                    l.servers.len(),
                    l.servers.iter().filter(|s| s.unread).count(),
                    l.servers.iter().filter(|s| s.here).count(),
                    l.chat.is_some()
                );
            }
        }
    }
}
