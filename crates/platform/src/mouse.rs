//! A wireless mouse's battery, asked of its dongle over HID.
//!
//! Windows knows nothing about a 2.4 GHz mouse's charge, so the receiver is
//! queried in its family's dialect (see `smooth_core::mouse`). This runs on
//! a worker thread every few minutes; between looks nothing is open and
//! nothing polls. A mouse that is off or absent simply yields `None`.
use smooth_core::battery::DeviceKind;
use smooth_core::mouse::{self, Charge, Dialect};
use std::collections::HashSet;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub name: String,
    pub kind: DeviceKind,
    pub percent: u8,
    pub charging: Option<bool>,
}

struct Coll {
    path: Vec<u16>,
    vid: u16,
    pid: u16,
    page: u16,
    usage: u16,
    in_len: usize,
    out_len: usize,
    feat_len: usize,
    name: String,
}

/// The first wireless HID device that answers, if any.
pub fn battery() -> Option<Mouse> {
    batteries().into_iter().next()
}

/// All wireless HID devices (2.4 GHz receivers and standard HID battery devices) that answer.
pub fn batteries() -> Vec<Mouse> {
    let mut colls = collections();
    // The battery channel of CompX-family receivers is FF02:0002; other
    // vendor collections on the same dongle are tried only after it.
    colls.sort_by_key(|c| !(c.page == 0xFF02 && c.usage == 0x0002));
    let mut found = Vec::new();
    let mut seen: HashSet<(u16, u16, String)> = HashSet::new();
    let mut push = |c: &Coll, dev_name: String, ch: Charge| {
        let key = (c.vid, c.pid, dev_name.to_lowercase());
        if seen.insert(key) {
            found.push(Mouse { name: dev_name, kind: device_kind(c.vid, c.pid, &colls), percent: ch.percent, charging: ch.charging });
        }
    };
    // Vendor dialects first: they know charging state and are unambiguous.
    for c in &colls {
        match mouse::dialect(c.vid) {
            Dialect::Hidpp if c.page == 0xFF00 && c.out_len >= 7 && c.in_len >= 7 => {
                for (slot, ch) in hidpp_all(c) {
                    let base = name(c);
                    let dev_name = if slot > 1 && base == "Logitech mouse" { format!("Logitech device {slot}") } else { base };
                    push(c, dev_name, ch);
                }
            }
            Dialect::Razer if c.feat_len >= 91 => {
                if let Some(ch) = razer(c) {
                    push(c, name(c), ch);
                }
            }
            Dialect::Kysona if c.page >= 0xFF00 && c.in_len >= 17 && c.out_len >= 17 && !headset(c) => {
                if let Some(ch) = kysona(c) {
                    push(c, name(c), ch);
                }
            }
            Dialect::EightBitDo if c.page >= 0xFF00 && c.in_len >= 24 && c.out_len >= 9 => {
                if let Some(ch) = eightbitdo(c) {
                    push(c, name(c), ch);
                }
            }
            _ => {}
        }
    }
    // Then any device exposing the standard HID battery usage (skipping digitizers).
    for c in &colls {
        if c.page == 0x0D {
            continue;
        }
        if let Some(ch) = generic(c) {
            push(c, name(c), ch);
        }
    }
    found
}

fn device_kind(vid: u16, pid: u16, colls: &[Coll]) -> DeviceKind {
    if vid == 0x2DC8 {
        return DeviceKind::Gamepad;
    }
    let same = || colls.iter().filter(|c| c.vid == vid && c.pid == pid);
    if same().any(|c| c.page == 0x01 && matches!(c.usage, 0x04 | 0x05)) {
        return DeviceKind::Gamepad;
    }
    let has_mouse = same().any(|c| c.page == 0x01 && c.usage == 0x02);
    let has_kbd = same().any(|c| c.page == 0x01 && c.usage == 0x06);
    if has_mouse && !has_kbd {
        return DeviceKind::Mouse;
    }
    if has_kbd && !has_mouse {
        return DeviceKind::Keyboard;
    }
    if same().any(|c| c.page == 0x0C && matches!(c.usage, 0x01 | 0x05)) {
        return DeviceKind::Headset;
    }
    if has_mouse {
        return DeviceKind::Mouse;
    }
    DeviceKind::Other
}

