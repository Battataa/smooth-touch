//! What a graphics card says about itself: its memory by Windows, and the rest by the library its own driver brings.
//! Only reads, and only while somebody looks at it, because asking can wake a card that sleeps.
use std::ffi::{c_char, c_int, c_void};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Com::CoTaskMemAlloc;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Performance::*;

/// `None` for what the driver does not tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    /// Bytes.
    pub used: u64,
    pub total: u64,
    /// Degrees Celsius.
    pub heat: Option<u32>,
    pub hottest: Option<u32>,
    pub memory_heat: Option<u32>,
    /// MHz.
    pub clock: Option<u32>,
    pub memory_clock: Option<u32>,
    /// Watts, and how many it may take.
    pub power: Option<u32>,
    pub power_limit: Option<u32>,
    /// Turns a minute, and percent.
    pub fan: Option<u32>,
    pub fan_part: Option<u32>,
    /// Millivolts.
    pub volts: Option<u32>,
}

const AMD: u32 = 0x1002;
const NVIDIA: u32 = 0x10DE;

pub struct Reader {
    name: String,
    total: u64,
    memory: Option<Memory>,
    driver: Driver,
}
enum Driver {
    Amd(Adl),
    Nvidia(Nvml),
    Silent,
}
impl Reader {
    /// The card with the most memory: in a laptop with two, that is the strong one.
    pub fn new() -> Option<Reader> {
        let d = unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let all = (0..).map_while(|n| f.EnumAdapters1(n).ok()).filter_map(|a| a.GetDesc1().ok());
            all.filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?
        };
        let name = String::from_utf16_lossy(&d.Description).trim_end_matches('\0').trim().to_string();
        let driver = match d.VendorId {
            AMD => Adl::new(&name).map(Driver::Amd),
            NVIDIA => Nvml::new(&name).map(Driver::Nvidia),
            _ => None,
        };
        let memory = Memory::new(d.AdapterLuid);
        Some(Reader { name, total: d.DedicatedVideoMemory as u64, memory, driver: driver.unwrap_or(Driver::Silent) })
    }
    pub fn read(&mut self) -> Card {
        let mut c = Card { name: self.name.clone(), total: self.total, used: self.memory.as_mut().and_then(Memory::look).unwrap_or(0), ..Default::default() };
        match &self.driver {
            Driver::Amd(d) => d.read(&mut c),
            Driver::Nvidia(d) => d.read(&mut c),
            Driver::Silent => {}
        }
        c
    }
}

/// How much memory of the card is taken by everything together, as Task Manager tells it.
struct Memory {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    /// How the names of what belongs to the card begin.
    of: String,
    buf: Vec<u64>,
}
impl Memory {
    fn new(luid: LUID) -> Option<Memory> {
        let of = format!("luid_0x{:08x}_0x{:08x}_", luid.HighPart, luid.LowPart);
        let mut m = Memory { query: Default::default(), counter: Default::default(), of, buf: vec![] };
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut m.query) != 0 {
                return None;
            }
            (PdhAddEnglishCounterW(m.query, w!(r"\GPU Adapter Memory(*)\Dedicated Usage"), 0, &mut m.counter) == 0).then_some(m)
        }
    }
    fn look(&mut self) -> Option<u64> {
        let (mut size, mut n) = (0u32, 0u32);
        unsafe {
            if PdhCollectQueryData(self.query) != 0 || PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_LARGE, &mut size, &mut n, None) != PDH_MORE_DATA {
                return None;
            }
            self.buf.resize(size as usize / 8 + 1, 0);
            let items = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_LARGE, &mut size, &mut n, Some(items)) != 0 {
                return None;
            }
            let all = std::slice::from_raw_parts(items, n as usize).iter().filter(|i| i.FmtValue.CStatus <= 1);
            let own = all.filter(|i| i.szName.to_string().is_ok_and(|s| s.to_lowercase().starts_with(&self.of)));
            Some(own.map(|i| i.FmtValue.Anonymous.largeValue.max(0) as u64).sum())
        }
    }
}
impl Drop for Memory {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

/// A library that a driver has put into the folder of Windows; from nowhere else.
struct Library(HMODULE);
impl Library {
    fn new(name: PCWSTR) -> Option<Library> {
        unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok().map(Library)
    }
    /// `F` has to be what the function really is.
    unsafe fn get<F: Copy>(&self, name: PCSTR) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<FARPROC>()) };
        unsafe { GetProcAddress(self.0, name).map(|f| std::mem::transmute_copy(&f)) }
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.0);
        }
    }
}

