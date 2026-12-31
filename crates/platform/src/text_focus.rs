//! Event-driven UI Automation focus watcher for automatic touch keyboard invocation.
//!
//! Strictly focus-transition-driven so scrolling, flicking, and tapping non-input UI can
//! NEVER trigger false positives:
//! - HID Touch Screen (`0x0D/0x04`) `WM_INPUT` ONLY stamps `last_touch` (it never schedules a
//!   UIA check or opens the keyboard on its own).
//! - Only a genuine `EVENT_OBJECT_FOCUS` transition into a *new* editable text input within
//!   `TOUCH_WINDOW` of a finger contact can auto-open the keyboard.
//! - Mouse clicks and physical keyboard navigation never open the touch keyboard.
use crate::Post;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayDestroy, SafeArrayUnaccessData};
use windows::Win32::System::Variant::VT_BOOL;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK};
use windows::Win32::UI::WindowsAndMessaging::*;

/// An active editable text control in another application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    /// Stable hash of the focused control (used to suppress re-opening right after manual dismiss).
    pub key: u64,
    /// Monitor hosting the focused window.
    pub monitor: isize,
    /// True when focus transitioned into this control right after a touchscreen contact.
    pub from_touch: bool,
}

static AUTO_ENABLED: AtomicBool = AtomicBool::new(false);

/// Configures whether touch auto-keyboard is enabled.
pub fn configure(auto_enabled: bool, _tablet_mode: bool) {
    AUTO_ENABLED.store(auto_enabled, Ordering::Relaxed);
}

/// Pure classification rule for whether a UIA element is a genuine editable text input.
/// Intentionally strict (never triggers on read-only browser/Electron document panes).
pub fn classify(control_type: i32, has_writable_value: bool, has_text_edit: bool) -> bool {
    if control_type == UIA_EditControlTypeId.0 {
        return true;
    }
    if control_type == UIA_ComboBoxControlTypeId.0 {
        return has_writable_value;
    }
    if control_type == UIA_DocumentControlTypeId.0 {
        return has_writable_value && has_text_edit;
    }
    false
}

thread_local! {
    static LAST_THREAD: Cell<u32> = const { Cell::new(0) };
}

const COALESCE_MS: u32 = 60;
const TOUCH_WINDOW: Duration = Duration::from_millis(600);
const WM_FOCUS_EVENT: u32 = WM_APP + 0x31;

/// Starts the background UIA focus-transition watcher.
pub fn watch(post: Post<Option<Focus>>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, _ev: u32, _h: HWND, _obj: i32, _child: i32, _: u32, _: u32) {
        if !AUTO_ENABLED.load(Ordering::Relaxed) {
            return;
        }
        let tid = LAST_THREAD.get();
        if tid != 0 {
            let _ = PostThreadMessageW(tid, WM_FOCUS_EVENT, WPARAM(0), LPARAM(0));
        }
    }

    crate::util::thread("text-focus", move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(uia): windows::core::Result<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
            CoUninitialize();
            return;
        };

        let tid = windows::Win32::System::Threading::GetCurrentThreadId();
        LAST_THREAD.set(tid);

        // Hidden message-only window to observe HID Touch Screen (`0x0D/0x04`) timestamps passively.
        let msg_win = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!("SmoothTextFocus"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).ok();
        if let Some(hw) = msg_win {
            let rid = [RAWINPUTDEVICE { usUsagePage: 0x0D, usUsage: 0x04, dwFlags: RIDEV_INPUTSINK, hwndTarget: hw }];
            let _ = RegisterRawInputDevices(&rid, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        }

        let h1 = SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let h2 = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);

        let mut timer_id: usize = 0;
        let mut last_touch: Option<Instant> = None;
        let mut last_tip_hide: Option<Instant> = None;
        let mut last_sent: Option<(u64, isize)> = None;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_INPUT => {
                    // Always let DefWindowProc clean up raw input.
                    // Never schedule a UIA check on touch/scroll alone — only record that touch was used.
                    let _ = DispatchMessageW(&msg);
                    if AUTO_ENABLED.load(Ordering::Relaxed) {
                        last_touch = Some(Instant::now());
                    }
                }
                WM_FOCUS_EVENT => {
                    if !AUTO_ENABLED.load(Ordering::Relaxed) {
                        last_sent = None;
                        if timer_id != 0 {
                            let _ = KillTimer(None, timer_id);
                            timer_id = 0;
                        }
                        continue;
                    }
                    let recent_touch = last_touch.is_some_and(|t| t.elapsed() <= TOUCH_WINDOW);
                    if !recent_touch && last_sent.is_none() {
                        continue;
                    }
                    timer_id = SetTimer(None, timer_id, COALESCE_MS, None);
                }
                WM_TIMER => {
                    if timer_id != 0 {
                        let _ = KillTimer(None, timer_id);
                        timer_id = 0;
                    }
                    if !AUTO_ENABLED.load(Ordering::Relaxed) {
                        last_sent = None;
                        continue;
                    }
                    let recent_touch = last_touch.is_some_and(|t| t.elapsed() <= TOUCH_WINDOW);
                    match inspect(&uia) {
                        Some((key, monitor)) => {
                            // Only fire on an actual focus transition to a *different* editable field right after touch.
                            if recent_touch && last_sent != Some((key, monitor)) {
                                if last_tip_hide.is_none_or(|t| t.elapsed() > Duration::from_millis(450)) && crate::pointer::hide_keyboard() {
                                    last_tip_hide = Some(Instant::now());
                                }
                                last_sent = Some((key, monitor));
                                post(Some(Focus { key, monitor, from_touch: true }));
                            }
                        }
                        None => {
                            if last_sent.is_some() {
                                last_sent = None;
                                post(None);
                            }
                        }
                    }
                }
                _ => {
                    let _ = DispatchMessageW(&msg);
                }
            }
        }

        if !h1.is_invalid() {
            let _ = UnhookWinEvent(h1);
        }
        if !h2.is_invalid() {
            let _ = UnhookWinEvent(h2);
        }
        if let Some(hw) = msg_win {
            let _ = DestroyWindow(hw);
        }
        CoUninitialize();
    });
}

