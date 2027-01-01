//! Multi-chain Watch-Only Liquid Glass Crypto Wallet (Apple Wallet × Family × Phantom aesthetic).
//! Strictly read-only: accepts public addresses only (Solana, Ethereum/Base/Arbitrum/Polygon/Optimism,
//! Bitcoin), never stores private keys or seed phrases, features 1-click Privacy Mode (`••••`),
//! live EUR/USD toggle, Direct2D sparkline, native ISO QR code Receive card, and Family-style wallet cards.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::config::{WalletAccount, WalletChain, WalletCurrency};
use smooth_core::i18n::{language_code, tr};
use smooth_core::{rect, Rect};
use smooth_platform::wallet::{self, TokenHolding, TxItem};

const TOKEN_ROW_H: f32 = 56.0;
const TX_ROW_H: f32 = 54.0;

pub const FAMILY_COLORS: &[u32] = &[0x6366F1, 0x10B981, 0x0EA5E9, 0xF59E0B, 0x8B5CF6, 0xF43F5E];

fn is_fr() -> bool {
    language_code() == "fr"
}

fn loc<'a>(en: &'a str, fr: &'a str) -> &'a str {
    if is_fr() {
        fr
    } else {
        en
    }
}

pub fn size(_st: &State, ctx: Ctx) -> (f32, f32) {
    (436.0, 584.0f32.min(ctx.h - 24.0))
}

/// Minimalist Apple-style monochrome vector wallet emblem for the taskbar island.
pub fn draw_wallet_mark(ui: &mut Ui, box_r: Rect, col: Color) {
    let (cx, cy) = (box_r.cx(), box_r.cy());
    let body = rect(cx - 8.0, cy - 5.5, 16.0, 11.5);
    ui.p.stroke(body, 3.2, 1.45, col);
    // Top card peek line (Apple Wallet silhouette).
    ui.p.fill(rect(cx - 5.5, cy - 7.8, 11.0, 1.4), 0.7, col.alpha(0.70));
    // Clasp dot on the right.
    ui.p.circle(cx + 4.3, cy + 0.3, 1.45, col);
}

fn glass_card(ui: &Ui, r: Rect, radius: f32, tint: Option<Color>) {
    let c = ui.c;
    let bg = if c.dark { rgb(0x14161D).alpha(0.56) } else { Color::WHITE.alpha(0.68) };
    ui.p.fill(r, radius, bg);
    if let Some(t) = tint {
        ui.p.fill(r, radius, t.alpha(if c.dark { 0.14 } else { 0.10 }));
    }
}

pub fn format_fiat(val: f64, cur: WalletCurrency, discrete: bool) -> String {
    if discrete {
        return match cur {
            WalletCurrency::Eur => "• • • • €".into(),
            WalletCurrency::Usd => "$• • • •".into(),
        };
    }
    let abs = val.abs();
    let sign = if val < -0.005 { "-" } else { "" };
    let whole = abs.trunc() as u64;
    let cents = ((abs - abs.trunc()) * 100.0).round() as u64;
    let (whole, cents) = if cents >= 100 { (whole + 1, 0) } else { (whole, cents) };
    let s = whole.to_string();
    let sep = if cur == WalletCurrency::Eur { ' ' } else { ',' };
    let mut grouped = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            grouped.push(sep);
        }
        grouped.push(ch);
    }
    match cur {
        WalletCurrency::Eur => format!("{sign}{grouped},{cents:02} €"),
        WalletCurrency::Usd => format!("{sign}${grouped}.{cents:02}"),
    }
}

pub fn format_compact(val: f64, cur: WalletCurrency, discrete: bool) -> String {
    if discrete {
        return "••••".into();
    }
    let abs = val.abs();
    let num = if abs >= 1_000_000.0 {
        format!("{:.1}M", val / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.1}k", val / 1_000.0)
    } else {
        format!("{:.0}", val)
    };
    match cur {
        WalletCurrency::Eur => format!("{num} €"),
        WalletCurrency::Usd => format!("${num}"),
    }
}

fn format_qty(amt: f64, sym: &str, discrete: bool) -> String {
    if discrete {
        return format!("••• {sym}");
    }
    if amt >= 1_000.0 {
        format!("{amt:.1} {sym}")
    } else if amt >= 1.0 {
        format!("{amt:.3} {sym}")
    } else if amt >= 0.001 {
        format!("{amt:.4} {sym}")
    } else {
        format!("{amt:.6} {sym}")
    }
}

pub fn detail(st: &State) -> String {
    let cfg = &st.cfg.wallet;
    if cfg.wallets.is_empty() {
        return loc("Add address", "Ajouter une adresse").into();
    }
    let (tot, _, _) = st.wallet.portfolio.total(cfg.currency, cfg.active.as_deref());
    format_fiat(tot, cfg.currency, cfg.discrete)
}

