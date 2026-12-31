//! NordVPN status, country catalog (with coordinates), and one-click connect/disconnect on Windows.
use crate::sqlite::Db;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Debug, PartialEq)]
pub struct Country {
    pub code: String,
    pub name: String,
    pub lat: f32,
    pub lon: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nord {
    pub installed: bool,
    pub state: State,
    pub country: String,
    pub code: String,
    pub city: String,
    pub server: String,
    pub ip: String,
    pub protocol: String,
    pub lat: f32,
    pub lon: f32,
    pub recent: Vec<Country>,
}

#[derive(Clone, Debug)]
struct EndpointMeta {
    code: String,
    country: String,
    city: String,
    server: String,
    lat: f32,
    lon: f32,
}

struct Catalog {
    countries: Vec<Country>,
    by_ip: HashMap<String, EndpointMeta>,
}

const FALLBACK_COUNTRIES: &[(&str, &str, f32, f32)] = &[
    ("AU", "Australia", -33.87, 151.21),
    ("AT", "Austria", 48.21, 16.37),
    ("BE", "Belgium", 50.85, 4.35),
    ("BR", "Brazil", -23.55, -46.63),
    ("CA", "Canada", 43.65, -79.38),
    ("DK", "Denmark", 55.68, 12.57),
    ("FI", "Finland", 60.17, 24.94),
    ("FR", "France", 48.86, 2.35),
    ("DE", "Germany", 50.11, 8.68),
    ("IE", "Ireland", 53.35, -6.26),
    ("IT", "Italy", 45.46, 9.19),
    ("JP", "Japan", 35.68, 139.69),
    ("LU", "Luxembourg", 49.61, 6.13),
    ("MX", "Mexico", 19.43, -99.13),
    ("NL", "Netherlands", 52.37, 4.90),
    ("NO", "Norway", 59.91, 10.75),
    ("PL", "Poland", 52.23, 21.01),
    ("PT", "Portugal", 38.72, -9.14),
    ("SG", "Singapore", 1.35, 103.82),
    ("KR", "South Korea", 37.57, 126.98),
    ("ES", "Spain", 40.42, -3.70),
    ("SE", "Sweden", 59.33, 18.07),
    ("CH", "Switzerland", 47.37, 8.54),
    ("GB", "United Kingdom", 51.51, -0.13),
    ("US", "United States", 40.71, -74.01),
];

pub const POPULAR_CODES: &[&str] = &["FR", "CH", "US", "GB", "JP", "DE", "NL", "CA"];

/// Converts an ISO-3166 alpha-2 code (e.g. `"FR"`) to a regional-indicator flag emoji (`"🇫🇷"`).
pub fn flag(code: &str) -> String {
    let b = code.as_bytes();
    if b.len() != 2 || !b[0].is_ascii_alphabetic() || !b[1].is_ascii_alphabetic() {
        return String::new();
    }
    let a = char::from_u32(0x1F1E6 + (b[0].to_ascii_uppercase() - b'A') as u32);
    let c = char::from_u32(0x1F1E6 + (b[1].to_ascii_uppercase() - b'A') as u32);
    match (a, c) {
        (Some(x), Some(y)) => [x, y].into_iter().collect(),
        _ => String::new(),
    }
}

pub fn exe_path() -> Option<PathBuf> {
    for dir in [std::env::var_os("ProgramFiles"), std::env::var_os("ProgramFiles(x86)")].into_iter().flatten() {
        let p = PathBuf::from(dir).join("NordVPN").join("NordVPN.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn installed() -> bool {
    exe_path().is_some()
}

fn program_data() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
}

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

fn parse_servers_v2(raw: &str) -> Option<Catalog> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let mut loc_map: HashMap<i64, (String, String, String, f32, f32)> = HashMap::new();
    let mut by_name: BTreeMap<String, (String, f32, f32)> = BTreeMap::new();
    if let Some(locs) = v.get("Locations").and_then(Value::as_array) {
        for loc in locs {
            let Some(id) = loc.get("Id").and_then(Value::as_i64) else { continue };
            let Some(c) = loc.get("Country") else { continue };
            let Some(name) = c.get("Name").and_then(Value::as_str).filter(|s| !s.is_empty()) else { continue };
            let code = c.get("Code").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
            let city = c.get("city").and_then(|x| x.get("name")).and_then(Value::as_str).unwrap_or("").to_string();
            let lat = loc.get("latitude").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let lon = loc.get("longitude").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            by_name.entry(name.to_string()).or_insert_with(|| (code.clone(), lat, lon));
            loc_map.insert(id, (code, name.to_string(), city, lat, lon));
        }
    }
    let mut by_ip = HashMap::new();
    if let Some(servers) = v.get("Servers").and_then(Value::as_array) {
        for s in servers {
            let Some(ip) = s.get("Station").and_then(Value::as_str).filter(|x| !x.is_empty()) else { continue };
            let server = s.get("Name").and_then(Value::as_str).unwrap_or("").to_string();
            let loc = s.get("location_ids").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_i64).and_then(|id| loc_map.get(&id));
            if let Some((code, country, city, lat, lon)) = loc {
                by_ip.insert(ip.to_string(), EndpointMeta { code: code.clone(), country: country.clone(), city: city.clone(), server, lat: *lat, lon: *lon });
            }
        }
    }
    if by_name.is_empty() {
        return None;
    }
    let countries = by_name.into_iter().map(|(name, (code, lat, lon))| Country { code, name, lat, lon }).collect();
    Some(Catalog { countries, by_ip })
}