// AMD: the names and numbers are those of `adl_defines.h` and `adl_structures.h`.
const SENSORS: usize = 256;
#[repr(C)]
struct Sensors {
    size: c_int,
    /// Whether it is there, and its value.
    all: [[c_int; 2]; SENSORS],
}
#[repr(C)]
struct AdapterInfo {
    size: c_int,
    index: c_int,
    udid: [c_char; 256],
    bus: c_int,
    device: c_int,
    function: c_int,
    vendor: c_int,
    name: [c_char; 256],
    display: [c_char; 256],
    present: c_int,
    exist: c_int,
    driver: [c_char; 256],
    driver_ext: [c_char; 256],
    pnp: [c_char; 256],
    os_index: c_int,
}
type AdlQuery = unsafe extern "C" fn(*mut c_void, c_int, *mut Sensors) -> c_int;
type AdlDestroy = unsafe extern "C" fn(*mut c_void) -> c_int;
struct Adl {
    context: *mut c_void,
    adapter: c_int,
    query: AdlQuery,
    destroy: AdlDestroy,
    // Last, so that it goes after all that came from it.
    _lib: Library,
}
unsafe extern "system" fn give(size: c_int) -> *mut c_void {
    unsafe { CoTaskMemAlloc(size.max(0) as usize) }
}
impl Adl {
    fn new(name: &str) -> Option<Adl> {
        type Create = unsafe extern "C" fn(unsafe extern "system" fn(c_int) -> *mut c_void, c_int, *mut *mut c_void) -> c_int;
        type Count = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
        type Info = unsafe extern "C" fn(*mut c_void, *mut AdapterInfo, c_int) -> c_int;
        let lib = Library::new(w!("atiadlxx.dll"))?;
        unsafe {
            let create: Create = lib.get(s!("ADL2_Main_Control_Create"))?;
            let count: Count = lib.get(s!("ADL2_Adapter_NumberOfAdapters_Get"))?;
            let info: Info = lib.get(s!("ADL2_Adapter_AdapterInfo_Get"))?;
            let query: AdlQuery = lib.get(s!("ADL2_New_QueryPMLogData_Get"))?;
            let destroy: AdlDestroy = lib.get(s!("ADL2_Main_Control_Destroy"))?;
            let mut context = std::ptr::null_mut();
            if create(give, 1, &mut context) != 0 {
                return None;
            }
            let mut a = Adl { context, adapter: -1, query, destroy, _lib: lib };
            let mut n = 0;
            if count(context, &mut n) != 0 || !(1..=1024).contains(&n) {
                return None;
            }
            let mut all: Vec<AdapterInfo> = (0..n).map(|_| std::mem::zeroed()).collect();
            if info(context, all.as_mut_ptr(), size_of::<AdapterInfo>() as c_int * n) != 0 {
                return None;
            }
            // Every output of a card is an adapter here, and any of them speaks for it.
            let here: Vec<_> = all.iter().filter(|i| i.present != 0).collect();
            let named = here.iter().find(|i| text(&i.name) == name);
            a.adapter = named.or(here.first())?.index;
            a.sensors()?;
            Some(a)
        }
    }
    fn sensors(&self) -> Option<Box<Sensors>> {
        let mut s = Box::new(Sensors { size: size_of::<Sensors>() as c_int, all: [[0; 2]; SENSORS] });
        (unsafe { (self.query)(self.context, self.adapter, &mut *s) } == 0).then_some(s)
    }
    fn read(&self, c: &mut Card) {
        let Some(s) = self.sensors() else { return };
        let of = |n: usize| (s.all[n][0] != 0).then_some(s.all[n][1]).and_then(|v| u32::try_from(v).ok());
        // Nothing real has none of these.
        let some = |n| of(n).filter(|v| *v > 0);
        (c.clock, c.memory_clock) = (some(1), some(2));
        (c.heat, c.memory_heat, c.hottest) = (some(8), some(9), some(27));
        // A fan that stands still is worth knowing.
        (c.fan, c.fan_part) = (of(14), of(15));
        c.volts = some(21);
        // All of the card if it can tell, or else its chip.
        c.power = some(73).or(some(23));
    }
}
impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.context);
        }
    }
}
fn text(s: &[c_char]) -> String {
    let b: Vec<u8> = s.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&b).trim().to_string()
}