/// Draws authentic geometric Direct2D crypto coin emblems (no generic flat squares).
fn draw_coin_icon(ui: &mut Ui, r: Rect, symbol: &str) {
    let (cx, cy) = (r.cx(), r.cy());
    let rad = (r.w.min(r.h) * 0.5).min(16.0);
    match symbol.to_ascii_uppercase().as_str() {
        "SOL" | "MSOL" | "JITOSOL" => {
            ui.p.circle(cx, cy, rad, rgb(0x161925));
            let s = rad * 0.52;
            // Iconic 3 angled Solana bars (emerald-teal -> cyan -> violet).
            ui.p.fill_poly(&[(cx - s, cy - s * 0.55), (cx + s * 0.78, cy - s * 0.55), (cx + s, cy - s * 0.92), (cx - s * 0.78, cy - s * 0.92)], rgb(0x14F195));
            ui.p.fill_poly(&[(cx - s * 0.78, cy - s * 0.14), (cx + s, cy - s * 0.14), (cx + s * 0.78, cy + s * 0.22), (cx - s, cy + s * 0.22)], rgb(0x00D1FF));
            ui.p.fill_poly(&[(cx - s, cy + s * 0.88), (cx + s * 0.78, cy + s * 0.88), (cx + s, cy + s * 0.50), (cx - s * 0.78, cy + s * 0.50)], rgb(0x9945FF));
        }
        "ETH" | "WETH" => {
            ui.p.circle(cx, cy, rad, rgb(0x627EEA).alpha(0.24));
            let s = rad * 0.62;
            ui.p.fill_poly(&[(cx, cy - s), (cx + s * 0.62, cy + s * 0.05), (cx, cy + s * 0.36), (cx - s * 0.62, cy + s * 0.05)], rgb(0x8FA8FF));
            ui.p.fill_poly(&[(cx, cy - s), (cx + s * 0.62, cy + s * 0.05), (cx, cy + s * 0.36)], Color::WHITE.alpha(0.92));
            ui.p.fill_poly(&[(cx, cy + s * 0.52), (cx + s * 0.60, cy + s * 0.22), (cx, cy + s)], rgb(0xA6BAFF));
            ui.p.fill_poly(&[(cx, cy + s * 0.52), (cx - s * 0.60, cy + s * 0.22), (cx, cy + s)], rgb(0x627EEA));
        }
        "BTC" | "WBTC" => {
            ui.p.circle(cx, cy, rad, rgb(0xF7931A));
            ui.center("₿", r, 15.0, 700, Color::WHITE);
        }
        "USDC" => {
            ui.p.circle(cx, cy, rad, rgb(0x2775CA));
            ui.p.ring(cx, cy, rad * 0.72, 1.2, 1.0, Color::WHITE.alpha(0.55), Color::BLACK.alpha(0.0));
            ui.center("$", r, 13.5, 700, Color::WHITE);
        }
        "USDT" => {
            ui.p.circle(cx, cy, rad, rgb(0x26A17B));
            ui.center("₮", r, 14.0, 700, Color::WHITE);
        }
        "POL" | "MATIC" => {
            ui.p.circle(cx, cy, rad, rgb(0x8247E5));
            ui.center("P", r, 13.0, 700, Color::WHITE);
        }
        "ARB" => {
            ui.p.circle(cx, cy, rad, rgb(0x28A0F0));
            ui.center("A", r, 13.0, 700, Color::WHITE);
        }
        "OP" => {
            ui.p.circle(cx, cy, rad, rgb(0xFF0420));
            ui.center("OP", r, 11.0, 700, Color::WHITE);
        }
        "JUP" => {
            ui.p.circle(cx, cy, rad, rgb(0x16B37C));
            ui.center("J", r, 13.0, 700, Color::WHITE);
        }
        "LINK" => {
            ui.p.circle(cx, cy, rad, rgb(0x375BD2));
            let s = rad * 0.48;
            ui.p.stroke(rect(cx - s, cy - s, s * 2.0, s * 2.0), 3.0, 2.0, Color::WHITE);
        }
        "AAVE" => {
            ui.p.circle(cx, cy, rad, rgb(0xB6509E));
            ui.center("A", r, 13.0, 700, Color::WHITE);
        }
        _ => {
            let h = symbol.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            let col = rgb(FAMILY_COLORS[(h as usize) % FAMILY_COLORS.len()]);
            ui.p.circle(cx, cy, rad, col.alpha(0.24));
            let ch = symbol.chars().next().unwrap_or('C').to_string();
            ui.center(&ch, r, 13.0, 700, col);
        }
    }
}

