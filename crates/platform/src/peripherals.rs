//! Wireless device batteries. BatteryHub handles the full vendor catalog when available;
//! otherwise Smooth falls back to native Bluetooth (`DEVPKEY_Device_BatteryPercentage`),
//! BLE GATT Battery Service (`0x180F` / `0x2A19`), 2.4 GHz HID receivers (`mouse::batteries`),
//! and wireless Xbox controllers (XInput).
//!
//! BLE GATT and XInput approaches informed by `battery-hub/battery-hub` (MIT).
use crate::{mouse, net, util, Post};
use smooth_core::battery::{self, DeviceKind, Peripheral};
use std::collections::HashSet;
use std::env;
use std::fs::File;
use std::io::Read;
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::{Duration, Instant};
use windows::core::{s, w};
use windows::Devices::Bluetooth::GenericAttributeProfile::{GattCharacteristicUuids, GattCommunicationStatus, GattServiceUuids};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{ERROR_BROKEN_PIPE, FreeLibrary, HANDLE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::{Pipes::PeekNamedPipe, Registry::*, Threading::CREATE_NO_WINDOW};
use windows_future::{AsyncStatus, IAsyncOperation};

const MAX_BYTES: usize = 1024 * 1024;
const SNAPSHOT_MAX_AGE: Duration = Duration::from_secs(5 * 60);
const POLL_TIMEOUT: Duration = Duration::from_secs(20);
const EXE: &str = "BatteryHub.exe";
// BatteryHub's Inno Setup AppId, including the suffix used for its uninstall entry.
const INSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{7E0B5C2A-3F4D-4C8E-9B61-2D5A8F1C4E93}_is1";
const INSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{7E0B5C2A-3F4D-4C8E-9B61-2D5A8F1C4E93}_is1";

fn batteryhub_exe() -> Option<PathBuf> {
    let explicit = env::var_os("SMOOTH_BATTERYHUB").map(PathBuf::from);
    let installed = [(HKEY_CURRENT_USER, INSTALL), (HKEY_LOCAL_MACHINE, INSTALL), (HKEY_LOCAL_MACHINE, INSTALL_32)]
        .into_iter()
        .filter_map(|(root, key)| util::reg_text(root, key, "InstallLocation"))
        .map(|dir| PathBuf::from(dir).join(EXE));
    let path = env::var_os("PATH");
    let on_path = path.iter().flat_map(|dirs| env::split_paths(dirs)).map(|dir| dir.join(EXE));
    explicit.into_iter().chain(installed).chain(on_path).find(|exe| exe.is_absolute() && exe.is_file())
}

fn snapshot(path: &Path) -> Option<Vec<Peripheral>> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.modified().ok()?.elapsed().ok()? > SNAPSHOT_MAX_AGE {
        return None;
    }
    let mut json = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut json).ok()?;
    (json.len() <= MAX_BYTES).then(|| battery::snapshot(&json)).flatten()
}

