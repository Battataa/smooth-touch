//! Windows Studio Effects (Copilot+ / NPU camera effects) via Media Foundation.
//!
//! Uses dynamic loading of `mfplat.dll` and `mf.dll` so Smooth still starts cleanly on
//! Windows N / Server editions without the Media Feature Pack.
//!
//! - Discovery & live control use `IMFExtendedCameraController` (Background Blur /
//!   Portrait Blur, Eye Contact / Teleprompter, Auto Framing) and `IKsControl` on
//!   `KSPROPERTYSETID_WINDOWS_STUDIO` (Portrait Light, Creative Filters).
//! - Initial persisted defaults are read from `IMFCameraConfigurationManager::LoadDefaults`,
//!   and `SaveDefaults` is attempted opportunistically when applying changes.

use std::mem::size_of;
use windows::core::{s, w, Interface, GUID, HRESULT, PCSTR};
use windows::Win32::Media::KernelStreaming::{
    IKsControl, KSPROPERTYSETID_ExtendedCameraControl, KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_BLUR, KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_OFF,
    KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_SHALLOWFOCUS, KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING, KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_MANUAL,
    KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_OFF, KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_ON, KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_STARE, KSCAMERA_EXTENDEDPROP_FILTERSCOPE,
    KSCAMERA_EXTENDEDPROP_HEADER, KSCAMERA_EXTENDEDPROP_VALUE, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_CAMERACONTROL_EXTENDED_BACKGROUNDSEGMENTATION,
    KSPROPERTY_CAMERACONTROL_EXTENDED_DIGITALWINDOW, KSPROPERTY_CAMERACONTROL_EXTENDED_EYEGAZECORRECTION, KSPROPERTY_TYPE_GET, KSPROPERTY_TYPE_SET,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_CameraConfigurationManager, IMFActivate, IMFAttributes, IMFCameraConfigurationManager, IMFExtendedCameraController, IMFGetService, IMFMediaSource, MFSTARTUP_LITE,
    MF_CAMERA_CONTROL_CONFIGURATION_TYPE_POSTSTART, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_VERSION,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// Custom property set exposed by Windows Studio Effects (Copilot+ NPU drivers).
pub const KSPROPERTYSETID_WINDOWS_STUDIO: GUID = GUID::from_u128(0x1666d655_21a6_4982_9728_52c39e869f90);
pub const KSPROPERTY_WINDOWSSTUDIO_STAGELIGHT: u32 = 1;
pub const KSPROPERTY_WINDOWSSTUDIO_CREATIVEFILTER: u32 = 2;

pub const STAGELIGHT_ON: u64 = 0x1;
pub const CREATIVEFILTER_ILLUSTRATED: u64 = 0x1;
pub const CREATIVEFILTER_ANIMATED: u64 = 0x2;
pub const CREATIVEFILTER_WATERCOLOR: u64 = 0x4;

/// Windows camera settings page URI.
pub const PAGE: &str = "ms-settings:camera";

/// Background blur mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blur {
    #[default]
    Off,
    Standard,
    Portrait,
}

/// Eye contact correction mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EyeContact {
    #[default]
    Off,
    Standard,
    Teleprompter,
}

/// Creative filter mode (Copilot+ NPU PCs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreativeFilter {
    #[default]
    Off,
    Illustrated,
    Animated,
    Watercolor,
}

/// Hardware capabilities reported by the active Studio Effects camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub standard_blur: bool,
    pub portrait_blur: bool,
    pub eye_contact: bool,
    pub teleprompter: bool,
    pub auto_framing: bool,
    pub portrait_light: bool,
    pub creative_illustrated: bool,
    pub creative_animated: bool,
    pub creative_watercolor: bool,
}

impl Caps {
    pub fn any_creative(self) -> bool {
        self.creative_illustrated || self.creative_animated || self.creative_watercolor
    }
    pub fn any_blur(self) -> bool {
        self.standard_blur || self.portrait_blur
    }
    pub fn any(self) -> bool {
        self.any_blur() || self.eye_contact || self.auto_framing || self.portrait_light || self.any_creative()
    }
}