fn draw_sparkline(ui: &Ui, r: Rect, pts: &[f32], col: Color) {
    if pts.len() < 2 {
        return;
    }
    let min = pts.iter().copied().fold(f32::INFINITY, f32::min);
    let max = pts.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(1e-4);
    let pad_y = 5.0;
    let h = (r.h - pad_y * 2.0).max(8.0);
    let step = r.w / (pts.len() - 1) as f32;

    let coords: Vec<(f32, f32)> = pts.iter().enumerate().map(|(i, &v)| (r.x + i as f32 * step, r.bottom() - pad_y - ((v - min) / span) * h)).collect();
    // Subtle area fill under curve.
    let mut area = Vec::with_capacity(coords.len() + 2);
    area.push((r.x, r.bottom()));
    area.extend_from_slice(&coords);
    area.push((r.right(), r.bottom()));
    ui.p.fill_poly(&area, col.alpha(if ui.c.dark { 0.12 } else { 0.10 }));
    // Soft glow stroke + crisp main line.
    ui.p.polyline(&coords, 3.5, col.alpha(0.22), false);
    ui.p.polyline(&coords, 1.8, col, false);
    if let Some(&(lx, ly)) = coords.last() {
        ui.p.circle(lx, ly, 4.5, col.alpha(0.26));
        ui.p.circle(lx, ly, 2.4, col);
    }
}

fn draw_qr(ui: &Ui, card: Rect, text: &str) {
    ui.p.fill(card, 18.0, Color::WHITE);
    let Some(qr) = smooth_core::qr::code(text) else {
        ui.center("QR unavailable", card, 12.0, 500, rgb(0x111827));
        return;
    };
    let quiet = 14.0;
    let inner = card.inset(quiet, quiet);
    let cell = (inner.w.min(inner.h) / qr.size as f32).floor().max(2.0);
    let total = cell * qr.size as f32;
    let ox = inner.cx() - total * 0.5;
    let oy = inner.cy() - total * 0.5;
    let ink = rgb(0x0E1117);
    let rad = (cell * 0.28).min(1.6);
    for y in 0..qr.size {
        for x in 0..qr.size {
            if qr.dark(x, y) {
                ui.p.fill(rect(ox + x as f32 * cell, oy + y as f32 * cell, cell + 0.25, cell + 0.25), rad, ink);
            }
        }
    }
}

fn active_wallet(st: &State) -> Option<&WalletAccount> {
    let id = st.cfg.wallet.active.as_deref()?;
    st.cfg.wallet.wallets.iter().find(|w| w.id == id)
}

fn visible_holdings(st: &State) -> Vec<TokenHolding> {
    let active = st.cfg.wallet.active.as_deref();
    st.wallet.portfolio.holdings.iter().filter(|h| active.is_none_or(|id| h.wallet_id == id)).cloned().collect()
}

fn visible_activity(st: &State) -> Vec<TxItem> {
    let active = st.cfg.wallet.active.as_deref();
    st.wallet.portfolio.activity.iter().filter(|t| active.is_none_or(|id| t.wallet_id == id)).cloned().collect()
}

pub fn draw(ui: &mut Ui) {
    let (st, _) = (ui.st, ui.c);
    let a = ui.p.area().inset(14.0, 14.0);
    if st.cfg.wallet.wallets.is_empty() && st.wallet.view == WalletView::Home {
        draw_empty_onboarding(ui, a);
        return;
    }
    match st.wallet.view {
        WalletView::Home => draw_home(ui, a),
        WalletView::Receive => draw_receive(ui, a),
        WalletView::Wallets => draw_wallets(ui, a),
    }
}