fn catalog() -> &'static Catalog {
    static CACHE: OnceLock<Catalog> = OnceLock::new();
    CACHE.get_or_init(|| {
        let p = local_app_data().join("NordVPN").join("servers_v2.json");
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Some(cat) = parse_servers_v2(&raw) {
                return cat;
            }
        }
        Catalog { countries: FALLBACK_COUNTRIES.iter().map(|&(c, n, lat, lon)| Country { code: c.into(), name: n.into(), lat, lon }).collect(), by_ip: HashMap::new() }
    })
}

pub fn countries() -> &'static [Country] {
    &catalog().countries
}

pub fn find_country(name: &str) -> Option<&'static Country> {
    countries().iter().find(|c| c.name.eq_ignore_ascii_case(name))
}

pub fn country_code(name: &str) -> String {
    find_country(name).map_or_else(String::new, |c| c.code.clone())
}

/// Checks whether a NordVPN tunnel adapter (`NordLynx` or `OpenVPN`) is currently connected.
fn adapter_up() -> Option<&'static str> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let mut found = None;
        for row in rows {
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            let alias = crate::util::text(&row.Alias);
            let desc = crate::util::text(&row.Description);
            let a = alias.to_ascii_lowercase();
            let d = desc.to_ascii_lowercase();
            if a.contains("nordlynx") || d.contains("nordlynx") {
                found = Some("NordLynx");
                break;
            }
            if a.contains("nordvpn") || d.contains("nordvpn") {
                found = Some("OpenVPN");
                break;
            }
        }
        FreeMibTable(table as _);
        found
    }
}

fn parse_telio_tail(text: &str) -> Option<(String, String)> {
    const MARK: &str = "Telio event raised: ";
    for line in text.lines().rev() {
        let Some(idx) = line.find(MARK) else { continue };
        let json = line[idx + MARK.len()..].trim();
        let Ok(v) = serde_json::from_str::<Value>(json) else { continue };
        if v.get("IsVpn").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let state = v.get("State").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        let ep = v.get("Endpoint").and_then(Value::as_str).unwrap_or("");
        let ip = ep.split(':').next().unwrap_or("").to_string();
        if !state.is_empty() {
            return Some((state, ip));
        }
    }
    None
}

fn read_newest_connection_log() -> Option<(String, String, bool)> {
    let dir = program_data().join("NordVPN").join("logs");
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(&dir).ok()?.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !s.starts_with("service-connection-") || !s.ends_with(".log") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() == 0 {
            continue;
        }
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if best.as_ref().is_none_or(|(t, _)| mtime > *t) {
            best = Some((mtime, entry.path()));
        }
    }
    let (mtime, path) = best?;
    let recent = SystemTime::now().duration_since(mtime).is_ok_and(|d| d < Duration::from_secs(45));
    let mut f = File::open(&path).ok()?;
    let len = f.metadata().ok()?.len();
    const TAIL: u64 = 48 * 1024;
    if len > TAIL {
        let _ = f.seek(SeekFrom::End(-(TAIL as i64)));
    }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let (state, ip) = parse_telio_tail(&text)?;
    Some((state, ip, recent))
}

fn read_heartbeat() -> (Option<(String, String, String)>, Vec<Country>) {
    let path = program_data().join("NordVPN").join("connections").join("vpn_state_heartbeat.db");
    let Some(db) = Db::open(&path) else { return (None, vec![]) };
    let last_connected = db
        .rows(c"SELECT CountryCode, CountryName, CityName FROM VpnStateHeartbeatHistory WHERE CountryName IS NOT NULL AND CountryName != '' ORDER BY Id DESC LIMIT 1", 0)
        .and_then(|mut r| r.pop())
        .filter(|cols| cols.len() >= 3)
        .map(|cols| (cols[0].to_ascii_uppercase(), cols[1].clone(), cols[2].clone()));
    let recent = db
        .rows(c"SELECT CountryCode, CountryName, MAX(Id) AS m FROM VpnStateHeartbeatHistory WHERE CountryName IS NOT NULL AND CountryName != '' GROUP BY CountryName ORDER BY m DESC LIMIT 6", 0)
        .unwrap_or_default()
        .into_iter()
        .filter(|cols| cols.len() >= 2 && !cols[1].is_empty())
        .map(|cols| {
            let (lat, lon) = find_country(&cols[1]).map_or((0.0, 0.0), |c| (c.lat, c.lon));
            Country { code: cols[0].to_ascii_uppercase(), name: cols[1].clone(), lat, lon }
        })
        .collect();
    (last_connected, recent)
}

