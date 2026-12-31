//! The NordVPN island panel: live status, one-click connect/disconnect, and searchable country picker.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform::nordvpn::{self, Country, State as NordConn, POPULAR_CODES};

const PAD: f32 = 16.0;
const HEAD: f32 = 30.0;
const CARD: f32 = 66.0;
const SEARCH: f32 = 36.0;
const GAP: f32 = 10.0;
const TITLE: f32 = 24.0;
const ROW: f32 = 40.0;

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
            Entry::Heading(_) => TITLE,
            Entry::Country(_) => ROW,
        })
        .sum()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let items = entries(st);
    let body_h = list_height(&items).clamp(ROW * 3.0, 320.0);
    (348.0, (PAD * 2.0 + HEAD + GAP + CARD + GAP + SEARCH + GAP + body_h).min(ctx.h - 90.0).min(540.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    let mut head = a.cut_top(HEAD);
    a.cut_top(GAP);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::WINDOW, "Open NordVPN", Act::NordOpen);
    let (state, country, code) = effective(st);
    let badge_col = match state {
        NordConn::Connected => c.good,
        NordConn::Connecting => c.accent,
        NordConn::Disconnected => c.dim,
    };
    ui.p.icon(g::SHIELD, head.cut_left(22.0), 16.0, badge_col);
    head.cut_left(6.0);
    ui.text("NordVPN", head, 15.0, 600, c.text);

    if !st.nord.nord.installed {
        return ui.empty(a, g::SHIELD, "NordVPN is not installed", "");
    }

    // Status card with quick Connect / Disconnect toggle.
    let card = a.cut_top(CARD);
    a.cut_top(GAP);
    ui.card(card);
    let mut q = card.inset(12.0, 10.0);
    let icon_box = q.cut_left(40.0).center(36.0, 36.0);
    ui.p.fill(icon_box, 18.0, badge_col.alpha(if state == NordConn::Disconnected { 0.14 } else { 0.22 }));
    let fl = nordvpn::flag(&code);
    if !fl.is_empty() && state != NordConn::Disconnected {
        ui.p.emoji(&fl, icon_box, 19.0, c.text);
    } else {
        ui.p.icon(g::SHIELD, icon_box, 16.0, badge_col);
    }
    q.cut_left(10.0);

    let (btn_label, btn_kind, btn_act) = match state {
        NordConn::Connected => (tr("Disconnect"), Kind::Normal, Act::NordDisconnect),
        NordConn::Connecting => (tr("Disconnect"), Kind::Normal, Act::NordDisconnect),
        NordConn::Disconnected => (tr("Connect"), Kind::Primary, Act::NordQuick),
    };
    let bw = (ui.p.measure(btn_label, 12.5, 600).ceil() + 24.0).clamp(84.0, 126.0);
    let btn = q.cut_right(bw).center(bw, 32.0);
    q.cut_right(8.0);
    ui.button(btn, None, btn_label, btn_kind, btn_act);

    let title_str = match state {
        NordConn::Connected if !country.is_empty() => country.clone(),
        NordConn::Connected => tr("Connected").into(),
        NordConn::Connecting if !country.is_empty() => format!("{country}…"),
        NordConn::Connecting => "Connecting…".into(),
        NordConn::Disconnected => tr("Not connected").into(),
    };
    let sub_str = match state {
        NordConn::Connected => {
            let n = &st.nord.nord;
            match (!n.city.is_empty(), !n.protocol.is_empty()) {
                (true, true) => format!("{} · {}", n.city, n.protocol),
                (true, false) => n.city.clone(),
                (false, true) => n.protocol.clone(),
                (false, false) => tr("Connected").into(),
            }
        }
        NordConn::Connecting => "Establishing tunnel…".into(),
        NordConn::Disconnected => "Pick a country below".into(),
    };
    ui.text(&title_str, rect(q.x, q.y + 3.0, q.w, 20.0), 13.5, 600, c.text);
    ui.text(&sub_str, rect(q.x, q.y + 24.0, q.w, 16.0), 11.5, 400, if state == NordConn::Connected { c.good } else { c.dim });

    // Country filter input.
    let search_r = a.cut_top(SEARCH);
    a.cut_top(GAP);
    ui.field(search_r, Field::Vpn, tr("Search"), Some(g::SEARCH), 13.5);

    let items = entries(st);
    if items.is_empty() {
        ui.empty(a, g::GLOBE, tr("Nothing found"), st.draft(Field::Vpn));
    } else {
        ui.out.body = Some((a, list_height(&items)));
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (state, active_country, _) = effective(st);
    let items = entries(st);
    let mut a = ui.p.area();

    for entry in items {
        match entry {
            Entry::Heading(h) => {
                ui.text(h, a.cut_top(TITLE).inset(8.0, 0.0), 11.5, 600, c.faint);
            }
            Entry::Country(country) => {
                let r = a.cut_top(ROW).inset(2.0, 2.0);
                let is_active = state != NordConn::Disconnected && active_country.eq_ignore_ascii_case(&country.name);
                if is_active {
                    let tint = if state == NordConn::Connected { c.good } else { c.accent };
                    ui.p.fill(r, 10.0, tint.alpha(0.14));
                }
                let act = if is_active && state == NordConn::Connected { Act::NordDisconnect } else { Act::NordCountry(country.name.clone()) };
                let s = ui.spot(r, &country.name, 10.0, act);
                if is_active {
                    s.detail = if state == NordConn::Connected { tr("Connected").into() } else { "Connecting…".into() };
                }
                let mut q = r.inset(10.0, 0.0);
                let fl = nordvpn::flag(&country.code);
                let flag_r = q.cut_left(26.0);
                if !fl.is_empty() {
                    ui.p.emoji(&fl, flag_r, 16.0, c.text);
                } else {
                    ui.p.icon(g::GLOBE, flag_r, 14.0, c.dim);
                }
                q.cut_left(8.0);
                if is_active {
                    let right_col = if state == NordConn::Connected { c.good } else { c.accent };
                    ui.p.icon(if state == NordConn::Connected { g::CHECK } else { g::SHIELD }, q.cut_right(20.0), 13.0, right_col);
                    q.cut_right(4.0);
                } else if !country.code.is_empty() {
                    ui.right(&country.code, q.cut_right(28.0), 11.0, 600, c.faint);
                    q.cut_right(4.0);
                }
                ui.text(&country.name, q, 13.0, if is_active { 600 } else { 400 }, c.text);
            }
        }
    }
}
