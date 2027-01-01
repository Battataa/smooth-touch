//! Zero-storage, zero-network multi-password-manager bridge & local CSPRNG generator.
//! Delegates vault decryption and authentication exclusively to official local CLIs
//! (`pass-cli` for Proton Pass, `np` for NordPass, `dcli` for Dashlane, `op` for 1Password,
//! `bw` for Bitwarden, `keepassxc-cli` for KeePassXC). Smooth never persists secrets on disk,
//! never caches passwords in memory, wipes secret buffers immediately after private clipboard
//! handoff, and excludes copied secrets from Windows Clipboard History (`Win+V`) & Cloud Sync.
use crate::clipboard;
use serde_json::Value;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{compiler_fence, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Manager {
    #[default]
    None,
    ProtonPass,
    NordPass,
    Dashlane,
    OnePassword,
    Bitwarden,
    KeePassXc,
}

impl Manager {
    pub fn label(self) -> &'static str {
        match self {
            Manager::None => "Passwords",
            Manager::ProtonPass => "Proton Pass",
            Manager::NordPass => "NordPass",
            Manager::Dashlane => "Dashlane",
            Manager::OnePassword => "1Password",
            Manager::Bitwarden => "Bitwarden",
            Manager::KeePassXc => "KeePassXC",
        }
    }

    pub fn cli_name(self) -> &'static str {
        match self {
            Manager::None => "",
            Manager::ProtonPass => "pass-cli",
            Manager::NordPass => "np",
            Manager::Dashlane => "dcli",
            Manager::OnePassword => "op",
            Manager::Bitwarden => "bw",
            Manager::KeePassXc => "keepassxc-cli",
        }
    }

    pub fn login_hint(self) -> &'static str {
        match self {
            Manager::ProtonPass => "pass-cli login",
            Manager::NordPass => "np signin && np unlock",
            Manager::Dashlane => "dcli devices register",
            Manager::OnePassword => "op signin",
            Manager::Bitwarden => "bw login && bw unlock",
            Manager::KeePassXc => "keepassxc-cli",
            Manager::None => "pass-cli login",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VaultStatus {
    /// No supported CLI binary found (local generator + desktop launcher still available).
    #[default]
    NoCli,
    /// Official CLI found, but user needs to sign in / unlock in their own terminal.
    Locked,
    /// Official CLI authenticated and ready for on-demand secret copy.
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    Username,
    Password,
    Totp,
}

/// Non-sensitive item metadata kept in volatile RAM only while the panel is open.
/// Passwords and TOTP seeds are intentionally NEVER stored in this struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub vault_id: String,
    pub vault_name: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub kind: String,
    pub has_totp: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub manager: Manager,
    pub managers: Vec<Manager>,
    pub status: VaultStatus,
    pub account: String,
    pub items: Vec<Item>,
    pub error: String,
}