/// Selected Windows Studio Effects configuration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desired {
    pub blur: Blur,
    pub eye_contact: EyeContact,
    pub auto_framing: bool,
    pub portrait_light: bool,
    pub creative_filter: CreativeFilter,
}

impl Desired {
    pub fn any_active(self) -> bool {
        self.active_count() > 0
    }
    pub fn active_count(self) -> usize {
        (self.blur != Blur::Off) as usize
            + (self.eye_contact != EyeContact::Off) as usize
            + self.auto_framing as usize
            + self.portrait_light as usize
            + (self.creative_filter != CreativeFilter::Off) as usize
    }
}

/// Snapshot of Windows Studio Effects support and current toggles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub supported: bool,
    pub camera_name: String,
    pub symbolic_link: String,
    pub caps: Caps,
    pub desired: Desired,
    /// Last non-empty effect selection so the quick tile / master switch can restore it.
    pub last_active: Option<Desired>,
}

impl State {
    pub fn any_active(&self) -> bool {
        self.desired.any_active()
    }
    /// Remember current non-empty selection before turning everything off, or restore it.
    pub fn toggle_master(&mut self) -> bool {
        if self.desired.any_active() {
            self.last_active = Some(self.desired);
            self.desired = Desired::default();
            true
        } else if let Some(prev) = self.last_active.filter(|d| d.any_active()) {
            self.desired = prev;
            true
        } else {
            false
        }
    }
    /// Default quick preset when enabling from scratch with no history.
    pub fn default_preset(&self) -> Desired {
        let mut d = Desired::default();
        if self.caps.portrait_blur {
            d.blur = Blur::Portrait;
        } else if self.caps.standard_blur {
            d.blur = Blur::Standard;
        } else if self.caps.auto_framing {
            d.auto_framing = true;
        } else if self.caps.eye_contact {
            d.eye_contact = EyeContact::Standard;
        } else if self.caps.portrait_light {
            d.portrait_light = true;
        }
        d
    }
}

pub fn blur_to_flags(b: Blur) -> u64 {
    match b {
        Blur::Off => KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_OFF,
        Blur::Standard => KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_BLUR,
        Blur::Portrait => KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_BLUR | KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_SHALLOWFOCUS,
    }
}

pub fn flags_to_blur(flags: u64) -> Blur {
    if flags & KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_SHALLOWFOCUS != 0 {
        Blur::Portrait
    } else if flags & KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_BLUR != 0 {
        Blur::Standard
    } else {
        Blur::Off
    }
}

pub fn eye_to_flags(e: EyeContact) -> u64 {
    match e {
        EyeContact::Off => KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_OFF,
        EyeContact::Standard => KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_ON,
        EyeContact::Teleprompter => KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_STARE,
    }
}

pub fn flags_to_eye(flags: u64) -> EyeContact {
    if flags & KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_STARE != 0 {
        EyeContact::Teleprompter
    } else if flags & KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_ON != 0 {
        EyeContact::Standard
    } else {
        EyeContact::Off
    }
}

pub fn creative_to_flags(f: CreativeFilter) -> u64 {
    match f {
        CreativeFilter::Off => 0,
        CreativeFilter::Illustrated => CREATIVEFILTER_ILLUSTRATED,
        CreativeFilter::Animated => CREATIVEFILTER_ANIMATED,
        CreativeFilter::Watercolor => CREATIVEFILTER_WATERCOLOR,
    }
}

pub fn flags_to_creative(flags: u64) -> CreativeFilter {
    if flags & CREATIVEFILTER_WATERCOLOR != 0 {
        CreativeFilter::Watercolor
    } else if flags & CREATIVEFILTER_ANIMATED != 0 {
        CreativeFilter::Animated
    } else if flags & CREATIVEFILTER_ILLUSTRATED != 0 {
        CreativeFilter::Illustrated
    } else {
        CreativeFilter::Off
    }
}