fn name(c: &Coll) -> String {
    if !c.name.is_empty() {
        return c.name.clone();
    }
    match c.vid {
        0x046D => "Logitech mouse".into(),
        0x1532 => "Razer mouse".into(),
        0x2DC8 => "8BitDo controller".into(),
        _ => "Wireless mouse".into(),
    }
}

/// ATK headsets share the vendor id but speak a serial protocol; never send
/// them mouse queries.
fn headset(c: &Coll) -> bool {
    c.vid == 0x373B && matches!(c.pid, 0x11CA | 0x11CB | 0x1203 | 0x1204)
}

fn collections() -> Vec<Coll> {
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVINTERFACE_HID), None, None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
            return vec![];
        };
        let mut out = vec![];
        for i in 0..512 {
            let mut iface = SP_DEVICE_INTERFACE_DATA { cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVINTERFACE_HID, i, &mut iface).is_err() {
                break;
            }
            let mut need = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(set, &iface, None, 0, Some(&mut need), None);
            if need == 0 || need > 8192 {
                continue;
            }
            let mut buf = vec![0u8; need as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &iface, Some(detail), need, None, None).is_err() {
                continue;
            }
            let path: Vec<u16> = {
                let start = &(*detail).DevicePath as *const u16;
                let mut v = vec![];
                let mut p = start;
                while *p != 0 {
                    v.push(*p);
                    p = p.add(1);
                }
                v.push(0);
                v
            };
            if let Some(c) = describe(path) {
                out.push(c);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        out
    }
}