fn draw_home(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let cfg = &st.cfg.wallet;

    // 1. Minimalist Apple/Family Top Header Bar.
    let mut top = a.cut_top(34.0);
    ui.icon_button(top.cut_right(28.0).center(26.0, 26.0), g::REFRESH, tr("Refresh"), Act::WalletRefresh);
    top.cut_right(4.0);
    let eye_col = if cfg.discrete { c.accent } else { c.dim };
    let eye_r = top.cut_right(28.0).center(26.0, 26.0);
    if cfg.discrete {
        ui.p.fill(eye_r, 8.0, c.accent.alpha(0.20));
    }
    ui.spot(eye_r, loc("Privacy mode", "Mode discret"), 8.0, Act::WalletDiscrete);
    ui.p.icon(g::LOCK, eye_r, 13.0, eye_col);
    top.cut_right(6.0);

    let cur_lbl = format!("{} {}", cfg.currency.symbol(), cfg.currency.code());
    let cw = (ui.p.measure(&cur_lbl, 11.0, 600).ceil() + 16.0).clamp(50.0, 68.0);
    let cur_r = top.cut_right(cw).center(cw, 24.0);
    ui.p.fill(cur_r, 12.0, c.well);
    ui.spot(cur_r, loc("Switch EUR / USD", "Basculer EUR / USD"), 12.0, Act::WalletCurrency);
    ui.center(&cur_lbl, cur_r, 11.0, 600, c.dim);
    top.cut_right(8.0);

    // Active wallet selector pill (Family style -> opens colorful Wallets view).
    let (w_name, w_col) = match active_wallet(st) {
        Some(w) => (format!("{} · {} ▾", w.name, w.chain.short()), rgb(if w.color != 0 { w.color } else { w.chain.default_color() })),
        None => (format!("{} ▾", loc("All Wallets", "Tous les wallets")), rgb(0x6366F1)),
    };
    let nw = (ui.p.measure(&w_name, 12.5, 600).ceil() + 34.0).clamp(112.0, top.w.max(112.0));
    let pill_r = top.cut_left(nw).center(nw, 30.0);
    glass_card(ui, pill_r, 15.0, None);
    ui.spot(pill_r, loc("Switch wallet", "Changer de wallet"), 15.0, Act::WalletView(WalletView::Wallets));
    let mut pq = pill_r.inset(8.0, 0.0);
    let dot_r = pq.cut_left(16.0);
    ui.p.circle(dot_r.cx(), dot_r.cy(), 5.5, w_col);
    pq.cut_left(5.0);
    ui.text(&w_name, pq, 12.5, 600, c.text);

    a.cut_top(12.0);

    // 2. Apple Typography Balance Hero + 24h Delta Pill + Smooth Direct2D Sparkline.
    let (total, ch_val, ch_pct) = st.wallet.portfolio.total(cfg.currency, cfg.active.as_deref());
    let up = ch_pct >= -0.005;
    let trend_col = if up { c.good } else { c.bad };

    let bal_str = format_fiat(total, cfg.currency, cfg.discrete);
    ui.center(&bal_str, a.cut_top(40.0), 31.0, 700, c.text);
    a.cut_top(2.0);

    let delta_row = a.cut_top(24.0);
    if cfg.discrete {
        let pill = delta_row.center(116.0, 20.0);
        ui.p.fill(pill, 10.0, c.well);
        ui.center(loc("Privacy mode", "Mode discret"), pill, 11.0, 600, c.dim);
    } else {
        let sign = if ch_val >= 0.0 { "+" } else { "" };
        let pct_str = format!("{sign}{ch_pct:.2}%");
        let abs_str = format!("{sign}{}", format_fiat(ch_val, cfg.currency, false));
        let aw = ui.p.measure(&abs_str, 12.5, 600).ceil();
        let pw = ui.p.measure(&pct_str, 11.5, 600).ceil() + 14.0;
        let tot_w = aw + 8.0 + pw;
        let sx = delta_row.cx() - tot_w * 0.5;
        ui.text(&abs_str, rect(sx, delta_row.y, aw + 4.0, delta_row.h), 12.5, 600, trend_col);
        let pr = rect(sx + aw + 8.0, delta_row.y + 2.0, pw, 20.0);
        ui.p.fill(pr, 10.0, trend_col.alpha(if c.dark { 0.20 } else { 0.14 }));
        ui.center(&pct_str, pr, 11.5, 600, trend_col);
    }
    a.cut_top(6.0);

    if !cfg.discrete && st.wallet.portfolio.sparkline.len() >= 2 {
        let spark_r = a.cut_top(42.0).inset(6.0, 2.0);
        draw_sparkline(ui, spark_r, &st.wallet.portfolio.sparkline, trend_col);
        a.cut_top(8.0);
    } else {
        a.cut_top(6.0);
    }

    // 3. Phantom-style Action Pills (Receive QR | Manage Wallets).
    let act_row = a.cut_top(38.0);
    let cols = act_row.columns(2, 10.0);
    let r_rec = cols[0];
    glass_card(ui, r_rec, 13.0, Some(c.accent));
    ui.spot(r_rec, loc("Receive (QR code)", "Recevoir (QR code)"), 13.0, Act::WalletView(WalletView::Receive));
    ui.center(loc("Receive", "Recevoir"), r_rec, 13.0, 600, c.text);

    let r_wal = cols[1];
    glass_card(ui, r_wal, 13.0, None);
    ui.spot(r_wal, loc("Manage wallets", "Gérer les wallets"), 13.0, Act::WalletView(WalletView::Wallets));
    ui.center(loc("Wallets", "Wallets"), r_wal, 13.0, 600, c.text);

    a.cut_top(12.0);

    // 4. Apple Segmented Tabs (Tokens | Activity).
    let seg_r = a.cut_top(30.0);
    let seg_bg = if c.dark { rgb(0x14161D).alpha(0.50) } else { Color::WHITE.alpha(0.60) };
    ui.p.fill(seg_r, 15.0, seg_bg);
    let tabs = [
        ("Tokens".to_string(), st.wallet.tab == WalletTab::Tokens, Act::WalletTab(WalletTab::Tokens)),
        (loc("Activity", "Activité").to_string(), st.wallet.tab == WalletTab::Activity, Act::WalletTab(WalletTab::Activity)),
    ];
    ui.segments(seg_r, &tabs);
    a.cut_top(10.0);

    // 5. Scrollable Tokens or Activity list.
    match st.wallet.tab {
        WalletTab::Tokens => {
            let items = visible_holdings(st);
            if items.is_empty() {
                let msg = if st.wallet.loading { loc("Syncing balances…", "Synchronisation des soldes…") } else { loc("No token balances found", "Aucun solde détecté") };
                ui.empty(a, g::GLOBE, msg, loc("Watch-only · Public RPC", "Lecture seule · RPC public"));
            } else {
                ui.out.body = Some((a, items.len() as f32 * TOKEN_ROW_H));
            }
        }
        WalletTab::Activity => {
            let items = visible_activity(st);
            if items.is_empty() {
                let msg = if st.wallet.loading { loc("Loading activity…", "Chargement de l'activité…") } else { loc("No recent activity", "Aucune activité récente") };
                ui.empty(a, g::REFRESH, msg, loc("Solana & Bitcoin live feed", "Flux direct Solana & Bitcoin"));
            } else {
                ui.out.body = Some((a, items.len() as f32 * TX_ROW_H));
            }
        }
    }
}