#[repr(C)]
#[derive(Default)]
struct StudioExtProp {
    hdr: KSCAMERA_EXTENDEDPROP_HEADER,
    val: KSCAMERA_EXTENDEDPROP_VALUE,
}

type FnMFStartup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type FnMFShutdown = unsafe extern "system" fn() -> HRESULT;
type FnMFCreateAttributes = unsafe extern "system" fn(*mut *mut core::ffi::c_void, u32) -> HRESULT;
type FnMFEnumDeviceSources = unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut *mut core::ffi::c_void, *mut u32) -> HRESULT;

struct MfApi {
    startup: FnMFStartup,
    shutdown: FnMFShutdown,
    create_attributes: FnMFCreateAttributes,
    enum_sources: FnMFEnumDeviceSources,
}

impl MfApi {
    fn load() -> Option<Self> {
        unsafe {
            let mfplat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let mf = LoadLibraryExW(w!("mf.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |lib, name: PCSTR| GetProcAddress(lib, name);
            type FarProc = unsafe extern "system" fn() -> isize;
            Some(Self {
                startup: std::mem::transmute::<FarProc, FnMFStartup>(find(mfplat, s!("MFStartup"))?),
                shutdown: std::mem::transmute::<FarProc, FnMFShutdown>(find(mfplat, s!("MFShutdown"))?),
                create_attributes: std::mem::transmute::<FarProc, FnMFCreateAttributes>(find(mfplat, s!("MFCreateAttributes"))?),
                enum_sources: std::mem::transmute::<FarProc, FnMFEnumDeviceSources>(find(mf, s!("MFEnumDeviceSources"))?),
            })
        }
    }
}

struct ComGuard(bool);
impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

struct MfGuard<'a> {
    api: &'a MfApi,
    ok: bool,
}
impl<'a> MfGuard<'a> {
    fn new(api: &'a MfApi) -> Option<Self> {
        let ok = unsafe { (api.startup)(MF_VERSION, MFSTARTUP_LITE) }.is_ok();
        ok.then_some(Self { api, ok })
    }
}
impl Drop for MfGuard<'_> {
    fn drop(&mut self) {
        if self.ok {
            let _ = unsafe { (self.api.shutdown)() };
        }
    }
}

fn attr_string(a: &IMFAttributes, key: &GUID) -> String {
    unsafe {
        let Ok(len) = a.GetStringLength(key) else { return String::new() };
        if len == 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        if a.GetString(key, &mut buf, None).is_ok() {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

fn enum_cameras(api: &MfApi) -> Vec<IMFActivate> {
    unsafe {
        let mut raw_attrs = std::ptr::null_mut();
        if (api.create_attributes)(&mut raw_attrs, 1).is_err() || raw_attrs.is_null() {
            return vec![];
        }
        let attrs = IMFAttributes::from_raw(raw_attrs);
        if attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID).is_err() {
            return vec![];
        }
        let mut ptr: *mut *mut core::ffi::c_void = std::ptr::null_mut();
        let mut count = 0u32;
        if (api.enum_sources)(attrs.as_raw(), &mut ptr, &mut count).is_err() || ptr.is_null() {
            return vec![];
        }
        let mut out = Vec::with_capacity(count as usize);
        let slice = std::slice::from_raw_parts_mut(ptr, count as usize);
        for item in slice {
            if !item.is_null() {
                out.push(IMFActivate::from_raw(*item));
                *item = std::ptr::null_mut();
            }
        }
        CoTaskMemFree(Some(ptr as *const _));
        out
    }
}

fn ks_get_studio(ks: &IKsControl, id: u32) -> Option<(u64, u64)> {
    let prop = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPERTYSETID_WINDOWS_STUDIO, Id: id, Flags: KSPROPERTY_TYPE_GET } } };
    let mut data = StudioExtProp::default();
    data.hdr.Version = 1;
    data.hdr.PinId = KSCAMERA_EXTENDEDPROP_FILTERSCOPE;
    data.hdr.Size = size_of::<StudioExtProp>() as u32;
    let mut returned = 0u32;
    unsafe {
        ks.KsProperty(&prop, size_of::<KSIDENTIFIER>() as u32, (&mut data as *mut StudioExtProp).cast(), size_of::<StudioExtProp>() as u32, &mut returned).ok()?;
    }
    Some((data.hdr.Capability, data.hdr.Flags))
}

