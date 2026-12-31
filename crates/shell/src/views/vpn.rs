//! The NordVPN island panel: Liquid Glass vector world map, clickable country pins,
//! crisp Direct2D vector country flags, floating hero bar, and searchable country sidebar.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::world_map::{self, Region, POLYS};
use smooth_core::{rect, Rect};
use smooth_platform::nordvpn::{self, Country, State as NordConn, POPULAR_CODES};

const PAD: f32 = 14.0;
const SIDE_W: f32 = 236.0;
const GAP: f32 = 12.0;
const SEARCH_H: f32 = 34.0;
const QUICK_H: f32 = 36.0;
const TITLE_H: f32 = 22.0;
const ROW_H: f32 = 34.0;

#[derive(Clone, Debug)]
enum Entry {
    Heading(&'static str),
    Country(Country),
}

/// Effective live state, accounting for an in-flight connect/disconnect click before the adapter flips.
pub fn effective(st: &State) -> (NordConn, String, String) {
    let n = &st.nord.nord;
    if let Some((connecting, target, until)) = &st.nord.pending {
        if std::time::Instant::now() < *until {
            if *connecting {
                let code = if target.is_empty() { n.code.clone() } else { nordvpn::country_code(target) };
                return (NordConn::Connecting, target.clone(), code);
            }
            return (NordConn::Connecting, String::new(), String::new());
        }
    }
    (n.state, n.country.clone(), n.code.clone())
}

pub fn detail(st: &State) -> String {
    let (state, country, _) = effective(st);
    match state {
        NordConn::Connected if !country.is_empty() => country,
        NordConn::Connected => tr("Connected").into(),
        NordConn::Connecting if !country.is_empty() => format!("{country}…"),
        NordConn::Connecting => "Connecting…".into(),
        NordConn::Disconnected => tr("Not connected").into(),
    }
}

/// Draws a crisp Direct2D vector mini-flag (since Windows Segoe UI Emoji renders flag emojis as 2 letters).
fn draw_flag(ui: &Ui, box_r: Rect, code: &str) {
    let r = box_r.center(20.0, 14.0);
    let c = ui.c;
    let up = code.to_ascii_uppercase();
    let vtri = |a: u32, b: u32, d: u32| {
        let w = r.w / 3.0;
        ui.p.fill(rect(r.x, r.y, w + 0.5, r.h), 1.5, rgb(a));
        ui.p.fill(rect(r.x + w, r.y, w + 0.5, r.h), 0.0, rgb(b));
        ui.p.fill(rect(r.x + 2.0 * w, r.y, w, r.h), 1.5, rgb(d));
    };
    let htri = |a: u32, b: u32, d: u32| {
        let h = r.h / 3.0;
        ui.p.fill(rect(r.x, r.y, r.w, h + 0.5), 1.5, rgb(a));
        ui.p.fill(rect(r.x, r.y + h, r.w, h + 0.5), 0.0, rgb(b));
        ui.p.fill(rect(r.x, r.y + 2.0 * h, r.w, h), 1.5, rgb(d));
    };
    let hbi = |a: u32, b: u32| {
        let h = r.h * 0.5;
        ui.p.fill(rect(r.x, r.y, r.w, h + 0.5), 1.5, rgb(a));
        ui.p.fill(rect(r.x, r.y + h, r.w, h), 1.5, rgb(b));
    };
    let nordic = |bg: u32, cross: u32, inner: Option<u32>| {
        ui.p.fill(r, 3.0, rgb(bg));
        ui.p.fill(rect(r.x + r.w * 0.28, r.y, 3.0, r.h), 0.0, rgb(cross));
        ui.p.fill(rect(r.x, r.cy() - 1.5, r.w, 3.0), 0.0, rgb(cross));
        if let Some(ic) = inner {
            ui.p.fill(rect(r.x + r.w * 0.28 + 0.8, r.y, 1.4, r.h), 0.0, rgb(ic));
            ui.p.fill(rect(r.x, r.cy() - 0.7, r.w, 1.4), 0.0, rgb(ic));
        }
    };

    let drawn = match up.as_str() {
        "FR" => {
            vtri(0x0055A4, 0xF7F7F7, 0xEF4135);
            true
        }
        "IT" => {
            vtri(0x009246, 0xF7F7F7, 0xCE2B37);
            true
        }
        "BE" => {
            vtri(0x181818, 0xFDDA24, 0xEF3340);
            true
        }
        "IE" => {
            vtri(0x169B62, 0xF7F7F7, 0xFF883E);
            true
        }
        "RO" => {
            vtri(0x002B7F, 0xFCD116, 0xCE1126);
            true
        }
        "MX" => {
            vtri(0x006847, 0xF7F7F7, 0xCE1126);
            true
        }
        "DE" => {
            htri(0x181818, 0xDD0000, 0xFFCE00);
            true
        }
        "NL" => {
            htri(0xAE1C28, 0xF7F7F7, 0x21468B);
            true
        }
        "LU" => {
            htri(0xED2939, 0xF7F7F7, 0x00A1DE);
            true
        }
        "AT" => {
            htri(0xED2939, 0xF7F7F7, 0xED2939);
            true
        }
        "HU" => {
            htri(0xCD2A3E, 0xF7F7F7, 0x436F4D);
            true
        }
        "BG" => {
            htri(0xF7F7F7, 0x00966E, 0xD62612);
            true
        }
        "EE" => {
            htri(0x0072CE, 0x181818, 0xF7F7F7);
            true
        }
        "LT" => {
            htri(0xFDB913, 0x006A44, 0xC1272D);
            true
        }
        "LV" => {
            htri(0x9E3039, 0xF7F7F7, 0x9E3039);
            true
        }
        "AR" => {
            htri(0x74ACDF, 0xF7F7F7, 0x74ACDF);
            true
        }
        "IN" => {
            htri(0xFF9933, 0xF7F7F7, 0x138808);
            true
        }
        "ES" => {
            ui.p.fill(r, 3.0, rgb(0xAA151B));
            ui.p.fill(rect(r.x, r.y + r.h * 0.25, r.w, r.h * 0.5), 0.0, rgb(0xF1BF00));
            true
        }
        "PL" => {
            hbi(0xF7F7F7, 0xDC143C);
            true
        }
        "UA" => {
            hbi(0x0057B7, 0xFFD700);
            true
        }
        "ID" => {
            hbi(0xCE1126, 0xF7F7F7);
            true
        }
        "SG" => {
            hbi(0xEF3340, 0xF7F7F7);
            true
        }
        "CH" => {
            ui.p.fill(r, 3.0, rgb(0xD52B1E));
            ui.p.fill(rect(r.cx() - 4.0, r.cy() - 1.3, 8.0, 2.6), 0.5, Color::WHITE);
            ui.p.fill(rect(r.cx() - 1.3, r.cy() - 4.0, 2.6, 8.0), 0.5, Color::WHITE);
            true
        }
        "JP" => {
            ui.p.fill(r, 3.0, rgb(0xF7F7F7));
            ui.p.circle(r.cx(), r.cy(), 3.8, rgb(0xBC002D));
            true
        }
        "KR" => {
            ui.p.fill(r, 3.0, rgb(0xF7F7F7));
            ui.p.circle(r.cx(), r.cy(), 3.4, rgb(0xCD2E3A));
            ui.p.fill(rect(r.cx() - 3.2, r.cy(), 6.4, 3.2), 1.5, rgb(0x0047A0));
            true
        }
        "CA" => {
            ui.p.fill(r, 3.0, rgb(0xD80621));
            ui.p.fill(rect(r.x + r.w * 0.26, r.y, r.w * 0.48, r.h), 0.0, rgb(0xF7F7F7));
            ui.p.circle(r.cx(), r.cy(), 2.6, rgb(0xD80621));
            true
        }
        "US" => {
            ui.p.fill(r, 3.0, rgb(0xF7F7F7));
            for i in 0..4 {
                ui.p.fill(rect(r.x, r.y + i as f32 * (r.h / 3.5), r.w, 2.0), 0.0, rgb(0xB22234));
            }
            ui.p.fill(rect(r.x, r.y, r.w * 0.46, r.h * 0.55), 0.0, rgb(0x3C3B6E));
            true
        }
        "GB" => {
            ui.p.fill(r, 3.0, rgb(0x012169));
            ui.p.polyline(&[(r.x, r.y), (r.right(), r.bottom())], 2.0, Color::WHITE, false);
            ui.p.polyline(&[(r.right(), r.y), (r.x, r.bottom())], 2.0, Color::WHITE, false);
            ui.p.fill(rect(r.cx() - 2.0, r.y, 4.0, r.h), 0.0, Color::WHITE);
            ui.p.fill(rect(r.x, r.cy() - 2.0, r.w, 4.0), 0.0, Color::WHITE);
            ui.p.fill(rect(r.cx() - 1.1, r.y, 2.2, r.h), 0.0, rgb(0xC8102E));
            ui.p.fill(rect(r.x, r.cy() - 1.1, r.w, 2.2), 0.0, rgb(0xC8102E));
            true
        }
        "SE" => {
            nordic(0x006AA7, 0xFECC02, None);
            true
        }
        "DK" => {
            nordic(0xC8102E, 0xF7F7F7, None);
            true
        }
        "FI" => {
            nordic(0xF7F7F7, 0x003580, None);
            true
        }
        "NO" => {
            nordic(0xBA0C2F, 0xF7F7F7, Some(0x00205B));
            true
        }
        "IS" => {
            nordic(0x02529C, 0xF7F7F7, Some(0xDC1E35));
            true
        }
        "PT" => {
            ui.p.fill(r, 3.0, rgb(0xFF0000));
            ui.p.fill(rect(r.x, r.y, r.w * 0.4, r.h), 0.0, rgb(0x006600));
            ui.p.circle(r.x + r.w * 0.4, r.cy(), 2.3, rgb(0xFFCC00));
            true
        }
        "BR" => {
            ui.p.fill(r, 3.0, rgb(0x009C3B));
            ui.p.fill_poly(&[(r.cx(), r.y + 2.0), (r.right() - 2.5, r.cy()), (r.cx(), r.bottom() - 2.0), (r.x + 2.5, r.cy())], rgb(0xFFDF00));
            ui.p.circle(r.cx(), r.cy(), 2.4, rgb(0x002776));
            true
        }
        "AU" | "NZ" => {
            ui.p.fill(r, 3.0, rgb(0x012169));
            ui.p.fill(rect(r.x, r.y, r.w * 0.48, r.h * 0.52), 0.0, rgb(0xC8102E));
            ui.p.circle(r.x + r.w * 0.75, r.cy() + 1.5, 1.5, Color::WHITE);
            true
        }
        "TR" => {
            ui.p.fill(r, 3.0, rgb(0xE30A17));
            ui.p.circle(r.cx() - 1.5, r.cy(), 3.2, Color::WHITE);
            ui.p.circle(r.cx() - 0.5, r.cy(), 2.5, rgb(0xE30A17));
            true
        }
        "GR" => {
            ui.p.fill(r, 3.0, rgb(0x0D5EAF));
            ui.p.fill(rect(r.x, r.y + r.h * 0.35, r.w, 1.8), 0.0, Color::WHITE);
            ui.p.fill(rect(r.x, r.y + r.h * 0.68, r.w, 1.8), 0.0, Color::WHITE);
            true
        }
        "CZ" => {
            hbi(0xF7F7F7, 0xD7141A);
            ui.p.fill_poly(&[(r.x, r.y), (r.x + r.w * 0.46, r.cy()), (r.x, r.bottom())], rgb(0x11457E));
            true
        }
        _ => false,
    };

    if drawn {
        ui.p.stroke(r, 3.0, 0.8, if c.dark { Color::WHITE.alpha(0.22) } else { Color::BLACK.alpha(0.18) });
    } else {
        ui.p.fill(r, 3.5, c.well);
        ui.p.stroke(r, 3.5, 0.75, c.line.alpha(0.5));
        let label = if up.is_empty() { "··" } else { up.as_str() };
        ui.center(label, r, 8.5, 700, c.dim);
    }
}

fn entries(st: &State) -> Vec<Entry> {
    let all = nordvpn::countries();
    let q = st.draft(Field::Vpn).trim().to_ascii_lowercase();
    if !q.is_empty() {
        let mut hits: Vec<(i32, &Country)> = all
            .iter()
            .filter_map(|c| {
                let name_l = c.name.to_ascii_lowercase();
                let code_l = c.code.to_ascii_lowercase();
                let score = if code_l == q || name_l == q {
                    1000
                } else if name_l.starts_with(&q) || code_l.starts_with(&q) {
                    600
                } else if name_l.contains(&q) {
                    300
                } else {
                    smooth_core::search::score(&q, &c.name)?
                };
                Some((score, c))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        return hits.into_iter().map(|(_, c)| Entry::Country(c.clone())).collect();
    }

    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let recent: Vec<Country> = st.nord.nord.recent.iter().filter(|c| !c.name.is_empty()).cloned().collect();
    if !recent.is_empty() {
        out.push(Entry::Heading(tr("Recent")));
        for c in recent {
            seen.push(c.name.clone());
            out.push(Entry::Country(c));
        }
    }
    let popular: Vec<Country> =
        POPULAR_CODES.iter().filter_map(|code| all.iter().find(|c| c.code.eq_ignore_ascii_case(code))).filter(|c| !seen.iter().any(|s| s.eq_ignore_ascii_case(&c.name))).cloned().collect();
    if !popular.is_empty() {
        out.push(Entry::Heading("Popular"));
        for c in popular {
            out.push(Entry::Country(c));
        }
    }
    out.push(Entry::Heading("All countries"));
    for c in all {
        out.push(Entry::Country(c.clone()));
    }
    out
}

pub fn first_match(st: &State) -> Option<String> {
    entries(st).into_iter().find_map(|e| match e {
        Entry::Country(c) => Some(c.name),
        Entry::Heading(_) => None,
    })
}

fn list_height(items: &[Entry]) -> f32 {
    items
        .iter()
        .map(|e| match e {
            Entry::Heading(_) => TITLE_H,
            Entry::Country(_) => ROW_H,
        })
        .sum()
}

pub fn size(_st: &State, ctx: Ctx) -> (f32, f32) {
    (736.0f32.min(ctx.w - 28.0), 472.0f32.min(ctx.h - 90.0))
}

fn draw_map(ui: &mut Ui, map: Rect, state: NordConn, active_country: &str, active_code: &str) {
    let (st, c) = (ui.st, ui.c);
    let region = st.nord.region;

    // Subtle translucent ocean so the real Liquid Glass shines cleanly behind the continents.
    let ocean = if c.dark { Color::BLACK.alpha(0.14) } else { Color::WHITE.alpha(0.14) };
    ui.p.fill(map, 14.0, ocean);
    ui.p.stroke(map, 14.0, 1.0, c.line.alpha(if c.dark { 0.45 } else { 0.35 }));
    ui.p.clip(map);

    // Subtle latitude/longitude graticule lines for depth.
    let grid_col = c.text.alpha(if c.dark { 0.045 } else { 0.05 });
    let (lo0, lo1, la0, la1) = region.bounds();
    let step = if region == Region::Europe { 10 } else { 30 };
    let mut lon = ((lo0 / step as f32).ceil() as i32) * step;
    while (lon as f32) < lo1 {
        let (x, y0) = world_map::project(la1, lon as f32, region, map);
        let (_, y1) = world_map::project(la0, lon as f32, region, map);
        ui.p.polyline(&[(x, y0.max(map.y)), (x, y1.min(map.bottom()))], 0.7, grid_col, false);
        lon += step;
    }
    let mut lat = ((la0 / step as f32).ceil() as i32) * step;
    while (lat as f32) < la1 {
        let (x0, y) = world_map::project(lat as f32, lo0, region, map);
        let (x1, _) = world_map::project(lat as f32, lo1, region, map);
        ui.p.polyline(&[(x0.max(map.x), y), (x1.min(map.right()), y)], 0.7, grid_col, false);
        lat += step;
    }

    // Crisp vector country polygons — frosted glass land + glowing active country silhouette.
    let land_fill = if c.dark { Color::WHITE.alpha(0.085) } else { Color::BLACK.alpha(0.075) };
    let land_stroke = if c.dark { Color::WHITE.alpha(0.18) } else { Color::BLACK.alpha(0.16) };
    let active_tint = match state {
        NordConn::Connected => c.good,
        NordConn::Connecting => c.accent,
        NordConn::Disconnected => c.dim,
    };

    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(64);
    for poly in POLYS {
        let raw = poly.points();
        if raw.len() < 3 {
            continue;
        }
        pts.clear();
        let mut inside = false;
        for &(lon10, lat10) in raw {
            let p = world_map::project(lat10 as f32 * 0.1, lon10 as f32 * 0.1, region, map);
            if p.0 >= map.x - 40.0 && p.0 <= map.right() + 40.0 && p.1 >= map.y - 40.0 && p.1 <= map.bottom() + 40.0 {
                inside = true;
            }
            pts.push(p);
        }
        if !inside {
            continue;
        }
        let is_active = state != NordConn::Disconnected && !active_code.is_empty() && poly.code.eq_ignore_ascii_case(active_code);
        if is_active {
            ui.p.fill_poly(&pts, active_tint.alpha(if c.dark { 0.28 } else { 0.24 }));
            ui.p.polyline(&pts, 1.35, active_tint.alpha(0.88), true);
        } else {
            ui.p.fill_poly(&pts, land_fill);
            ui.p.polyline(&pts, 0.8, land_stroke, true);
        }
    }

    // Subtle geodesic arc from home (France) to the active tunnel endpoint when connected abroad.
    let active_pos = if state != NordConn::Disconnected {
        let (lat, lon) = if st.nord.nord.lat.abs() > 0.01 || st.nord.nord.lon.abs() > 0.01 {
            (st.nord.nord.lat, st.nord.nord.lon)
        } else {
            nordvpn::find_country(active_country).map_or((0.0, 0.0), |c| (c.lat, c.lon))
        };
        (lat.abs() > 0.01 || lon.abs() > 0.01).then(|| world_map::project(lat, lon, region, map))
    } else {
        None
    };

    if let Some((tx, ty)) = active_pos {
        if !active_code.eq_ignore_ascii_case("FR") {
            let (hx, hy) = world_map::project(48.86, 2.35, region, map);
            if (hx - tx).hypot(hy - ty) > 22.0 {
                let mx = (hx + tx) * 0.5;
                let my = (hy + ty) * 0.5 - ((hx - tx).hypot(hy - ty) * 0.22).clamp(14.0, 56.0);
                let mut arc = Vec::with_capacity(21);
                for i in 0..=20 {
                    let t = i as f32 / 20.0;
                    let u = 1.0 - t;
                    arc.push((u * u * hx + 2.0 * u * t * mx + t * t * tx, u * u * hy + 2.0 * u * t * my + t * t * ty));
                }
                ui.p.polyline(&arc, 2.8, active_tint.alpha(0.22), false);
                ui.p.polyline(&arc, 1.35, active_tint.alpha(0.84), false);
                ui.p.circle(hx, hy, 4.5, c.text.alpha(0.18));
                ui.p.circle(hx, hy, 2.3, c.text.alpha(0.75));
            }
        }
    }

    // Reserve safe margins for floating top hero + region pills and bottom status strip.
    let pin_zone = rect(map.x + 12.0, map.y + 106.0, map.w - 24.0, (map.h - 164.0).max(40.0));
    let mut placed: Vec<(f32, f32)> = Vec::new();
    let all = nordvpn::countries();
    let pin_col = if c.dark { Color::WHITE.alpha(0.75) } else { Color::BLACK.alpha(0.64) };
    let pin_halo = if c.dark { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.12) };

    for country in all {
        if country.lat.abs() < 0.01 && country.lon.abs() < 0.01 {
            continue;
        }
        let is_active = state != NordConn::Disconnected && active_country.eq_ignore_ascii_case(&country.name);
        if is_active {
            continue;
        }
        let (px, py) = world_map::project(country.lat, country.lon, region, map);
        if !pin_zone.contains(px, py) {
            continue;
        }
        let is_priority = st.nord.nord.recent.iter().any(|r| r.code.eq_ignore_ascii_case(&country.code)) || POPULAR_CODES.iter().any(|p| p.eq_ignore_ascii_case(&country.code));
        let min_dist = if is_priority { 10.0 } else { 17.0 };
        if placed.iter().any(|&(ox, oy)| (ox - px).hypot(oy - py) < min_dist) {
            continue;
        }
        placed.push((px, py));
        let hit = rect(px - 8.5, py - 8.5, 17.0, 17.0);
        let s = ui.spot(hit, &country.name, 8.5, Act::NordCountry(country.name.clone()));
        s.tip = Some(country.name.clone());
        ui.p.circle(px, py, 5.2, pin_halo);
        ui.p.circle(px, py, 2.7, pin_col);
    }

    // Active connected/connecting beacon + floating glass city pill.
    if let Some((tx, ty)) = active_pos {
        if map.contains(tx, ty) {
            ui.p.circle(tx, ty, 13.0, active_tint.alpha(0.20));
            ui.p.circle(tx, ty, 7.5, active_tint.alpha(0.42));
            ui.p.circle(tx, ty, 4.0, active_tint);
            ui.p.circle(tx, ty, 1.8, Color::WHITE);

            let label_txt = if !st.nord.nord.city.is_empty() && state == NordConn::Connected { st.nord.nord.city.clone() } else { active_country.to_string() };
            if !label_txt.is_empty() {
                let lw = (ui.p.measure(&label_txt, 11.5, 600).ceil() + 20.0).clamp(54.0, 148.0);
                let lx = (tx + 12.0).min(map.right() - lw - 10.0).max(map.x + 10.0);
                let ly = (ty - 12.0).clamp(map.y + 106.0, map.bottom() - 80.0);
                let pill = rect(lx, ly, lw, 24.0);
                ui.plate(pill, 12.0, c.card);
                ui.p.stroke(pill, 12.0, 1.0, active_tint.alpha(0.55));
                ui.center(&label_txt, pill, 11.5, 600, c.text);
            }
        }
    }

    ui.p.unclip();

    // Floating full-width Hero Pill at top of map (plenty of room — zero clipping!).
    let hero = rect(map.x + 12.0, map.y + 12.0, map.w - 24.0, 50.0);
    ui.plate(hero, 14.0, c.card);
    ui.p.stroke(hero, 14.0, 1.0, if state == NordConn::Connected { c.good.alpha(0.45) } else { c.line.alpha(0.5) });
    let mut hq = hero.inset(12.0, 8.0);

    let (btn_label, btn_kind, btn_act) = match state {
        NordConn::Connected | NordConn::Connecting => (tr("Disconnect"), Kind::Normal, Act::NordDisconnect),
        NordConn::Disconnected => (tr("Connect"), Kind::Primary, Act::NordQuick),
    };
    let bw = (ui.p.measure(btn_label, 12.5, 600).ceil() + 28.0).clamp(92.0, 144.0);
    let btn = hq.cut_right(bw).center(bw, 32.0);
    hq.cut_right(10.0);
    ui.button(btn, None, btn_label, btn_kind, btn_act);

    let badge = hq.cut_left(32.0).center(30.0, 30.0);
    ui.p.fill(badge, 15.0, active_tint.alpha(if state == NordConn::Disconnected { 0.14 } else { 0.22 }));
    if !active_code.is_empty() && state != NordConn::Disconnected {
        draw_flag(ui, badge, active_code);
    } else {
        ui.p.icon(g::SHIELD, badge, 15.0, active_tint);
    }
    hq.cut_left(10.0);

    let title_str = match state {
        NordConn::Connected if !active_country.is_empty() => active_country.to_string(),
        NordConn::Connected => tr("Connected").into(),
        NordConn::Connecting if !active_country.is_empty() => format!("{active_country}…"),
        NordConn::Connecting => "Connecting…".into(),
        NordConn::Disconnected => "Fastest server".into(),
    };
    let sub_str = match state {
        NordConn::Connected if !st.nord.nord.city.is_empty() => format!("{} · NordVPN", st.nord.nord.city),
        NordConn::Connected => "Protected · NordVPN".into(),
        NordConn::Connecting => "Establishing encrypted tunnel…".into(),
        NordConn::Disconnected => "NordVPN · Ready".into(),
    };
    ui.text(&title_str, rect(hq.x, hq.y + 1.0, hq.w, 18.0), 13.0, 600, c.text);
    ui.text(&sub_str, rect(hq.x, hq.y + 19.0, hq.w, 15.0), 11.0, 400, if state == NordConn::Connected { c.good } else { c.dim });

    // Clean floating Region Zoom switcher directly below Hero (wide enough that all 4 labels fit easily!).
    let seg_w = 296.0f32.min(map.w - 24.0);
    let seg_r = rect(map.right() - seg_w - 12.0, hero.bottom() + 8.0, seg_w, 28.0);
    let segs: Vec<(String, bool, Act)> = Region::ALL.iter().map(|&r| (r.label().to_string(), st.nord.region == r, Act::NordRegion(r))).collect();
    ui.segments(seg_r, &segs);

    // Floating bottom Liquid Glass info strip (Status · IP / Server · Protocol · Open app).
    let foot = rect(map.x + 12.0, map.bottom() - 48.0, map.w - 24.0, 36.0);
    ui.plate(foot, 12.0, c.card);
    ui.p.stroke(foot, 12.0, 1.0, c.line.alpha(0.42));
    let mut fq = foot.inset(12.0, 0.0);
    ui.icon_button(fq.cut_right(28.0).center(26.0, 26.0), g::WINDOW, "Open NordVPN", Act::NordOpen);
    fq.cut_right(6.0);

    let dot_col = match state {
        NordConn::Connected => c.good,
        NordConn::Connecting => c.accent,
        NordConn::Disconnected => c.bad.alpha(0.85),
    };
    let dot_box = fq.cut_left(14.0);
    ui.p.circle(dot_box.cx(), dot_box.cy(), 3.8, dot_col);
    fq.cut_left(4.0);

    let status_txt = match state {
        NordConn::Connected => "Protected",
        NordConn::Connecting => "Connecting…",
        NordConn::Disconnected => "Unprotected",
    };
    let sw = ui.p.measure(status_txt, 11.5, 600).ceil() + 6.0;
    ui.text(status_txt, fq.cut_left(sw), 11.5, 600, if state == NordConn::Connected { c.good } else { c.text });
    fq.cut_left(8.0);

    let meta = match state {
        NordConn::Connected => {
            let n = &st.nord.nord;
            let mut parts = Vec::new();
            if !n.ip.is_empty() {
                parts.push(n.ip.clone());
            } else if !n.server.is_empty() {
                parts.push(n.server.clone());
            }
            if !n.protocol.is_empty() {
                parts.push(n.protocol.clone());
            }
            if parts.is_empty() {
                "Encrypted tunnel".into()
            } else {
                parts.join(" · ")
            }
        }
        NordConn::Connecting => "Handshake in progress".into(),
        NordConn::Disconnected => "Click a pin or pick a country".into(),
    };
    ui.text(&meta, fq, 11.5, 400, c.dim);
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    if !st.nord.nord.installed {
        return ui.empty(a, g::SHIELD, "NordVPN is not installed", "");
    }

    let (state, active_country, active_code) = effective(st);

    // Left frosted sidebar: search + Fastest shortcut (when disconnected) + scrollable country list.
    let side_box = a.cut_left(SIDE_W);
    a.cut_left(GAP);

    ui.plate(side_box, 14.0, c.card);
    ui.p.stroke(side_box, 14.0, 1.0, c.line.alpha(0.38));
    let mut side = side_box.inset(10.0, 10.0);

    let search_r = side.cut_top(SEARCH_H);
    side.cut_top(8.0);
    ui.field(search_r, Field::Vpn, tr("Search"), Some(g::SEARCH), 13.0);

    if st.draft(Field::Vpn).trim().is_empty() && state == NordConn::Disconnected {
        let qr = side.cut_top(QUICK_H).inset(0.0, 2.0);
        side.cut_top(4.0);
        ui.spot(qr, "Fastest server", 10.0, Act::NordQuick);
        let mut qq = qr.inset(8.0, 0.0);
        let icon_r = qq.cut_left(22.0).center(20.0, 20.0);
        ui.p.fill(icon_r, 6.0, c.good.alpha(0.20));
        ui.p.icon(g::SHIELD, icon_r, 11.5, c.good);
        qq.cut_left(8.0);
        ui.text("Fastest server", qq, 12.5, 600, c.text);
    }

    let items = entries(st);
    if items.is_empty() {
        ui.empty(side, g::GLOBE, tr("Nothing found"), st.draft(Field::Vpn));
    } else {
        ui.out.body = Some((side, list_height(&items)));
    }

    // Right interactive Liquid Glass world map canvas.
    draw_map(ui, a, state, &active_country, &active_code);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (state, active_country, _) = effective(st);
    let items = entries(st);
    let mut a = ui.p.area();

    for entry in items {
        match entry {
            Entry::Heading(h) => {
                ui.text(h, a.cut_top(TITLE_H).inset(6.0, 0.0), 11.0, 600, c.faint);
            }
            Entry::Country(country) => {
                let r = a.cut_top(ROW_H).inset(0.0, 1.5);
                let is_active = state != NordConn::Disconnected && active_country.eq_ignore_ascii_case(&country.name);
                if is_active {
                    let tint = if state == NordConn::Connected { c.good } else { c.accent };
                    ui.p.fill(r, 9.0, tint.alpha(0.16));
                }
                let act = if is_active && state == NordConn::Connected { Act::NordDisconnect } else { Act::NordCountry(country.name.clone()) };
                let s = ui.spot(r, &country.name, 9.0, act);
                if is_active {
                    s.detail = if state == NordConn::Connected { tr("Connected").into() } else { "Connecting…".into() };
                }
                let mut q = r.inset(8.0, 0.0);
                let flag_r = q.cut_left(24.0);
                draw_flag(ui, flag_r, &country.code);
                q.cut_left(8.0);
                if is_active {
                    let right_col = if state == NordConn::Connected { c.good } else { c.accent };
                    ui.p.icon(if state == NordConn::Connected { g::CHECK } else { g::SHIELD }, q.cut_right(18.0), 12.0, right_col);
                    q.cut_right(2.0);
                }
                ui.text(&country.name, q, 12.5, if is_active { 600 } else { 400 }, c.text);
            }
        }
    }
}