// NVIDIA: as in `nvml.h`. Everything returns 0 when it went well.
type Device = *mut c_void;
type NvOne = unsafe extern "C" fn(Device, *mut u32) -> c_int;
type NvOf = unsafe extern "C" fn(Device, c_int, *mut u32) -> c_int;
struct Nvml {
    device: Device,
    heat: Option<NvOf>,
    clock: Option<NvOf>,
    power: Option<NvOne>,
    limit: Option<NvOne>,
    fan: Option<NvOne>,
    shutdown: unsafe extern "C" fn() -> c_int,
    _lib: Library,
}
impl Nvml {
    fn new(name: &str) -> Option<Nvml> {
        let lib = Library::new(w!("nvml.dll"))?;
        unsafe {
            let init: unsafe extern "C" fn() -> c_int = lib.get(s!("nvmlInit_v2"))?;
            let shutdown = lib.get(s!("nvmlShutdown"))?;
            let count: unsafe extern "C" fn(*mut u32) -> c_int = lib.get(s!("nvmlDeviceGetCount_v2"))?;
            let handle: unsafe extern "C" fn(u32, *mut Device) -> c_int = lib.get(s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let called: unsafe extern "C" fn(Device, *mut c_char, u32) -> c_int = lib.get(s!("nvmlDeviceGetName"))?;
            if init() != 0 {
                return None;
            }
            let mut v = Nvml {
                device: std::ptr::null_mut(),
                heat: lib.get(s!("nvmlDeviceGetTemperature")),
                clock: lib.get(s!("nvmlDeviceGetClockInfo")),
                power: lib.get(s!("nvmlDeviceGetPowerUsage")),
                limit: lib.get(s!("nvmlDeviceGetEnforcedPowerLimit")),
                fan: lib.get(s!("nvmlDeviceGetFanSpeed")),
                shutdown,
                _lib: lib,
            };
            let mut n = 0;
            if count(&mut n) != 0 {
                return None;
            }
            let mut all = vec![];
            for i in 0..n.min(64) {
                let (mut d, mut s) = (std::ptr::null_mut(), [0; 96]);
                if handle(i, &mut d) == 0 && called(d, s.as_mut_ptr(), s.len() as u32) == 0 {
                    all.push((d, text(&s)));
                }
            }
            v.device = all.iter().find(|x| x.1 == name).or(all.first())?.0;
            Some(v)
        }
    }
    fn read(&self, c: &mut Card) {
        let one = |f: Option<NvOne>| {
            let mut v = 0;
            f.filter(|f| unsafe { f(self.device, &mut v) } == 0).map(|_| v)
        };
        let of = |f: Option<NvOf>, what: c_int| {
            let mut v = 0;
            f.filter(|f| unsafe { f(self.device, what, &mut v) } == 0).map(|_| v)
        };
        c.heat = of(self.heat, 0);
        (c.clock, c.memory_clock) = (of(self.clock, 0), of(self.clock, 2));
        // It counts in thousandths.
        (c.power, c.power_limit) = (one(self.power).map(|v| (v + 500) / 1000), one(self.limit).map(|v| (v + 500) / 1000));
        c.fan_part = one(self.fan);
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shapes_are_those_of_the_drivers() {
        assert_eq!(size_of::<Sensors>(), 4 + 256 * 8);
        assert_eq!(size_of::<AdapterInfo>(), 9 * 4 + 6 * 256);
        assert_eq!(text(&[b'A' as c_char, b'b' as c_char, b' ' as c_char, 0, 7]), "Ab");
    }
    #[test]
    fn reading_does_no_harm_whatever_card_there_is() {
        for _ in 0..2 {
            if let Some(mut r) = Reader::new() {
                let c = r.read();
                assert!(!c.name.is_empty() && c.heat.is_none_or(|h| h < 150), "{c:?}");
            }
        }
    }
}