unsafe fn inspect(uia: &IUIAutomation) -> Option<(u64, isize)> {
    let fg = GetForegroundWindow();
    if fg.is_invalid() {
        return None;
    }
    let mut fg_pid = 0u32;
    GetWindowThreadProcessId(fg, Some(&mut fg_pid));
    if fg_pid == 0 || fg_pid == std::process::id() {
        return None;
    }

    let el = uia.GetFocusedElement().ok()?;
    if el.CurrentProcessId().ok()? as u32 == std::process::id() {
        return None;
    }
    if !el.CurrentIsEnabled().ok()?.as_bool() || !el.CurrentIsKeyboardFocusable().ok()?.as_bool() {
        return None;
    }
    if !is_editable(&el) {
        return None;
    }

    let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST).0 as isize;
    let key = element_key(&el, fg.0 as usize);
    Some((key, monitor))
}

unsafe fn is_editable(el: &IUIAutomationElement) -> bool {
    let Ok(ctype) = el.CurrentControlType() else {
        return false;
    };

    // Never trigger on read-only controls.
    let mut has_writable_value = false;
    if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
        if vp.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(false) {
            return false;
        }
        has_writable_value = true;
    }

    let has_text_edit = bool_prop(el, UIA_IsTextEditPatternAvailablePropertyId);
    classify(ctype.0, has_writable_value, has_text_edit)
}

unsafe fn bool_prop(el: &IUIAutomationElement, prop: UIA_PROPERTY_ID) -> bool {
    let Ok(v) = el.GetCurrentPropertyValue(prop) else {
        return false;
    };
    if v.vt() == VT_BOOL {
        bool::try_from(&v).unwrap_or(false)
    } else {
        false
    }
}

unsafe fn element_key(el: &IUIAutomationElement, hwnd_bits: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    };
    mix(&mut h, hwnd_bits as u64);
    if let Ok(ct) = el.CurrentControlType() {
        mix(&mut h, ct.0 as u64);
    }
    if let Ok(sa) = el.GetRuntimeId() {
        if !sa.is_null() {
            let mut ptr = std::ptr::null_mut();
            if SafeArrayAccessData(sa, &mut ptr).is_ok() && !ptr.is_null() {
                let lb = (*sa).rgsabound[0].cElements as usize;
                let slice = std::slice::from_raw_parts(ptr as *const i32, lb.min(16));
                for &x in slice {
                    mix(&mut h, x as u64);
                }
                let _ = SafeArrayUnaccessData(sa);
            }
            let _ = SafeArrayDestroy(sa);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editable_classification_is_strict_and_scroll_safe() {
        assert!(classify(UIA_EditControlTypeId.0, false, false));
        assert!(classify(UIA_EditControlTypeId.0, true, true));
        assert!(!classify(UIA_ComboBoxControlTypeId.0, false, false));
        assert!(classify(UIA_ComboBoxControlTypeId.0, true, false));
        // Read-only or partial Document panes never trigger while scrolling
        assert!(!classify(UIA_DocumentControlTypeId.0, false, false));
        assert!(!classify(UIA_DocumentControlTypeId.0, true, false));
        assert!(!classify(UIA_DocumentControlTypeId.0, false, true));
        // Only genuinely editable rich documents with BOTH writable Value + TextEditPattern
        assert!(classify(UIA_DocumentControlTypeId.0, true, true));
        // Non-input controls never trigger
        assert!(!classify(UIA_ButtonControlTypeId.0, true, true));
        assert!(!classify(UIA_PaneControlTypeId.0, true, true));
        assert!(!classify(UIA_WindowControlTypeId.0, true, true));
        assert!(!classify(UIA_CustomControlTypeId.0, true, true));
    }
}