fn open(path: &[u16]) -> Option<HANDLE> {
    unsafe {
        let h = CreateFileW(PCWSTR(path.as_ptr()), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
        (!h.is_invalid()).then_some(h)
    }
}

fn describe(path: Vec<u16>) -> Option<Coll> {
    unsafe {
        let h = open(&path)?;
        let mut attr = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut pp = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        let ok = HidD_GetAttributes(h, &mut attr) && HidD_GetPreparsedData(h, &mut pp) && HidP_GetCaps(pp, &mut caps) == HIDP_STATUS_SUCCESS;
        if pp.0 != 0 {
            HidD_FreePreparsedData(pp);
        }
        let mut name = String::new();
        if ok {
            let mut buf = [0u16; 128];
            if HidD_GetProductString(h, buf.as_mut_ptr() as *mut _, (buf.len() * 2) as u32) {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                name = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            }
        }
        let _ = CloseHandle(h);
        ok.then_some(Coll {
            path,
            vid: attr.VendorID,
            pid: attr.ProductID,
            page: caps.UsagePage,
            usage: caps.Usage,
            in_len: caps.InputReportByteLength as usize,
            out_len: caps.OutputReportByteLength as usize,
            feat_len: caps.FeatureReportByteLength as usize,
            name,
        })
    }
}

/// What came of a transfer that was just started, or nothing after `ms`. It is over for certain afterwards:
/// until then Windows may still write to `ov` and to the buffer, so neither can be let go before.
unsafe fn finish(h: HANDLE, ov: &OVERLAPPED, started: Result<()>, ms: u32) -> Option<u32> {
    if started.is_err_and(|e| e.code() != ERROR_IO_PENDING.to_hresult()) {
        return None;
    }
    let in_time = WaitForSingleObject(ov.hEvent, ms) == WAIT_OBJECT_0;
    if !in_time {
        let _ = CancelIoEx(h, Some(ov));
    }
    let mut n = 0u32;
    let done = GetOverlappedResult(h, ov, &mut n, true);
    (in_time && done.is_ok()).then_some(n)
}

/// Write one report and read one back, giving up after `ms`.
fn ask(h: HANDLE, out: &[u8], in_len: usize, ms: u32) -> Option<Vec<u8>> {
    unsafe {
        let ev = CreateEventW(None, true, false, None).ok()?;
        let mut buf = vec![0u8; in_len];
        let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
        let started = WriteFile(h, Some(out), None, Some(&mut ov));
        let wrote = finish(h, &ov, started, ms);
        let got = wrote.and_then(|_| {
            ov = OVERLAPPED { hEvent: ev, ..Default::default() };
            let started = ReadFile(h, Some(&mut buf), None, Some(&mut ov));
            finish(h, &ov, started, ms)
        });
        let _ = CloseHandle(ev);
        buf.truncate(got? as usize);
        Some(buf)
    }
}

fn razer(c: &Coll) -> Option<Charge> {
    unsafe {
        let h = open(&c.path)?;
        let mut found = None;
        for tid in [0x1F, 0x3F, 0xFF, 0x9F, 0x08] {
            let req = mouse::razer_request(tid, 0x80);
            let mut reply = [0u8; 91];
            if !HidD_SetFeature(h, req.as_ptr() as *const _, 91) {
                continue;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
            if HidD_GetFeature(h, reply.as_mut_ptr() as *mut _, 91) {
                if let Some(raw) = mouse::razer_value(&reply, tid, 0x80) {
                    let charging = {
                        let req = mouse::razer_request(tid, 0x84);
                        let mut reply = [0u8; 91];
                        (HidD_SetFeature(h, req.as_ptr() as *const _, 91) && {
                            std::thread::sleep(std::time::Duration::from_millis(15));
                            HidD_GetFeature(h, reply.as_mut_ptr() as *mut _, 91)
                        })
                        .then(|| mouse::razer_value(&reply, tid, 0x84).map(|v| v == 1))
                        .flatten()
                    };
                    found = Some(Charge { percent: mouse::razer_percent(raw), charging });
                    break;
                }
            }
        }
        let _ = CloseHandle(h);
        found
    }
}

fn kysona(c: &Coll) -> Option<Charge> {
    let h = open(&c.path)?;
    let found = (|| {
        // Online first: a sleeping mouse's dongle may answer with stale data.
        let online = ask(h, &mouse::kysona_request(0x03), c.in_len, 650)?;
        if mouse::kysona_online(&online) == Some(false) {
            return None;
        }
        let reply = ask(h, &mouse::kysona_request(0x04), c.in_len, 650)?;
        mouse::kysona_charge(&reply)
    })();
    unsafe {
        let _ = CloseHandle(h);
    }
    found
}

fn eightbitdo(c: &Coll) -> Option<Charge> {
    let h = open(&c.path)?;
    let found = (|| {
        let info = ask(h, &mouse::eightbitdo::request(mouse::eightbitdo::INFO, c.out_len), c.in_len, 650)?;
        if !mouse::eightbitdo::is_ultimate_2(&info) {
            return None;
        }
        let reply = ask(h, &mouse::eightbitdo::request(mouse::eightbitdo::BATTERY, c.out_len), c.in_len, 650)?;
        mouse::eightbitdo::parse_battery(&reply, false)
    })();
    unsafe {
        let _ = CloseHandle(h);
    }
    found
}

fn hidpp_all(c: &Coll) -> Vec<(u8, Charge)> {
    let Some(h) = open(&c.path) else { return Vec::new() };
    let found: Vec<(u8, Charge)> = (1..=6u8).filter_map(|device| Some((device, hidpp_device(h, c, device)?))).collect();
    unsafe {
        let _ = CloseHandle(h);
    }
    found
}

fn hidpp_call(h: HANDLE, c: &Coll, device: u8, feature: u8, function: u8, params: &[u8]) -> Option<Vec<u8>> {
    let req = mouse::hidpp_request(device, feature, function, params);
    let len = if c.out_len >= 20 { 20 } else { 7 };
    for _ in 0..4 {
        let reply = ask(h, &req[..len], c.in_len.max(7), 400)?;
        if let Some(p) = mouse::hidpp_params(&reply, device, feature, function) {
            return Some(p.to_vec());
        }
        // Some other traffic on the receiver; ask again.
    }
    None
}

fn hidpp_device(h: HANDLE, c: &Coll, device: u8) -> Option<Charge> {
    // Root feature, function 0: where does a feature id live on this device?
    let index = |id: u16| {
        let p = hidpp_call(h, c, device, 0, 0, &id.to_be_bytes())?;
        (*p.first()? != 0).then_some(p[0])
    };
    if let Some(f) = index(0x1004) {
        if let Some(p) = hidpp_call(h, c, device, f, 1, &[]) {
            if let Some(ch) = mouse::hidpp_unified(&p) {
                return Some(ch);
            }
        }
    }
    if let Some(f) = index(0x1000) {
        if let Some(p) = hidpp_call(h, c, device, f, 0, &[]) {
            if let Some(ch) = mouse::hidpp_level(&p) {
                return Some(ch);
            }
        }
    }
    if let Some(f) = index(0x1001) {
        if let Some(p) = hidpp_call(h, c, device, f, 0, &[]) {
            if let Some(ch) = mouse::hidpp_voltage(&p) {
                return Some(ch);
            }
        }
    }
    None
}

fn generic(c: &Coll) -> Option<Charge> {
    unsafe {
        let h = open(&c.path)?;
        let mut pp = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(h, &mut pp) {
            let _ = CloseHandle(h);
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let mut found = None;
        if HidP_GetCaps(pp, &mut caps) == HIDP_STATUS_SUCCESS {
            for (kind, count, len) in [(HidP_Feature, caps.NumberFeatureValueCaps, caps.FeatureReportByteLength), (HidP_Input, caps.NumberInputValueCaps, caps.InputReportByteLength)] {
                if count == 0 || len == 0 || found.is_some() {
                    continue;
                }
                let mut vc = vec![HIDP_VALUE_CAPS::default(); count as usize];
                let mut n = count;
                if HidP_GetValueCaps(kind, vc.as_mut_ptr(), &mut n, pp) != HIDP_STATUS_SUCCESS {
                    continue;
                }
                for v in &vc[..n as usize] {
                    let usage = if v.IsRange { v.Anonymous.Range.UsageMin } else { v.Anonymous.NotRange.Usage };
                    if !matches!((v.UsagePage, usage), (0x06, 0x20) | (0x85, 0x65)) {
                        continue;
                    }
                    let mut buf = vec![0u8; len as usize];
                    buf[0] = v.ReportID;
                    let got = if kind == HidP_Feature { HidD_GetFeature(h, buf.as_mut_ptr() as *mut _, len as u32) } else { HidD_GetInputReport(h, buf.as_mut_ptr() as *mut _, len as u32) };
                    if !got {
                        continue;
                    }
                    let mut value = 0u32;
                    if HidP_GetUsageValue(kind, v.UsagePage, Some(v.LinkCollection), usage, &mut value, pp, &buf) == HIDP_STATUS_SUCCESS {
                        if let Some(pct) = mouse::generic_percent(value, v.LogicalMin, v.LogicalMax) {
                            found = Some(Charge { percent: pct, charging: None });
                        }
                    }
                }
            }
        }
        HidD_FreePreparsedData(pp);
        let _ = CloseHandle(h);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Pipes::*;

    /// The two ends of a pipe, one of them in place of the mouse.
    fn pair(name: &str) -> (HANDLE, HANDLE) {
        let path: Vec<u16> = format!(r"\\.\pipe\smooth-test-{name}-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let mouse = unsafe { CreateNamedPipeW(PCWSTR(path.as_ptr()), PIPE_ACCESS_DUPLEX, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE, 1, 64, 64, 0, None) };
        assert!(!mouse.is_invalid());
        (open(&path).unwrap(), mouse)
    }

    #[test]
    fn a_silent_mouse_is_given_up_and_can_be_asked_again() {
        let (h, mouse) = pair("silent");
        let since = std::time::Instant::now();
        for _ in 0..20 {
            assert_eq!(ask(h, &[1, 2, 3], 16, 10), None);
        }
        assert!(since.elapsed() < std::time::Duration::from_secs(5));
        // Nothing of the given up questions is still waiting to take the answer.
        unsafe { WriteFile(mouse, Some(&[7, 8, 9]), None, None).unwrap() };
        assert_eq!(ask(h, &[1], 16, 1000), Some(vec![7, 8, 9]));
        unsafe {
            CloseHandle(h).unwrap();
            CloseHandle(mouse).unwrap();
        }
    }

    #[test]
    fn a_mouse_that_is_gone_has_no_answer() {
        let (h, mouse) = pair("gone");
        unsafe { CloseHandle(mouse).unwrap() };
        assert_eq!(ask(h, &[1], 16, 1000), None);
        unsafe { CloseHandle(h).unwrap() };
    }
}