fn ks_set_studio(ks: &IKsControl, id: u32, flags: u64) -> bool {
    let prop = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPERTYSETID_WINDOWS_STUDIO, Id: id, Flags: KSPROPERTY_TYPE_SET } } };
    let mut data = StudioExtProp::default();
    data.hdr.Version = 1;
    data.hdr.PinId = KSCAMERA_EXTENDEDPROP_FILTERSCOPE;
    data.hdr.Size = size_of::<StudioExtProp>() as u32;
    data.hdr.Flags = flags;
    let mut returned = 0u32;
    unsafe { ks.KsProperty(&prop, size_of::<KSIDENTIFIER>() as u32, (&mut data as *mut StudioExtProp).cast(), size_of::<StudioExtProp>() as u32, &mut returned).is_ok() }
}

fn load_persisted_defaults(attrs: &IMFAttributes, desired: &mut Desired) {
    let Ok(mgr) = (unsafe { CoCreateInstance::<_, IMFCameraConfigurationManager>(&CLSID_CameraConfigurationManager, None, CLSCTX_INPROC_SERVER) }) else {
        return;
    };
    let Ok(col) = (unsafe { mgr.LoadDefaults(attrs) }) else { return };
    let count = unsafe { col.GetControlCount() };
    for j in 0..count {
        let Ok(ctrl) = (unsafe { col.GetControl(j) }) else { continue };
        let mut cptr = std::ptr::null_mut();
        let mut csize = 0u32;
        let mut dptr = std::ptr::null_mut();
        let mut dsize = 0u32;
        if unsafe { ctrl.LockControlData(&mut cptr, &mut csize, Some(&mut dptr), Some(&mut dsize)) }.is_ok() {
            if !cptr.is_null() && !dptr.is_null() && csize as usize >= size_of::<KSIDENTIFIER>() && dsize as usize >= size_of::<KSCAMERA_EXTENDEDPROP_HEADER>() {
                let ks = unsafe { &*(cptr as *const KSIDENTIFIER) };
                let (set, id) = unsafe { (ks.Anonymous.Anonymous.Set, ks.Anonymous.Anonymous.Id) };
                let hdr = unsafe { *(dptr as *const KSCAMERA_EXTENDEDPROP_HEADER) };
                if set == KSPROPERTYSETID_ExtendedCameraControl {
                    if id == KSPROPERTY_CAMERACONTROL_EXTENDED_BACKGROUNDSEGMENTATION.0 as u32 {
                        desired.blur = flags_to_blur(hdr.Flags);
                    } else if id == KSPROPERTY_CAMERACONTROL_EXTENDED_EYEGAZECORRECTION.0 as u32 {
                        desired.eye_contact = flags_to_eye(hdr.Flags);
                    } else if id == KSPROPERTY_CAMERACONTROL_EXTENDED_DIGITALWINDOW.0 as u32 {
                        desired.auto_framing = hdr.Flags & KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING != 0;
                    }
                } else if set == KSPROPERTYSETID_WINDOWS_STUDIO {
                    if id == KSPROPERTY_WINDOWSSTUDIO_STAGELIGHT {
                        desired.portrait_light = hdr.Flags & STAGELIGHT_ON != 0;
                    } else if id == KSPROPERTY_WINDOWSSTUDIO_CREATIVEFILTER {
                        desired.creative_filter = flags_to_creative(hdr.Flags);
                    }
                }
            }
            let _ = unsafe { ctrl.UnlockControlData() };
        }
    }
}