fn draw_receive(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(32.0);
    let back_lbl = loc("← Back", "← Retour");
    let bw = (ui.p.measure(back_lbl, 12.0, 600).ceil() + 20.0).max(74.0);
    ui.button(top.cut_left(bw), None, back_lbl, Kind::Normal, Act::WalletView(WalletView::Home));
    ui.center(loc("Receive", "Recevoir"), rect(a.x, top.y, a.w, top.h), 14.0, 600, c.text);
    a.cut_top(12.0);

    let Some(w) = active_wallet(st).or_else(|| st.cfg.wallet.wallets.first()) else {
        ui.empty(a, g::GLOBE, loc("No wallet added", "Aucun wallet ajouté"), "");
        return;
    };

    // Quick wallet switcher strip if user has multiple wallets.
    if st.cfg.wallet.wallets.len() > 1 {
        let mut strip = a.cut_top(28.0);
        for acc in st.cfg.wallet.wallets.iter().take(4) {
            let on = acc.id == w.id;
            let lbl = format!("{} · {}", acc.name, acc.chain.short());
            let lw = (ui.p.measure(&lbl, 11.0, 600).ceil() + 16.0).clamp(64.0, 124.0);
            if strip.w < lw {
                break;
            }
            let r = strip.cut_left(lw).center(lw, 24.0);
            strip.cut_left(6.0);
            let col = rgb(if acc.color != 0 { acc.color } else { acc.chain.default_color() });
            ui.p.fill(r, 12.0, if on { col.alpha(0.28) } else { c.well });
            ui.spot(r, &acc.name, 12.0, Act::WalletSelect(Some(acc.id.clone())));
            ui.center(&lbl, r, 11.0, 600, if on { c.text } else { c.dim });
        }
        a.cut_top(12.0);
    }

    // Crisp white Apple Pay / Family QR card.
    let qr_box = a.cut_top(216.0).center(216.0, 216.0);
    draw_qr(ui, qr_box, &w.address);
    a.cut_top(14.0);

    let w_col = rgb(if w.color != 0 { w.color } else { w.chain.default_color() });
    let chip_txt = format!("{} · {}", w.name, w.chain.label());
    let cw = (ui.p.measure(&chip_txt, 12.0, 600).ceil() + 20.0).min(a.w);
    let chip = a.cut_top(24.0).center(cw, 24.0);
    ui.p.fill(chip, 12.0, w_col.alpha(0.22));
    ui.center(&chip_txt, chip, 12.0, 600, c.text);
    a.cut_top(12.0);

    let addr_card = a.cut_top(46.0);
    glass_card(ui, addr_card, 12.0, None);
    ui.center(&w.address, addr_card.inset(10.0, 4.0), 11.0, 500, c.dim);
    a.cut_top(14.0);

    let mut btns = a.cut_top(34.0);
    let copy_lbl = loc("Copy address", "Copier l'adresse");
    let cw = (ui.p.measure(copy_lbl, 12.5, 600).ceil() + 44.0).clamp(136.0, 190.0);
    let exp_lbl = loc("Explorer", "Explorateur");
    let ew = (ui.p.measure(exp_lbl, 12.5, 500).ceil() + 26.0).clamp(90.0, 130.0);
    let sx = btns.cx() - (cw + 10.0 + ew) * 0.5;
    btns.x = sx;
    ui.button(rect(sx, btns.y, cw, 34.0), Some(g::COPY), copy_lbl, Kind::Primary, Act::WalletCopyAddr(w.address.clone()));
    ui.button(rect(sx + cw + 10.0, btns.y, ew, 34.0), None, exp_lbl, Kind::Normal, Act::Url(wallet::explorer_addr_url(w.chain, &w.address)));

    let foot = a.cut_bottom(18.0);
    ui.center(loc("Watch-only · Zero private keys stored in Smooth", "Lecture seule · Zéro clé privée stockée dans Smooth"), foot, 10.5, 400, c.faint);
}