fn collect(child: &mut Child) -> Option<Vec<u8>> {
    let mut stdout = child.stdout.take()?;
    let pipe = HANDLE(stdout.as_raw_handle());
    let until = Instant::now() + POLL_TIMEOUT;
    let mut json = Vec::new();
    let mut chunk = [0; 4096];
    // Drain the pipe as the child writes, including output larger than the pipe buffer.
    while Instant::now() < until {
        let exit = child.try_wait().ok()?;
        let mut available = 0;
        if let Err(e) = unsafe { PeekNamedPipe(pipe, None, 0, None, Some(&mut available), None) } {
            if e.code() != ERROR_BROKEN_PIPE.to_hresult() {
                return None;
            }
        }
        if available > 0 {
            let n = (available as usize).min(chunk.len());
            if json.len() + n > MAX_BYTES {
                return None;
            }
            let read = stdout.read(&mut chunk[..n]).ok()?;
            json.extend_from_slice(&chunk[..read]);
        } else if let Some(exit) = exit {
            return exit.success().then_some(json);
        } else {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    None
}

fn poll(exe: &Path) -> Option<Vec<Peripheral>> {
    if !exe.is_file() {
        return None;
    }
    let mut child = Command::new(exe).arg("--json").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    if let Some(json) = collect(&mut child) {
        return battery::poll(&json);
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn wait_winrt<T: windows::core::RuntimeType>(op: &IAsyncOperation<T>, timeout: Duration) -> Option<T> {
    let deadline = Instant::now() + timeout;
    loop {
        match op.Status().ok()? {
            AsyncStatus::Started => {
                if Instant::now() >= deadline {
                    let _ = op.Cancel();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            AsyncStatus::Completed => return op.GetResults().ok(),
            _ => return None,
        }
    }
}

fn read_ble_gatt_level(device_id: &windows::core::HSTRING) -> Option<u8> {
    let device = wait_winrt(&BluetoothLEDevice::FromIdAsync(device_id).ok()?, Duration::from_secs(3))?;
    let services = wait_winrt(&device.GetGattServicesForUuidWithCacheModeAsync(GattServiceUuids::Battery().ok()?, BluetoothCacheMode::Uncached).ok()?, Duration::from_secs(4))?;
    if services.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let service_list = services.Services().ok()?;
    for service in service_list {
        let Ok(chars_op) = service.GetCharacteristicsForUuidWithCacheModeAsync(GattCharacteristicUuids::BatteryLevel().ok()?, BluetoothCacheMode::Uncached) else { continue };
        let Some(chars) = wait_winrt(&chars_op, Duration::from_secs(3)) else { continue };
        if chars.Status().ok() != Some(GattCommunicationStatus::Success) {
            continue;
        }
        let Ok(char_list) = chars.Characteristics() else { continue };
        for ch in char_list {
            let Ok(val_op) = ch.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached) else { continue };
            let Some(val) = wait_winrt(&val_op, Duration::from_secs(3)) else { continue };
            if val.Status().ok() != Some(GattCommunicationStatus::Success) {
                continue;
            }
            let Ok(buf) = val.Value() else { continue };
            if buf.Length().unwrap_or(0) < 1 {
                continue;
            }
            if let Ok(reader) = DataReader::FromBuffer(&buf) {
                if let Ok(level) = reader.ReadByte() {
                    if level <= 100 {
                        return Some(level);
                    }
                }
            }
        }
    }
    None
}

fn ble_gatt_batteries(already: &HashSet<String>) -> Vec<Peripheral> {
    let Ok(selector) = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected) else {
        return Vec::new();
    };
    let Ok(find_op) = DeviceInformation::FindAllAsyncAqsFilter(&selector) else {
        return Vec::new();
    };
    let Some(list) = wait_winrt(&find_op, Duration::from_secs(4)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for info in list {
        let Ok(name) = info.Name().map(|n| n.to_string()) else { continue };
        let trimmed = name.trim();
        if trimmed.is_empty() || already.contains(&trimmed.to_lowercase()) {
            continue;
        }
        let Ok(id) = info.Id() else { continue };
        if let Some(level) = read_ble_gatt_level(&id) {
            out.push(Peripheral { name: trimmed.to_string(), kind: DeviceKind::Other, percent: Some(level), live: true, ..Default::default() });
        }
    }
    out
}

fn xinput_level(level: u8) -> Option<(u8, &'static str)> {
    match level {
        0 => Some((5, "Empty")),
        1 => Some((25, "Low")),
        2 => Some((60, "Medium")),
        3 => Some((100, "Full")),
        _ => None,
    }
}

fn xinput_batteries() -> Vec<Peripheral> {
    #[repr(C)]
    #[derive(Default)]
    struct BatteryInfo {
        battery_type: u8,
        battery_level: u8,
    }
    type XInputGetBatteryInfoFn = unsafe extern "system" fn(u32, u8, *mut BatteryInfo) -> u32;
    const ERROR_SUCCESS: u32 = 0;
    const BATTERY_DEVTYPE_GAMEPAD: u8 = 0;
    const BATTERY_TYPE_DISCONNECTED: u8 = 0;
    const BATTERY_TYPE_WIRED: u8 = 1;

    let mut out = Vec::new();
    unsafe {
        let Ok(module) = LoadLibraryW(w!("xinput1_4.dll")) else { return out };
        if let Some(proc) = GetProcAddress(module, s!("XInputGetBatteryInformation")) {
            let get: XInputGetBatteryInfoFn = std::mem::transmute::<unsafe extern "system" fn() -> isize, XInputGetBatteryInfoFn>(proc);
            for user in 0..4u32 {
                let mut info = BatteryInfo::default();
                if get(user, BATTERY_DEVTYPE_GAMEPAD, &mut info) != ERROR_SUCCESS {
                    continue;
                }
                if info.battery_type == BATTERY_TYPE_DISCONNECTED || info.battery_type == BATTERY_TYPE_WIRED {
                    continue;
                }
                if let Some((percent, label)) = xinput_level(info.battery_level) {
                    out.push(Peripheral {
                        name: format!("Xbox Controller {}", user + 1),
                        kind: DeviceKind::Gamepad,
                        percent: Some(percent),
                        level: label.into(),
                        live: true,
                        ..Default::default()
                    });
                }
            }
        }
        let _ = FreeLibrary(module);
    }
    out
}

fn merge_peripherals(groups: impl IntoIterator<Item = Vec<Peripheral>>) -> Vec<Peripheral> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for group in groups {
        for dev in group {
            let key = dev.name.trim().to_lowercase();
            if key.is_empty() || !seen.insert(key) {
                continue;
            }
            out.push(dev);
        }
    }
    out
}

pub fn read() -> Vec<Peripheral> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(env::temp_dir);
    let snapshot_path = local.join(r"WirelessBattery\status.json");
    if let Some(devices) = snapshot(&snapshot_path) {
        return devices;
    }
    if let Some(devices) = batteryhub_exe().as_deref().and_then(poll) {
        return devices;
    }
    let bt_kind = |k: smooth_core::bluetooth::DeviceKind| {
        use smooth_core::bluetooth::DeviceKind as K;
        match k {
            K::Mouse => DeviceKind::Mouse,
            K::Headphones => DeviceKind::Headset,
            K::Keyboard => DeviceKind::Keyboard,
            K::Gamepad => DeviceKind::Gamepad,
            K::Phone => DeviceKind::Phone,
            K::Speaker => DeviceKind::Speaker,
            K::Other => DeviceKind::Other,
        }
    };
    let bt: Vec<Peripheral> = if net::bluetooth_on() {
        net::paired()
            .into_iter()
            .filter_map(|d| Some(Peripheral { name: d.name, kind: bt_kind(d.kind), percent: Some(d.battery?), live: true, ..Default::default() }))
            .collect()
    } else {
        Vec::new()
    };
    let known: HashSet<String> = bt.iter().map(|d| d.name.trim().to_lowercase()).collect();
    let ble = if net::bluetooth_on() { ble_gatt_batteries(&known) } else { Vec::new() };
    let hid: Vec<Peripheral> = mouse::batteries()
        .into_iter()
        .map(|m| Peripheral { name: m.name, kind: m.kind, percent: Some(m.percent), charging: m.charging.unwrap_or(false), live: true, ..Default::default() })
        .collect();
    let xinput = xinput_batteries();
    merge_peripherals([bt, ble, hid, xinput])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xinput_maps_coarse_levels_with_labels() {
        assert_eq!(xinput_level(0), Some((5, "Empty")));
        assert_eq!(xinput_level(1), Some((25, "Low")));
        assert_eq!(xinput_level(2), Some((60, "Medium")));
        assert_eq!(xinput_level(3), Some((100, "Full")));
        assert_eq!(xinput_level(4), None);
    }

    #[test]
    fn merge_peripherals_deduplicates_preserving_priority() {
        let a = vec![Peripheral { name: "MX Master".into(), percent: Some(80), live: true, ..Default::default() }];
        let b = vec![
            Peripheral { name: "mx master".into(), percent: Some(75), live: true, ..Default::default() },
            Peripheral { name: "Keychron K2".into(), kind: DeviceKind::Keyboard, percent: Some(55), live: true, ..Default::default() },
        ];
        let merged = merge_peripherals([a, b]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].percent, Some(80));
        assert_eq!(merged[1].name, "Keychron K2");
    }
}

pub fn start(post: Post<Vec<Peripheral>>) -> SyncSender<()> {
    let (tx, rx) = sync_channel(1);
    crate::util::thread("peripheral batteries", move || {
        while rx.recv().is_ok() {
            post(read());
        }
    });
    tx
}