fn inspect_camera(act: &IMFActivate) -> Option<(Caps, Desired)> {
    let src = unsafe { act.ActivateObject::<IMFMediaSource>() }.ok()?;
    let mut caps = Caps::default();
    let mut live = Desired::default();

    if let Ok(ec) = src.cast::<IMFGetService>().and_then(|gs| unsafe { gs.GetService::<IMFExtendedCameraController>(&GUID::zeroed()) }) {
        if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_BACKGROUNDSEGMENTATION.0 as u32) } {
            let k = unsafe { c.GetCapabilities() };
            caps.standard_blur = k & KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_BLUR != 0;
            caps.portrait_blur = k & KSCAMERA_EXTENDEDPROP_BACKGROUNDSEGMENTATION_SHALLOWFOCUS != 0;
            live.blur = flags_to_blur(unsafe { c.GetFlags() });
        }
        if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_EYEGAZECORRECTION.0 as u32) } {
            let k = unsafe { c.GetCapabilities() };
            caps.eye_contact = k & KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_ON != 0;
            caps.teleprompter = k & KSCAMERA_EXTENDEDPROP_EYEGAZECORRECTION_STARE != 0;
            live.eye_contact = flags_to_eye(unsafe { c.GetFlags() });
        }
        if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_DIGITALWINDOW.0 as u32) } {
            let k = unsafe { c.GetCapabilities() };
            caps.auto_framing = k & KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING != 0;
            live.auto_framing = unsafe { c.GetFlags() } & KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING != 0;
        }
    }

    if let Ok(ks) = src.cast::<IKsControl>() {
        if let Some((k, f)) = ks_get_studio(&ks, KSPROPERTY_WINDOWSSTUDIO_STAGELIGHT) {
            caps.portrait_light = k & STAGELIGHT_ON != 0;
            live.portrait_light = f & STAGELIGHT_ON != 0;
        }
        if let Some((k, f)) = ks_get_studio(&ks, KSPROPERTY_WINDOWSSTUDIO_CREATIVEFILTER) {
            caps.creative_illustrated = k & CREATIVEFILTER_ILLUSTRATED != 0;
            caps.creative_animated = k & CREATIVEFILTER_ANIMATED != 0;
            caps.creative_watercolor = k & CREATIVEFILTER_WATERCOLOR != 0;
            live.creative_filter = flags_to_creative(f);
        }
    }

    let _ = unsafe { src.Shutdown() };
    Some((caps, live))
}

/// Discovers whether this PC has a Windows Studio Effects camera and reads its capabilities
/// and current defaults. Runs cleanly off the UI thread without opening any capture stream.
pub fn probe() -> State {
    let Some(api) = MfApi::load() else { return State::default() };
    let _com = ComGuard::new();
    let Some(_mf) = MfGuard::new(&api) else { return State::default() };

    for act in enum_cameras(&api) {
        let Ok(attrs) = act.cast::<IMFAttributes>() else { continue };
        let Some((caps, live)) = inspect_camera(&act) else { continue };
        if !caps.any() {
            continue;
        }
        let camera_name = attr_string(&attrs, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME);
        let symbolic_link = attr_string(&attrs, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK);
        let mut desired = Desired::default();
        load_persisted_defaults(&attrs, &mut desired);
        // Live FrameServer flags take precedence if any are currently active.
        if live.any_active() {
            desired = live;
        }
        let last_active = desired.any_active().then_some(desired);
        return State { supported: true, camera_name, symbolic_link, caps, desired, last_active };
    }
    State::default()
}