/// Reads the live NordVPN connection state, endpoint IP, coordinates, and recent countries.
pub fn read() -> Nord {
    let installed = installed();
    if !installed {
        return Nord::default();
    }
    let proto = adapter_up();
    let log = read_newest_connection_log();
    let (hb_last, recent) = read_heartbeat();

    let mut out = Nord { installed: true, recent, ..Default::default() };

    let fill_from_ip = |out: &mut Nord, ip: &str| {
        if let Some(meta) = catalog().by_ip.get(ip) {
            out.code = meta.code.clone();
            out.country = meta.country.clone();
            out.city = meta.city.clone();
            out.server = meta.server.clone();
            out.ip = ip.to_string();
            out.lat = meta.lat;
            out.lon = meta.lon;
            true
        } else {
            false
        }
    };

    if let Some(p) = proto {
        out.state = State::Connected;
        out.protocol = p.into();
        let filled = log.as_ref().is_some_and(|(_, ip, _)| fill_from_ip(&mut out, ip));
        if !filled {
            if let Some((code, country, city)) = hb_last {
                if let Some(c) = find_country(&country) {
                    (out.lat, out.lon) = (c.lat, c.lon);
                }
                out.code = code;
                out.country = country;
                out.city = city;
            }
        }
    } else if let Some((state, ip, recent_log)) = log {
        if state == "connecting" && recent_log {
            out.state = State::Connecting;
            let _ = fill_from_ip(&mut out, &ip);
        }
    }
    out
}

fn spawn_cli(args: &[&str]) -> bool {
    let Some(exe) = exe_path() else { return false };
    let dir = exe.parent().unwrap_or_else(|| Path::new(r"C:\Program Files\NordVPN"));
    Command::new(&exe).args(args).current_dir(dir).creation_flags(CREATE_NO_WINDOW.0).spawn().is_ok()
}

pub fn connect_quick() -> bool {
    spawn_cli(&["-c"])
}

pub fn connect_country(country: &str) -> bool {
    if country.trim().is_empty() {
        return connect_quick();
    }
    spawn_cli(&["-c", "-g", country])
}

pub fn disconnect() -> bool {
    spawn_cli(&["-d"])
}

pub fn open_app() -> bool {
    spawn_cli(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_converts_iso_codes() {
        assert_eq!(flag("FR"), "🇫🇷");
        assert_eq!(flag("ch"), "🇨🇭");
        assert_eq!(flag("US"), "🇺🇸");
        assert_eq!(flag(""), "");
        assert_eq!(flag("12"), "");
    }

    #[test]
    fn parses_telio_event_and_strips_port() {
        let log = r#"[22:06:30.817] [INF] [78] [TelioCallbacks] Telio event raised: {"State":"connecting","IsExit":true,"IsVpn":true,"Endpoint":"187.15.173.71:51820"}
[22:06:35.940] [INF] [78] [TelioCallbacks] Telio event raised: {"State":"connected","IsExit":true,"IsVpn":true,"Endpoint":"187.15.173.71:51820"}"#;
        assert_eq!(parse_telio_tail(log), Some(("connected".into(), "187.15.173.71".into())));
    }

    #[test]
    fn parses_servers_v2_locations_and_ips() {
        let sample = r#"{"Servers":[{"Name":"Switzerland #101","Station":"187.15.173.71","location_ids":[12]}],"Locations":[{"Id":12,"latitude":47.37,"longitude":8.54,"Country":{"Name":"Switzerland","Code":"CH","city":{"name":"Zurich"}}}]}"#;
        let cat = parse_servers_v2(sample).unwrap();
        assert_eq!(cat.countries, vec![Country { code: "CH".into(), name: "Switzerland".into(), lat: 47.37, lon: 8.54 }]);
        let m = cat.by_ip.get("187.15.173.71").unwrap();
        assert_eq!((m.code.as_str(), m.country.as_str(), m.city.as_str(), m.server.as_str()), ("CH", "Switzerland", "Zurich", "Switzerland #101"));
    }
}