fn draw_wallets(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let cfg = &st.cfg.wallet;

    let mut top = a.cut_top(32.0);
    if !cfg.wallets.is_empty() {
        let back_lbl = loc("← Back", "← Retour");
        let bw = (ui.p.measure(back_lbl, 12.0, 600).ceil() + 20.0).max(74.0);
        ui.button(top.cut_left(bw), None, back_lbl, Kind::Normal, Act::WalletView(WalletView::Home));
    }
    let add_lbl = if st.wallet.adding { loc("Close", "Fermer") } else { loc("+ Add", "+ Ajouter") };
    let aw = (ui.p.measure(add_lbl, 12.0, 600).ceil() + 22.0).max(80.0);
    ui.button(top.cut_right(aw), None, add_lbl, if st.wallet.adding { Kind::Normal } else { Kind::Primary }, Act::WalletAddToggle(!st.wallet.adding));
    ui.center(loc("Your Wallets", "Mes Wallets"), rect(a.x + 80.0, top.y, a.w - 160.0, top.h), 14.0, 600, c.text);
    a.cut_top(12.0);

    if st.wallet.adding || cfg.wallets.is_empty() {
        draw_add_form(ui, a);
        return;
    }

    // Unified "All Wallets" summary card.
    let all_r = a.cut_top(54.0);
    let all_on = cfg.active.is_none();
    glass_card(ui, all_r, 15.0, all_on.then_some(c.accent));
    ui.spot(all_r, loc("All Wallets", "Tous les wallets"), 15.0, Act::WalletSelect(None));
    let mut aq = all_r.inset(14.0, 0.0);
    let (tot, _, _) = st.wallet.portfolio.total(cfg.currency, None);
    let tot_s = format_fiat(tot, cfg.currency, cfg.discrete);
    let tw = ui.p.measure(&tot_s, 13.5, 600).ceil() + 8.0;
    ui.text(&tot_s, aq.cut_right(tw), 13.5, 600, c.text);
    if all_on {
        ui.p.icon(g::CHECK, aq.cut_right(22.0), 13.0, c.accent);
    }
    ui.text(loc("All Wallets", "Tous les wallets"), rect(aq.x, all_r.y + 9.0, aq.w, 18.0), 13.5, 600, c.text);
    let sub = format!("{} {} · Multi-chain", cfg.wallets.len(), loc("wallets", "wallets"));
    ui.text(&sub, rect(aq.x, all_r.y + 28.0, aq.w, 15.0), 11.5, 400, c.dim);
    a.cut_top(12.0);

    // Family Wallet signature 2-column vibrant colored cards!
    let wallets = &cfg.wallets;
    for pair in wallets.chunks(2) {
        let row = a.cut_top(108.0);
        let cols = row.columns(2, 10.0);
        for (i, acc) in pair.iter().enumerate() {
            let r = cols[i];
            let col = rgb(if acc.color != 0 { acc.color } else { acc.chain.default_color() });
            let active = cfg.active.as_deref() == Some(acc.id.as_str());
            let top_col = col.alpha(if c.dark { 0.94 } else { 0.96 });
            let bot_col = Color { r: (col.r * 0.68).clamp(0.0, 1.0), g: (col.g * 0.68).clamp(0.0, 1.0), b: (col.b * 0.78).clamp(0.0, 1.0), a: if c.dark { 0.92 } else { 0.95 } };
            ui.p.fill_gradient(r, 18.0, &[(0.0, top_col), (1.0, bot_col)], false);
            if active {
                ui.p.stroke(r.inset(1.5, 1.5), 17.0, 2.0, Color::WHITE.alpha(0.92));
            }
            // Remove button top-right.
            let del = rect(r.right() - 28.0, r.y + 8.0, 20.0, 20.0);
            ui.p.fill(del, 10.0, Color::BLACK.alpha(0.22));
            ui.spot(del, tr("Remove"), 10.0, Act::WalletRemove(acc.id.clone()));
            ui.p.icon(g::CLOSE, del, 9.5, Color::WHITE.alpha(0.88));

            // Main card click selects this wallet.
            ui.spot(rect(r.x, r.y, r.w - 30.0, r.h), &acc.name, 18.0, Act::WalletSelect(Some(acc.id.clone())));

            // Top-left chain pill.
            let tag = acc.chain.short();
            let pw = ui.p.measure(tag, 10.5, 700).ceil() + 14.0;
            let pr = rect(r.x + 12.0, r.y + 10.0, pw, 20.0);
            ui.p.fill(pr, 10.0, Color::WHITE.alpha(0.22));
            ui.center(tag, pr, 10.5, 700, Color::WHITE);

            // Bottom card info (Name, live balance, short address).
            ui.text(&acc.name, rect(r.x + 12.0, r.bottom() - 56.0, r.w - 24.0, 18.0), 14.0, 700, Color::WHITE);
            let bal_txt = st.wallet.portfolio.by_wallet.get(&acc.id).map_or_else(
                || wallet::short_address(&acc.address),
                |b| {
                    let v = match cfg.currency {
                        WalletCurrency::Eur => b.total_eur,
                        WalletCurrency::Usd => b.total_usd,
                    };
                    format_fiat(v, cfg.currency, cfg.discrete)
                },
            );
            ui.text(&bal_txt, rect(r.x + 12.0, r.bottom() - 37.0, r.w - 24.0, 16.0), 12.0, 600, Color::WHITE.alpha(0.92));
            ui.text(&wallet::short_address(&acc.address), rect(r.x + 12.0, r.bottom() - 20.0, r.w - 24.0, 14.0), 10.5, 400, Color::WHITE.alpha(0.74));
        }
        a.cut_top(10.0);
    }
}