/// Reads the live hardware flags while a camera stream is active so Smooth stays in sync
/// with toggles made inside Windows Quick Settings or conferencing apps.
pub fn read_live(symbolic_link: &str) -> Option<Desired> {
    let api = MfApi::load()?;
    let _com = ComGuard::new();
    let _mf = MfGuard::new(&api)?;

    for act in enum_cameras(&api) {
        let Ok(attrs) = act.cast::<IMFAttributes>() else { continue };
        let link = attr_string(&attrs, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK);
        if !symbolic_link.is_empty() && !link.eq_ignore_ascii_case(symbolic_link) {
            continue;
        }
        let (caps, live) = inspect_camera(&act)?;
        if caps.any() {
            return Some(live);
        }
    }
    None
}

/// Opportunistically persist defaults via `IMFCameraConfigurationManager::SaveDefaults`.
/// Succeeds if Smooth runs elevated; silently ignored on standard user tokens (`E_ACCESSDENIED`).
fn try_save_defaults(attrs: &IMFAttributes, caps: Caps, desired: Desired) {
    let Ok(mgr) = (unsafe { CoCreateInstance::<_, IMFCameraConfigurationManager>(&CLSID_CameraConfigurationManager, None, CLSCTX_INPROC_SERVER) }) else {
        return;
    };
    let Ok(col) = (unsafe { mgr.LoadDefaults(attrs) }) else { return };
    let dsize = (size_of::<KSCAMERA_EXTENDEDPROP_HEADER>() + size_of::<KSCAMERA_EXTENDEDPROP_VALUE>()) as u32;
    let set_ext = |prop_id: u32, flags: u64| unsafe {
        if let Ok(ctrl) = col.GetOrAddExtendedControl(MF_CAMERA_CONTROL_CONFIGURATION_TYPE_POSTSTART, prop_id, KSCAMERA_EXTENDEDPROP_FILTERSCOPE, dsize) {
            let mut cptr = std::ptr::null_mut();
            let mut csize = 0u32;
            let mut dptr = std::ptr::null_mut();
            let mut actual = 0u32;
            if ctrl.LockControlData(&mut cptr, &mut csize, Some(&mut dptr), Some(&mut actual)).is_ok() {
                if !dptr.is_null() && actual as usize >= size_of::<KSCAMERA_EXTENDEDPROP_HEADER>() {
                    let hdr = &mut *(dptr as *mut KSCAMERA_EXTENDEDPROP_HEADER);
                    hdr.Version = 1;
                    hdr.PinId = KSCAMERA_EXTENDEDPROP_FILTERSCOPE;
                    hdr.Size = actual;
                    hdr.Flags = flags;
                }
                let _ = ctrl.UnlockControlData();
            }
        }
    };
    if caps.any_blur() {
        set_ext(KSPROPERTY_CAMERACONTROL_EXTENDED_BACKGROUNDSEGMENTATION.0 as u32, blur_to_flags(desired.blur));
    }
    if caps.eye_contact {
        set_ext(KSPROPERTY_CAMERACONTROL_EXTENDED_EYEGAZECORRECTION.0 as u32, eye_to_flags(desired.eye_contact));
    }
    if caps.auto_framing {
        let flags = if desired.auto_framing { KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING } else { KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_MANUAL };
        set_ext(KSPROPERTY_CAMERACONTROL_EXTENDED_DIGITALWINDOW.0 as u32, flags);
    }
    let _ = unsafe { mgr.SaveDefaults(&col) };
}