/// Physically zeroes a secret string buffer in RAM before drop.
pub fn wipe_string(s: &mut String) {
    // SAFETY: writing zero bytes over the owned UTF-8 buffer preserves valid UTF-8 (all NULs)
    // and `write_volatile` + compiler fence prevents dead-store elimination.
    unsafe {
        let bytes = s.as_bytes_mut();
        for b in bytes.iter_mut() {
            std::ptr::write_volatile(b, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
    s.clear();
}

// ---------------------------------------------------------------------------
// Local CSPRNG Password & Passphrase Generator (Windows CNG BCryptGenRandom)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenOpts {
    pub passphrase: bool,
    pub length: usize,
    pub words: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for GenOpts {
    fn default() -> Self {
        Self { passphrase: false, length: 20, words: 4, upper: true, lower: true, digits: true, symbols: true }
    }
}

fn fill_random(buf: &mut [u8]) -> bool {
    unsafe { BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_ok() }
}

/// Unbiased uniform random integer in `0..bound` using rejection sampling over CNG bytes.
fn rand_below(bound: usize) -> usize {
    if bound <= 1 {
        return 0;
    }
    let limit = (u32::MAX as usize / bound) * bound;
    let mut raw = [0u8; 4];
    loop {
        if !fill_random(&mut raw) {
            return 0;
        }
        let v = u32::from_le_bytes(raw) as usize;
        if v < limit {
            return v % bound;
        }
    }
}

const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
const DIGITS: &[u8] = b"23456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{}?";

const WORDS: &[&str] = &[
    "alpine", "amber", "anchor", "apollo", "arctic", "arrow", "atlas", "aurora", "autumn", "bamboo", "beacon", "berry", "bison", "bloom", "breeze", "bridge", "bronze", "canyon", "carbon", "cedar",
    "chrono", "citrus", "cliff", "cloud", "cobalt", "comet", "copper", "coral", "cosmos", "crater", "crimson", "crystal", "cypress", "dawn", "delta", "desert", "diamond", "dolphin", "dragon",
    "drift", "dusk", "eagle", "echo", "eclipse", "ember", "emerald", "equinox", "falcon", "fern", "fjord", "flame", "flint", "forest", "fossil", "frost", "galaxy", "garnet", "geyser", "glacier",
    "granite", "harbor", "harvest", "hawk", "hazel", "helium", "horizon", "indigo", "island", "ivory", "jade", "jaguar", "jasmine", "jasper", "juniper", "kayak", "kelp", "kestrel", "kindle",
    "lagoon", "lantern", "laurel", "lava", "lemon", "lichen", "lilac", "linden", "lotus", "lunar", "lynx", "magnet", "maple", "marble", "meadow", "mercury", "meteor", "mineral", "mirage", "mist",
    "monarch", "monsoon", "mosaic", "moss", "nebula", "nectar", "neon", "nickel", "nimbus", "nomad", "north", "nova", "oak", "oasis", "obsidian", "ocean", "ochre", "olive", "onyx", "opal", "orbit",
    "orchid", "orion", "osprey", "otter", "oxide", "ozone", "pacific", "palm", "panther", "papaya", "pebble", "pelican", "pepper", "petal", "phoenix", "photon", "pine", "pixel", "planet", "plasma",
    "plume", "polar", "pollen", "poplar", "prism", "pulsar", "puma", "quartz", "quasar", "quiver", "radiant", "rain", "rapids", "raven", "reef", "ridge", "ripple", "river", "robin", "rocket", "ruby",
    "saffron", "sage", "salmon", "sand", "sapphire", "saturn", "scarlet", "sequoia", "shadow", "shell", "sierra", "signal", "silica", "silver", "slate", "solar", "solstice", "spark", "spruce",
    "star", "steel", "stone", "storm", "stream", "summit", "sun", "surf", "swift", "sylvan", "tango", "tempo", "terra", "thistle", "thunder", "thyme", "tiger", "timber", "titan", "topaz", "torch",
    "torrent", "trail", "trident", "tropic", "tulip", "tundra", "turbine", "umbra", "valley", "vapor", "velvet", "verbena", "vertex", "violet", "vortex", "walnut", "wave", "willow", "wind", "winter",
    "wolf", "zenith", "zephyr", "zinc", "zircon",
];

pub fn generate(opts: GenOpts) -> String {
    if opts.passphrase {
        let count = opts.words.clamp(3, 8);
        let mut parts: Vec<String> = (0..count).map(|_| WORDS[rand_below(WORDS.len())].to_string()).collect();
        if opts.upper {
            if let Some(first) = parts.first_mut() {
                if let Some(ch) = first.get_mut(0..1) {
                    ch.make_ascii_uppercase();
                }
            }
        }
        let mut out = parts.join("-");
        if opts.digits {
            out.push_str(&format!("-{}", 10 + rand_below(90)));
        }
        return out;
    }

    let len = opts.length.clamp(8, 48);
    let mut groups: Vec<&[u8]> = Vec::new();
    if opts.upper {
        groups.push(UPPER);
    }
    if opts.lower {
        groups.push(LOWER);
    }
    if opts.digits {
        groups.push(DIGITS);
    }
    if opts.symbols {
        groups.push(SYMBOLS);
    }
    if groups.is_empty() {
        groups.push(LOWER);
        groups.push(DIGITS);
    }

    let pool: Vec<u8> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let mut chars: Vec<u8> = Vec::with_capacity(len);
    for g in &groups {
        if chars.len() < len {
            chars.push(g[rand_below(g.len())]);
        }
    }
    while chars.len() < len {
        chars.push(pool[rand_below(pool.len())]);
    }
    // Fisher-Yates shuffle with unbiased CNG randomness.
    for i in (1..chars.len()).rev() {
        let j = rand_below(i + 1);
        chars.swap(i, j);
    }
    String::from_utf8(chars).unwrap_or_default()
}

pub fn entropy_bits(opts: GenOpts) -> f32 {
    if opts.passphrase {
        let count = opts.words.clamp(3, 8) as f32;
        let base = count * (WORDS.len() as f32).log2();
        if opts.digits {
            base + 90.0f32.log2()
        } else {
            base
        }
    } else {
        let mut pool = 0usize;
        if opts.upper {
            pool += UPPER.len();
        }
        if opts.lower {
            pool += LOWER.len();
        }
        if opts.digits {
            pool += DIGITS.len();
        }
        if opts.symbols {
            pool += SYMBOLS.len();
        }
        if pool == 0 {
            pool = LOWER.len() + DIGITS.len();
        }
        (opts.length.clamp(8, 48) as f32) * (pool as f32).log2()
    }
}

// ---------------------------------------------------------------------------
// CLI & Desktop binary discovery
// ---------------------------------------------------------------------------

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

fn user_profile() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

fn program_files() -> Vec<PathBuf> {
    [std::env::var_os("ProgramFiles"), std::env::var_os("ProgramFiles(x86)")].into_iter().flatten().map(PathBuf::from).collect()
}

fn find_in_path(exe: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let p = dir.join(exe);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn find_candidates(paths: &[PathBuf], path_name: &str) -> Option<PathBuf> {
    for p in paths {
        if p.is_file() {
            return Some(p.clone());
        }
    }
    find_in_path(path_name)
}

pub fn cli_path(m: Manager) -> Option<PathBuf> {
    let la = local_app_data();
    let up = user_profile();
    match m {
        Manager::ProtonPass => {
            find_candidates(&[la.join(r"Programs\ProtonPassCLI\pass-cli.exe"), up.join(r".local\bin\pass-cli.exe"), la.join(r"Microsoft\WinGet\Links\pass-cli.exe")], "pass-cli.exe")
        }
        Manager::NordPass => find_candidates(&[la.join(r"Programs\NordPass CLI\np.exe"), la.join(r"Microsoft\WinGet\Links\np.exe")], "np.exe"),
        Manager::Dashlane => {
            let mut c: Vec<PathBuf> = program_files().into_iter().map(|b| b.join(r"Dashlane CLI\dcli.exe")).collect();
            c.push(la.join(r"Microsoft\WinGet\Links\dcli.exe"));
            find_candidates(&c, "dcli.exe")
        }
        Manager::OnePassword => {
            let mut c: Vec<PathBuf> = program_files().into_iter().map(|b| b.join(r"1Password CLI\op.exe")).collect();
            c.push(la.join(r"Microsoft\WinGet\Links\op.exe"));
            find_candidates(&c, "op.exe")
        }
        Manager::Bitwarden => find_candidates(&[la.join(r"Microsoft\WinGet\Links\bw.exe")], "bw.exe"),
        Manager::KeePassXc => {
            let c: Vec<PathBuf> = program_files().into_iter().map(|b| b.join(r"KeePassXC\keepassxc-cli.exe")).collect();
            find_candidates(&c, "keepassxc-cli.exe")
        }
        Manager::None => None,
    }
}

pub fn gui_path(m: Manager) -> Option<PathBuf> {
    let la = local_app_data();
    match m {
        Manager::ProtonPass => [la.join(r"ProtonPass\Proton Pass.exe"), la.join(r"Programs\ProtonPass\Proton Pass.exe")].into_iter().find(|p| p.is_file()),
        Manager::NordPass => [la.join(r"Programs\NordPass\NordPass.exe")].into_iter().find(|p| p.is_file()),
        Manager::OnePassword => [la.join(r"1Password\app\8\1Password.exe")].into_iter().find(|p| p.is_file()),
        Manager::Bitwarden => [la.join(r"Programs\Bitwarden\Bitwarden.exe")].into_iter().find(|p| p.is_file()),
        Manager::KeePassXc => program_files().into_iter().map(|b| b.join(r"KeePassXC\KeePassXC.exe")).find(|p| p.is_file()),
        Manager::Dashlane | Manager::None => None,
    }
}

pub fn installed_managers() -> Vec<Manager> {
    let mut out = Vec::new();
    for m in [Manager::ProtonPass, Manager::NordPass, Manager::Dashlane, Manager::OnePassword, Manager::Bitwarden, Manager::KeePassXc] {
        if cli_path(m).is_some() || gui_path(m).is_some() {
            out.push(m);
        }
    }
    out
}

/// Sanitize CLI identifiers to prevent flag injection or control-character injection.
fn sanitize_arg(raw: &str) -> Option<&str> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('-') || s.chars().any(char::is_control) {
        return None;
    }
    Some(s)
}

fn run_cli_raw(exe: &Path, args: &[&str], timeout: Duration) -> Option<(bool, String, String)> {
    let dir = exe.parent().unwrap_or_else(|| Path::new(r"C:\"));
    let mut child = Command::new(exe).args(args).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;
    let t_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let t_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => break None,
        }
    };
    let out_bytes = t_out.join().unwrap_or_default();
    let err_bytes = t_err.join().unwrap_or_default();
    let st = status?;
    Some((st.success(), String::from_utf8_lossy(&out_bytes).into_owned(), String::from_utf8_lossy(&err_bytes).into_owned()))
}

// ---------------------------------------------------------------------------
// Proton Pass (`pass-cli`) JSON parsers
// ---------------------------------------------------------------------------

fn parse_proton_info(raw: &str) -> Option<String> {
    let v: Value = serde_json::from_str(raw).ok()?;
    for key in ["email", "user_email", "username", "user"] {
        if let Some(s) = v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    if let Some(u) = v.get("user").and_then(Value::as_object) {
        if let Some(s) = u.get("email").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    None
}

fn parse_proton_vaults(raw: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return vec![] };
    let arr = v.as_array().or_else(|| v.get("vaults").and_then(Value::as_array));
    let Some(arr) = arr else { return vec![] };
    arr.iter()
        .filter_map(|e| {
            let sid = e.get("share_id").or_else(|| e.get("shareId")).or_else(|| e.get("id")).and_then(Value::as_str)?.trim();
            let name = e.get("name").or_else(|| e.get("title")).and_then(Value::as_str).unwrap_or("Vault").trim();
            (!sid.is_empty()).then(|| (sid.to_string(), name.to_string()))
        })
        .collect()
}

fn parse_proton_items(raw: &str, vault_id: &str, vault_name: &str) -> Vec<Item> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return vec![] };
    let arr = v.as_array().or_else(|| v.get("items").and_then(Value::as_array));
    let Some(arr) = arr else { return vec![] };
    let mut out = Vec::new();
    for e in arr {
        let id = e.get("item_id").or_else(|| e.get("itemId")).or_else(|| e.get("id")).and_then(Value::as_str).unwrap_or("").trim();
        let share = e.get("share_id").or_else(|| e.get("shareId")).and_then(Value::as_str).unwrap_or(vault_id).trim();
        let content = e.get("content");
        let title = e.get("title").or_else(|| content.and_then(|c| c.get("title"))).and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let login = content.and_then(|c| c.get("content").and_then(|x| x.get("Login")).or_else(|| c.get("login")));
        let username = e
            .get("username")
            .or_else(|| e.get("email"))
            .or_else(|| login.and_then(|l| l.get("email").filter(|x| !x.as_str().unwrap_or("").is_empty()).or_else(|| l.get("username"))))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let url = e
            .get("url")
            .and_then(Value::as_str)
            .or_else(|| login.and_then(|l| l.get("urls").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str)))
            .unwrap_or("")
            .trim()
            .to_string();
        let kind = e.get("item_type").or_else(|| e.get("type")).and_then(Value::as_str).unwrap_or("login").to_ascii_lowercase();
        let has_totp = e.get("has_totp").and_then(Value::as_bool).unwrap_or(false) || login.and_then(|l| l.get("totp_uri")).and_then(Value::as_str).is_some_and(|s| !s.is_empty());
        out.push(Item { id: id.to_string(), vault_id: share.to_string(), vault_name: vault_name.to_string(), title: title.to_string(), username, url, kind, has_totp });
    }
    out
}

/// Extracts a password or username from `pass-cli item view --output json` without persisting it.
fn extract_proton_field(raw: &str, kind: SecretKind) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        let target_keys: &[&str] = match kind {
            SecretKind::Password => &["password", "passphrase", "secret"],
            SecretKind::Username => &["email", "username", "login"],
            SecretKind::Totp => &["totp", "code", "token", "otp"],
        };
        if let Some(found) = find_json_str(&v, target_keys) {
            return Some(found);
        }
        // For `pass-cli item totp --output json`, keys may be custom labels like `"TOTP 1": "119533"`.
        if kind == SecretKind::Totp {
            if let Some(obj) = v.as_object() {
                for val in obj.values() {
                    if let Some(s) = val.as_str().map(str::trim) {
                        if (6..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) {
                            return Some(s.to_string());
                        }
                    }
                }
            }
        }
        return None;
    }
    // Plain-text fallback when `--field` returns the raw value directly.
    let first = trimmed.lines().next().unwrap_or("").trim();
    (!first.is_empty()).then(|| first.to_string())
}