fn draw_empty_onboarding(ui: &mut Ui, mut a: Rect) {
    let (_, c) = (ui.st, ui.c);
    let head = a.cut_top(92.0);
    let ico = head.center(48.0, 48.0);
    ui.p.fill(ico, 16.0, c.accent.alpha(0.18));
    draw_wallet_mark(ui, ico, c.accent);
    ui.center(loc("Liquid Glass Wallet", "Wallet Liquid Glass"), a.cut_top(24.0), 17.0, 700, c.text);
    ui.center(loc("Watch-only multi-chain portfolio · Zero private keys", "Portefeuille lecture seule multi-chaîne · Zéro clé privée"), a.cut_top(18.0), 12.0, 400, c.dim);
    a.cut_top(12.0);
    draw_add_form(ui, a);
}

fn draw_add_form(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let card = a.cut_top(312.0);
    glass_card(ui, card, 16.0, None);
    let mut q = card.inset(16.0, 14.0);

    ui.text(loc("Add Watch-Only Address", "Ajouter une adresse publique"), q.cut_top(20.0), 13.5, 600, c.text);
    ui.text(loc("Never enter a seed phrase — public address only.", "Ne saisis jamais de seed phrase — adresse publique uniquement."), q.cut_top(16.0), 11.0, 400, c.dim);
    q.cut_top(10.0);

    ui.text(loc("Wallet name", "Nom du wallet"), q.cut_top(16.0), 11.5, 600, c.dim);
    q.cut_top(4.0);
    ui.field(q.cut_top(34.0), Field::WalletName, loc("Main, Phantom, Ledger…", "Principal, Phantom, Ledger…"), None, 12.5);
    q.cut_top(10.0);

    ui.text(loc("Public address (auto-detects SOL / 0x… / bc1…)", "Adresse publique (détecte auto SOL / 0x… / bc1…)"), q.cut_top(16.0), 11.5, 600, c.dim);
    q.cut_top(4.0);
    ui.field(q.cut_top(34.0), Field::WalletAddr, "0x…  ·  bc1…  ·  Solana", None, 12.0);
    q.cut_top(10.0);

    // Chain selector chips.
    let mut crow = q.cut_top(28.0);
    for &ch in WalletChain::ALL {
        let on = st.wallet.draft_chain == ch;
        let lbl = ch.short();
        let w = (ui.p.measure(lbl, 10.5, 600).ceil() + 14.0).max(40.0);
        if crow.w < w {
            break;
        }
        let r = crow.cut_left(w).center(w, 24.0);
        crow.cut_left(5.0);
        let col = rgb(ch.default_color());
        ui.p.fill(r, 10.0, if on { col.alpha(0.32) } else { c.well });
        ui.spot(r, ch.label(), 10.0, Act::WalletDraftChain(ch));
        ui.center(lbl, r, 10.5, 600, if on { c.text } else { c.dim });
    }
    q.cut_top(10.0);

    // Family card color dots + Submit button.
    let mut foot = q.cut_top(34.0);
    let save_lbl = loc("Add wallet", "Ajouter");
    let sw = (ui.p.measure(save_lbl, 12.5, 600).ceil() + 28.0).clamp(96.0, 140.0);
    ui.button(foot.cut_right(sw), None, save_lbl, Kind::Primary, Act::WalletAddSubmit);

    for &hex in FAMILY_COLORS {
        let r = foot.cut_left(24.0).center(20.0, 20.0);
        foot.cut_left(4.0);
        ui.p.circle(r.cx(), r.cy(), 8.5, rgb(hex));
        if st.wallet.draft_color == hex {
            ui.p.ring(r.cx(), r.cy(), 10.5, 1.5, 1.0, c.text, Color::BLACK.alpha(0.0));
        }
        ui.spot(r, "Color", 10.0, Act::WalletDraftColor(hex));
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let cfg = &st.cfg.wallet;
    let mut a = ui.p.area();

    match st.wallet.tab {
        WalletTab::Tokens => {
            for h in visible_holdings(st) {
                let r = a.cut_top(TOKEN_ROW_H).inset(0.0, 2.5);
                glass_card(ui, r, 13.0, None);
                let mut q = r.inset(12.0, 0.0);

                // Click opens the wallet explorer for this token's account.
                if let Some(acc) = st.cfg.wallet.wallets.iter().find(|w| w.id == h.wallet_id) {
                    ui.spot(r, &h.name, 13.0, Act::Url(wallet::explorer_addr_url(acc.chain, &acc.address)));
                }

                // Right-aligned fiat value + 24h change.
                let val_s = format_fiat(h.value(cfg.currency), cfg.currency, cfg.discrete);
                let ch_s = if cfg.discrete { "•••".into() } else { format!("{}{:.2}%", if h.change_24h >= 0.0 { "+" } else { "" }, h.change_24h) };
                let rw = ui.p.measure(&val_s, 13.0, 600).max(ui.p.measure(&ch_s, 11.0, 600)).ceil() + 8.0;
                let right_r = q.cut_right(rw);
                ui.text(&val_s, rect(right_r.x, r.y + 9.0, right_r.w, 18.0), 13.0, 600, c.text);
                let ch_col = if cfg.discrete {
                    c.dim
                } else if h.change_24h >= -0.005 {
                    c.good
                } else {
                    c.bad
                };
                ui.text(&ch_s, rect(right_r.x, r.y + 28.0, right_r.w, 15.0), 11.0, 600, ch_col);
                q.cut_right(8.0);

                // Left vector coin emblem.
                let ico = q.cut_left(34.0).center(32.0, 32.0);
                draw_coin_icon(ui, ico, &h.symbol);
                q.cut_left(10.0);

                // Token name + chain badge + quantity.
                ui.text(&h.name, rect(q.x, r.y + 9.0, q.w, 18.0), 13.5, 600, c.text);
                let sub = format!("{} · {}", format_qty(h.amount, &h.symbol, cfg.discrete), h.chain.label());
                ui.text(&sub, rect(q.x, r.y + 28.0, q.w, 15.0), 11.5, 400, c.dim);
            }
        }
        WalletTab::Activity => {
            for tx in visible_activity(st) {
                let r = a.cut_top(TX_ROW_H).inset(0.0, 2.5);
                glass_card(ui, r, 13.0, None);
                ui.spot(r, &tx.summary, 13.0, Act::Url(wallet::explorer_tx_url(tx.chain, &tx.hash)));
                let mut q = r.inset(12.0, 0.0);

                let d_col = match tx.incoming {
                    Some(true) => c.good,
                    Some(false) => c.bad,
                    None => c.text,
                };
                let delta_shown = if cfg.discrete { "••••".into() } else { tx.delta.clone() };
                let dw = ui.p.measure(&delta_shown, 12.5, 600).ceil() + 8.0;
                ui.text(&delta_shown, q.cut_right(dw), 12.5, 600, d_col);
                q.cut_right(8.0);

                let ico = q.cut_left(30.0).center(28.0, 28.0);
                ui.p.fill(ico, 14.0, d_col.alpha(0.18));
                let glyph = match tx.incoming {
                    Some(true) => g::ARROW_DOWN,
                    Some(false) => g::ARROW_UP,
                    None => g::GLOBE,
                };
                ui.p.icon(glyph, ico, 12.5, d_col);
                q.cut_left(10.0);

                ui.text(&tx.summary, rect(q.x, r.y + 8.0, q.w, 18.0), 13.0, 600, c.text);
                let st_txt = if tx.confirmed { loc("Confirmed", "Confirmé") } else { loc("Pending", "En attente") };
                ui.text(&format!("{} · {st_txt}", tx.chain.label()), rect(q.x, r.y + 27.0, q.w, 15.0), 11.0, 400, c.dim);
            }
        }
    }
}