/// Applies all supported Windows Studio Effects flags to the target camera through
/// Windows FrameServer (`IMFExtendedCameraControl` + `IKsControl`).
pub fn apply(symbolic_link: &str, caps: Caps, desired: Desired) -> bool {
    let Some(api) = MfApi::load() else { return false };
    let _com = ComGuard::new();
    let Some(_mf) = MfGuard::new(&api) else { return false };

    let cams = enum_cameras(&api);
    let target = cams
        .iter()
        .find(|act| {
            !symbolic_link.is_empty() && act.cast::<IMFAttributes>().is_ok_and(|a| attr_string(&a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK).eq_ignore_ascii_case(symbolic_link))
        })
        .or_else(|| cams.first());
    let Some(act) = target else { return false };

    let Ok(src) = (unsafe { act.ActivateObject::<IMFMediaSource>() }) else { return false };
    let mut applied = false;

    if let Ok(ec) = src.cast::<IMFGetService>().and_then(|gs| unsafe { gs.GetService::<IMFExtendedCameraController>(&GUID::zeroed()) }) {
        if caps.any_blur() {
            if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_BACKGROUNDSEGMENTATION.0 as u32) } {
                if unsafe { c.SetFlags(blur_to_flags(desired.blur)).and_then(|()| c.CommitSettings()) }.is_ok() {
                    applied = true;
                }
            }
        }
        if caps.eye_contact {
            if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_EYEGAZECORRECTION.0 as u32) } {
                if unsafe { c.SetFlags(eye_to_flags(desired.eye_contact)).and_then(|()| c.CommitSettings()) }.is_ok() {
                    applied = true;
                }
            }
        }
        if caps.auto_framing {
            if let Ok(c) = unsafe { ec.GetExtendedCameraControl(KSCAMERA_EXTENDEDPROP_FILTERSCOPE, KSPROPERTY_CAMERACONTROL_EXTENDED_DIGITALWINDOW.0 as u32) } {
                let flags = if desired.auto_framing { KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_AUTOFACEFRAMING } else { KSCAMERA_EXTENDEDPROP_DIGITALWINDOW_MANUAL };
                if unsafe { c.SetFlags(flags).and_then(|()| c.CommitSettings()) }.is_ok() {
                    applied = true;
                }
            }
        }
    }

    if let Ok(ks) = src.cast::<IKsControl>() {
        if caps.portrait_light && ks_set_studio(&ks, KSPROPERTY_WINDOWSSTUDIO_STAGELIGHT, if desired.portrait_light { STAGELIGHT_ON } else { 0 }) {
            applied = true;
        }
        if caps.any_creative() && ks_set_studio(&ks, KSPROPERTY_WINDOWSSTUDIO_CREATIVEFILTER, creative_to_flags(desired.creative_filter)) {
            applied = true;
        }
    }

    let _ = unsafe { src.Shutdown() };
    if let Ok(attrs) = act.cast::<IMFAttributes>() {
        try_save_defaults(&attrs, caps, desired);
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_flags_roundtrip() {
        for b in [Blur::Off, Blur::Standard, Blur::Portrait] {
            assert_eq!(flags_to_blur(blur_to_flags(b)), b);
        }
    }

    #[test]
    fn eye_contact_flags_roundtrip() {
        for e in [EyeContact::Off, EyeContact::Standard, EyeContact::Teleprompter] {
            assert_eq!(flags_to_eye(eye_to_flags(e)), e);
        }
    }

    #[test]
    fn creative_filter_flags_roundtrip() {
        for f in [CreativeFilter::Off, CreativeFilter::Illustrated, CreativeFilter::Animated, CreativeFilter::Watercolor] {
            assert_eq!(flags_to_creative(creative_to_flags(f)), f);
        }
    }

    #[test]
    fn master_toggle_saves_and_restores_preset() {
        let mut st = State {
            supported: true,
            caps: Caps { standard_blur: true, portrait_blur: true, eye_contact: true, auto_framing: true, ..Default::default() },
            desired: Desired { blur: Blur::Portrait, eye_contact: EyeContact::Standard, auto_framing: true, ..Default::default() },
            ..Default::default()
        };
        assert_eq!(st.desired.active_count(), 3);
        assert!(st.toggle_master());
        assert!(!st.any_active());
        assert!(st.toggle_master());
        assert_eq!(st.desired.blur, Blur::Portrait);
        assert_eq!(st.desired.eye_contact, EyeContact::Standard);
        assert!(st.desired.auto_framing);
    }
}