fn find_json_str(v: &Value, keys: &[&str]) -> Option<String> {
    match v {
        Value::Object(map) => {
            for &k in keys {
                if let Some(s) = map.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    return Some(s.to_string());
                }
            }
            for child in map.values() {
                if let Some(found) = find_json_str(child, keys) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|c| find_json_str(c, keys)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Generic JSON list parsers for 1Password (`op`), NordPass (`np`), Bitwarden (`bw`), Dashlane (`dcli`)
// ---------------------------------------------------------------------------

fn parse_op_items(raw: &str) -> Vec<Item> {
    let Ok(arr) = serde_json::from_str::<Vec<Value>>(raw) else { return vec![] };
    arr.into_iter()
        .filter_map(|e| {
            let id = e.get("id")?.as_str()?.trim().to_string();
            let title = e.get("title")?.as_str()?.trim().to_string();
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let vault_id = e.get("vault").and_then(|v| v.get("id")).and_then(Value::as_str).unwrap_or("").to_string();
            let vault_name = e.get("vault").and_then(|v| v.get("name")).and_then(Value::as_str).unwrap_or("1Password").to_string();
            let username = e.get("additional_information").and_then(Value::as_str).unwrap_or("").to_string();
            let url = e.get("urls").and_then(Value::as_array).and_then(|a| a.first()).and_then(|u| u.get("href")).and_then(Value::as_str).unwrap_or("").to_string();
            let kind = e.get("category").and_then(Value::as_str).unwrap_or("login").to_ascii_lowercase();
            Some(Item { id, vault_id, vault_name, title, username, url, kind, has_totp: false })
        })
        .collect()
}

fn parse_generic_cli_items(raw: &str, default_vault: &str) -> Vec<Item> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return vec![] };
    let Some(arr) = v.as_array() else { return vec![] };
    arr.iter()
        .filter_map(|e| {
            let title = e.get("title").or_else(|| e.get("name")).and_then(Value::as_str)?.trim();
            let id = e.get("id").or_else(|| e.get("uuid")).and_then(Value::as_str).unwrap_or(title).trim();
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let login = e.get("login");
            let username = e
                .get("username")
                .or_else(|| e.get("email"))
                .or_else(|| login.and_then(|l| l.get("username")))
                .or_else(|| e.get("login").filter(|x| x.is_string()))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let url = e
                .get("url")
                .or_else(|| e.get("domain"))
                .and_then(Value::as_str)
                .or_else(|| login.and_then(|l| l.get("uris").and_then(Value::as_array).and_then(|a| a.first()).and_then(|u| u.get("uri")).and_then(Value::as_str)))
                .unwrap_or("")
                .trim()
                .to_string();
            let has_totp = login.and_then(|l| l.get("totp")).and_then(Value::as_str).is_some_and(|s| !s.is_empty()) || e.get("otpSecret").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
            Some(Item { id: id.to_string(), vault_id: String::new(), vault_name: default_vault.to_string(), title: title.to_string(), username, url, kind: "login".into(), has_totp })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Public read / copy / launcher API
// ---------------------------------------------------------------------------

/// Loads non-sensitive vault metadata (titles & usernames only) from the selected official CLI.
pub fn load(preferred: Option<Manager>) -> Snapshot {
    let managers = installed_managers();
    let chosen = preferred.filter(|m| managers.contains(m)).or_else(|| managers.first().copied()).unwrap_or(Manager::ProtonPass);
    let mut snap = Snapshot { manager: chosen, managers, status: VaultStatus::NoCli, ..Default::default() };

    let Some(cli) = cli_path(chosen) else {
        return snap;
    };

    match chosen {
        Manager::ProtonPass => {
            let Some((ok, out, _)) = run_cli_raw(&cli, &["info", "--output", "json"], Duration::from_secs(5)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !ok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.account = parse_proton_info(&out).unwrap_or_default();
            let Some((vok, vout, _)) = run_cli_raw(&cli, &["vault", "list", "--output", "json"], Duration::from_secs(6)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !vok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.status = VaultStatus::Ready;
            let vaults = parse_proton_vaults(&vout);
            for (share_id, vname) in vaults.into_iter().take(12) {
                let Some(safe_sid) = sanitize_arg(&share_id) else { continue };
                if let Some((iok, iout, _)) = run_cli_raw(&cli, &["item", "list", "--share-id", safe_sid, "--filter-state", "active", "--output", "json"], Duration::from_secs(6)) {
                    if iok {
                        snap.items.extend(parse_proton_items(&iout, safe_sid, &vname));
                    }
                }
            }
        }
        Manager::OnePassword => {
            let Some((ok, out, _)) = run_cli_raw(&cli, &["item", "list", "--format", "json"], Duration::from_secs(6)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !ok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.status = VaultStatus::Ready;
            snap.items = parse_op_items(&out);
        }
        Manager::NordPass => {
            let Some((ok, out, _)) = run_cli_raw(&cli, &["item", "list", "--format", "json"], Duration::from_secs(6)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !ok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.status = VaultStatus::Ready;
            snap.items = parse_generic_cli_items(&out, "NordPass");
        }
        Manager::Dashlane => {
            let Some((ok, out, _)) = run_cli_raw(&cli, &["password", "-o", "json"], Duration::from_secs(6)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !ok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.status = VaultStatus::Ready;
            snap.items = parse_generic_cli_items(&out, "Dashlane");
        }
        Manager::Bitwarden => {
            let Some((ok, out, _)) = run_cli_raw(&cli, &["list", "items"], Duration::from_secs(6)) else {
                snap.status = VaultStatus::Locked;
                return snap;
            };
            if !ok {
                snap.status = VaultStatus::Locked;
                return snap;
            }
            snap.status = VaultStatus::Ready;
            snap.items = parse_generic_cli_items(&out, "Bitwarden");
        }
        Manager::KeePassXc | Manager::None => {
            snap.status = VaultStatus::Locked;
        }
    }
    snap.items.sort_by_key(|a| a.title.to_ascii_lowercase());
    snap
}

/// Fetches a single secret on-demand, writes it to Windows' private clipboard (excluded from `Win+V`
/// and Cloud Sync), immediately wipes the RAM buffer, and returns the clipboard sequence number
/// so the caller can auto-clear it after 20 seconds.
pub fn copy_secret(owner: isize, manager: Manager, item: &Item, kind: SecretKind) -> Option<u32> {
    if kind == SecretKind::Username && !item.username.is_empty() {
        return clipboard::write_secret(owner, &item.username).then(clipboard::sequence);
    }
    let cli = cli_path(manager)?;
    let safe_id = sanitize_arg(&item.id)?;
    let mut secret = match manager {
        Manager::ProtonPass => {
            let safe_share = sanitize_arg(&item.vault_id)?;
            match kind {
                SecretKind::Totp => {
                    let (ok, mut out, _) = run_cli_raw(&cli, &["item", "totp", "--share-id", safe_share, "--item-id", safe_id, "--output", "json"], Duration::from_secs(6))?;
                    let res = ok.then(|| extract_proton_field(&out, SecretKind::Totp)).flatten();
                    wipe_string(&mut out);
                    res?
                }
                SecretKind::Password | SecretKind::Username => {
                    let field = if kind == SecretKind::Password { "password" } else { "email" };
                    let first = run_cli_raw(&cli, &["item", "view", "--share-id", safe_share, "--item-id", safe_id, "--field", field], Duration::from_secs(6));
                    let from_field = first.and_then(|(ok, mut out, _)| {
                        let v = ok.then(|| extract_proton_field(&out, kind)).flatten();
                        wipe_string(&mut out);
                        v
                    });
                    if let Some(s) = from_field {
                        s
                    } else {
                        let (ok, mut out, _) = run_cli_raw(&cli, &["item", "view", "--share-id", safe_share, "--item-id", safe_id, "--output", "json"], Duration::from_secs(6))?;
                        let res = ok.then(|| extract_proton_field(&out, kind)).flatten();
                        wipe_string(&mut out);
                        res?
                    }
                }
            }
        }
        Manager::OnePassword => {
            let args: Vec<&str> = match kind {
                SecretKind::Password => vec!["item", "get", safe_id, "--fields", "password", "--reveal"],
                SecretKind::Username => vec!["item", "get", safe_id, "--fields", "username"],
                SecretKind::Totp => vec!["item", "get", safe_id, "--otp"],
            };
            let (ok, mut out, _) = run_cli_raw(&cli, &args, Duration::from_secs(6))?;
            let res = ok.then(|| out.trim().to_string()).filter(|s| !s.is_empty());
            wipe_string(&mut out);
            res?
        }
        Manager::NordPass => {
            let (ok, mut out, _) = run_cli_raw(&cli, &["item", "get", safe_id, "--format", "json"], Duration::from_secs(6))?;
            let res = ok.then(|| extract_proton_field(&out, kind)).flatten();
            wipe_string(&mut out);
            res?
        }
        Manager::Dashlane => {
            let safe_title = sanitize_arg(&item.title)?;
            let args: Vec<&str> = match kind {
                SecretKind::Totp => vec!["otp", safe_title],
                SecretKind::Password | SecretKind::Username => vec!["password", "-o", "json", safe_title],
            };
            let (ok, mut out, _) = run_cli_raw(&cli, &args, Duration::from_secs(6))?;
            let res = ok.then(|| extract_proton_field(&out, kind)).flatten();
            wipe_string(&mut out);
            res?
        }
        Manager::Bitwarden => {
            let sub = match kind {
                SecretKind::Password => "password",
                SecretKind::Username => "username",
                SecretKind::Totp => "totp",
            };
            let (ok, mut out, _) = run_cli_raw(&cli, &["get", sub, safe_id], Duration::from_secs(6))?;
            let res = ok.then(|| out.trim().to_string()).filter(|s| !s.is_empty());
            wipe_string(&mut out);
            res?
        }
        Manager::KeePassXc | Manager::None => return None,
    };

    let written = clipboard::write_secret(owner, &secret);
    wipe_string(&mut secret);
    written.then(clipboard::sequence)
}

/// Copies a freshly generated local password via private clipboard and returns its sequence number.
pub fn copy_generated(owner: isize, raw: &str) -> Option<u32> {
    clipboard::write_secret(owner, raw).then(clipboard::sequence)
}

/// Opens a regular user PowerShell window running the official CLI's own login command.
/// Smooth never prompts for, reads, or sees the user's master password or 2FA code.
pub fn open_login_terminal(m: Manager) -> bool {
    let Some(cli) = cli_path(m) else { return false };
    let exe_str = cli.to_string_lossy().replace('\'', "''");
    let sub = match m {
        Manager::ProtonPass => "login",
        Manager::NordPass => "signin",
        Manager::Dashlane => "devices register",
        Manager::OnePassword => "signin",
        Manager::Bitwarden => "login",
        _ => "--help",
    };
    let ps_cmd = format!("& '{exe_str}' {sub}");
    Command::new("powershell.exe").args(["-NoExit", "-Command", &ps_cmd]).spawn().is_ok()
}

pub fn open_desktop_app(m: Manager) -> bool {
    let Some(exe) = gui_path(m) else { return false };
    let dir = exe.parent().unwrap_or_else(|| Path::new(r"C:\"));
    Command::new(&exe).current_dir(dir).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipes_secret_bytes_in_place() {
        let mut s = String::from("SuperSecret#2027!");
        wipe_string(&mut s);
        assert!(s.is_empty());
    }

    #[test]
    fn csprng_generator_respects_policy_and_passphrase() {
        let pw = generate(GenOpts { passphrase: false, length: 24, words: 4, upper: true, lower: true, digits: true, symbols: true });
        assert_eq!(pw.len(), 24);
        assert!(pw.bytes().any(|b| UPPER.contains(&b)));
        assert!(pw.bytes().any(|b| LOWER.contains(&b)));
        assert!(pw.bytes().any(|b| DIGITS.contains(&b)));
        assert!(pw.bytes().any(|b| SYMBOLS.contains(&b)));
        assert!(entropy_bits(GenOpts::default()) > 100.0);

        let pp = generate(GenOpts { passphrase: true, length: 20, words: 4, upper: true, lower: true, digits: true, symbols: false });
        assert_eq!(pp.split('-').count(), 5);
        assert!(pp.chars().next().is_some_and(char::is_uppercase));
    }

    #[test]
    fn parses_proton_cli_json_and_extracts_secrets_on_demand() {
        let vaults = r#"{"vaults":[{"share_id":"sh_1","name":"Personal"}]}"#;
        assert_eq!(parse_proton_vaults(vaults), vec![("sh_1".into(), "Personal".into())]);

        let items = r#"{"items":[{"item_id":"it_9","share_id":"sh_1","title":"GitHub","username":"adame@pm.me","url":"https://github.com","item_type":"login","has_totp":true}]}"#;
        let parsed = parse_proton_items(items, "sh_1", "Personal");
        assert_eq!(parsed.len(), 1);
        assert_eq!((parsed[0].title.as_str(), parsed[0].username.as_str(), parsed[0].has_totp), ("GitHub", "adame@pm.me", true));

        let view = r#"{"item":{"content":{"content":{"Login":{"email":"adame@pm.me","password":"p@ss-value"}}}}}"#;
        assert_eq!(extract_proton_field(view, SecretKind::Password), Some("p@ss-value".into()));
        assert_eq!(extract_proton_field(r#"{"TOTP 1":"119533"}"#, SecretKind::Totp), Some("119533".into()));
        assert_eq!(sanitize_arg("--evil"), None);
        assert_eq!(sanitize_arg("sh_1"), Some("sh_1"));
    }
}
