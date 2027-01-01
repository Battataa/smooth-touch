//! Consume touch sequences only. DefWindowProc still promotes pen input.
use windows::core::{IUnknown, IUnknown_Vtbl, GUID};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::{FrameworkInputPane, IFrameworkInputPane};

/// True only when the device has an integrated, ready touchscreen (ignores virtual/external
/// touch digitizers such as Oculus/SteamVR/RDP/Wacom on desktop PCs).
pub fn has_integrated_touch() -> bool {
    unsafe {
        let digitizer = GetSystemMetrics(SM_DIGITIZER) as u32;
        let integrated = (digitizer & NID_INTEGRATED_TOUCH) != 0 && (digitizer & NID_READY) != 0;
        integrated && GetSystemMetrics(SM_MAXIMUMTOUCHES) > 0
    }
}

fn has_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && (s.BatteryFlag & 128) == 0 }
}

pub fn tablet(mode: smooth_core::config::TabletMode) -> bool {
    let touch = has_integrated_touch();
    let slate = unsafe { has_battery() && GetSystemMetrics(SM_CONVERTIBLESLATEMODE) == 0 && GetSystemMetrics(SM_SYSTEMDOCKED) == 0 };
    smooth_core::tablet::active(mode, touch, slate)
}

pub fn pen(msg: u32, id: u32) -> Option<(i32, i32, u32)> {
    if !matches!(msg, WM_POINTERENTER | WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
        return None;
    }
    let mut pen = POINTER_PEN_INFO::default();
    unsafe { GetPointerPenInfo(id, &mut pen) }.ok()?;
    let p = pen.pointerInfo;
    (p.pointerType == PT_PEN).then_some((p.ptPixelLocation.x, p.ptPixelLocation.y, p.dwTime))
}
pub fn promoted_pen() -> bool {
    unsafe { GetMessageExtraInfo().0 as u32 & 0xffffff80 == 0xff515700 }
}

#[windows::core::interface("37c994e7-432b-4834-a2f7-dce1f13b834b")]
unsafe trait ITipInvocation: IUnknown {
    unsafe fn toggle(&self, window: windows::Win32::Foundation::HWND) -> windows::core::HRESULT;
}
pub fn pane() -> Option<windows::Win32::Foundation::RECT> {
    unsafe {
        let pane: IFrameworkInputPane = CoCreateInstance(&FrameworkInputPane, None, CLSCTX_INPROC_SERVER).ok()?;
        pane.Location().ok().filter(|r| r.bottom > r.top && r.right > r.left)
    }
}
pub fn show_keyboard(h: isize) {
    if pane().is_some() {
        return;
    }
    const HOST: GUID = GUID::from_u128(0x4ce576fa_83dc_4f88_951c_9d0782b4e376);
    unsafe {
        if let Ok(tip) = CoCreateInstance::<_, ITipInvocation>(&HOST, None, CLSCTX_LOCAL_SERVER) {
            let _ = tip.toggle(crate::util::hwnd(h));
        }
    }
}
/// Dismisses the built-in Windows touch keyboard if it is currently visible.
pub fn hide_keyboard() -> bool {
    if pane().is_none() {
        return false;
    }
    const HOST: GUID = GUID::from_u128(0x4ce576fa_83dc_4f88_951c_9d0782b4e376);
    unsafe {
        if let Ok(tip) = CoCreateInstance::<_, ITipInvocation>(&HOST, None, CLSCTX_LOCAL_SERVER) {
            let _ = tip.toggle(GetDesktopWindow());
            return true;
        }
    }
    false
}

use windows::Win32::UI::{Input::Pointer::*, WindowsAndMessaging::*};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub id: u32,
    pub phase: Phase,
    pub x: i32,
    pub y: i32,
    pub ms: u32,
    pub contact: (i32, i32),
}

/// Read before dispatching another message. Capture loss can outlive pointer info.
pub fn read(msg: u32, id: u32) -> Option<Touch> {
    let mut phase = match msg {
        WM_POINTERDOWN => Phase::Down,
        WM_POINTERUPDATE => Phase::Move,
        WM_POINTERUP => Phase::Up,
        WM_POINTERCAPTURECHANGED => Phase::Cancel,
        _ => return None,
    };
    let mut info = POINTER_TOUCH_INFO::default();
    if phase != Phase::Cancel {
        unsafe { GetPointerTouchInfo(id, &mut info) }.ok()?;
        if info.pointerInfo.pointerType != PT_TOUCH {
            return None;
        }
        if info.pointerInfo.pointerFlags.contains(POINTER_FLAG_CANCELED) {
            phase = Phase::Cancel
        }
    }
    Some(Touch {
        id,
        phase,
        x: info.pointerInfo.ptPixelLocation.x,
        y: info.pointerInfo.ptPixelLocation.y,
        contact: (info.rcContact.right - info.rcContact.left, info.rcContact.bottom - info.rcContact.top),
        ms: info.pointerInfo.dwTime,
    })
}
