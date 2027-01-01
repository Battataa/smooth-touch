//! Multi-chain Watch-Only Apple Liquid Glass Wallet (macOS Tahoe / Apple Wallet × Family aesthetic).
//! Pure open-canvas glass: no opaque dark boxes or flat solid rectangles stamped over refraction.
//! Translucent specular-lit Apple Wallet passes, floating Apple-scale typography, whisper-thin
//! sparkline, hairline-separated open token rows, native ISO QR Receive sheet, and 1-click Privacy Mode.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::config::{WalletAccount, WalletChain, WalletCurrency};
use smooth_core::i18n::{language_code, tr};
use smooth_core::{rect, Rect};
use smooth_platform::wallet::{self, TokenHolding, TxItem};
use std::time::Instant;

const TOKEN_ROW_H: f32 = 58.0;
const TX_ROW_H: f32 = 56.0;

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
    (420.0, 568.0f32.min(ctx.h - 24.0))
}

/// Minimalist Apple-style monochrome vector wallet emblem for the taskbar island.
pub fn draw_wallet_mark(ui: &mut Ui, box_r: Rect, col: Color) {
    let (cx, cy) = (box_r.cx(), box_r.cy());
    let body = rect(cx - 8.0, cy - 5.2, 16.0, 11.2);
    ui.p.stroke(body, 3.2, 1.45, col);
    ui.p.fill(rect(cx - 5.4, cy - 7.5, 10.8, 1.35), 0.65, col.alpha(0.68));
    ui.p.circle(cx + 4.3, cy + 0.4, 1.4, col);
}

/// Whisper-thin translucent Liquid Glass pill (lets real background refraction breathe through).
fn glass_pill(ui: &Ui, r: Rect, radius: f32, tint: Option<Color>) {
    let c = ui.c;
    let base = if c.dark { Color::WHITE.alpha(0.08) } else { Color::BLACK.alpha(0.05) };
    ui.p.fill(r, radius, base);
    if let Some(t) = tint {
        ui.p.fill(r, radius, t.alpha(if c.dark { 0.16 } else { 0.12 }));
    }
    let rim = if c.dark { Color::WHITE.alpha(0.11) } else { Color::WHITE.alpha(0.45) };
    ui.p.stroke(r, radius, 0.75, rim);
}

/// Luminous translucent Apple Wallet glass pass (real tinted refraction, specular top sheen, never opaque plastic).
fn glass_pass(ui: &Ui, r: Rect, col: Color, selected: bool) {
    let c = ui.c;
    let top_a = if c.dark { 0.30 } else { 0.24 };
    let bot_a = if c.dark { 0.13 } else { 0.11 };
    let dark_base = if c.dark { rgb(0x0D1017).alpha(0.32) } else { Color::WHITE.alpha(0.42) };
    ui.p.fill(r, 20.0, dark_base);
    ui.p.fill_gradient(r, 20.0, &[(0.0, col.alpha(top_a)), (1.0, col.alpha(bot_a))], false);
    // Subtle top specular sheen catching light like physical frosted glass.
    let sheen = rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h * 0.42);
    ui.p.fill_gradient(sheen, 19.0, &[(0.0, Color::WHITE.alpha(if c.dark { 0.12 } else { 0.28 })), (1.0, Color::WHITE.alpha(0.0))], false);
    let edge = if selected {
        Color::WHITE.alpha(0.55)
    } else if c.dark {
        Color::WHITE.alpha(0.14)
    } else {
        Color::WHITE.alpha(0.50)
    };
    ui.p.stroke(r, 20.0, if selected { 1.4 } else { 0.85 }, edge);
}

/// Circular iOS 26 translucent glass icon button.
fn glass_circle_btn(ui: &mut Ui, r: Rect, glyph: char, tip: &str, active: bool, act: Act) {
    let c = ui.c;
    let bg = if active {
        c.accent.alpha(0.24)
    } else if c.dark {
        Color::WHITE.alpha(0.08)
    } else {
        Color::BLACK.alpha(0.05)
    };
    ui.p.fill(r, r.w * 0.5, bg);
    ui.p.stroke(r, r.w * 0.5, 0.75, if c.dark { Color::WHITE.alpha(0.10) } else { Color::WHITE.alpha(0.42) });
    ui.spot(r, tip, r.w * 0.5, act);
    ui.p.icon(glyph, r, 13.0, if active { c.accent } else { c.text.alpha(0.86) });
}

fn hairline(ui: &Ui, x: f32, y: f32, w: f32) {
    let col = if ui.c.dark { Color::WHITE.alpha(0.07) } else { Color::BLACK.alpha(0.06) };
    ui.p.fill(rect(x, y, w.max(0.0), 1.0), 0.0, col);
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

/// Draws authentic geometric Direct2D crypto coin emblems.
fn draw_coin_icon(ui: &mut Ui, r: Rect, symbol: &str) {
    let (cx, cy) = (r.cx(), r.cy());
    let rad = (r.w.min(r.h) * 0.5).min(17.0);
    match symbol.to_ascii_uppercase().as_str() {
        "SOL" | "MSOL" | "JITOSOL" => {
            ui.p.circle(cx, cy, rad, rgb(0x131622));
            let s = rad * 0.52;
            ui.p.fill_poly(&[(cx - s, cy - s * 0.55), (cx + s * 0.78, cy - s * 0.55), (cx + s, cy - s * 0.92), (cx - s * 0.78, cy - s * 0.92)], rgb(0x14F195));
            ui.p.fill_poly(&[(cx - s * 0.78, cy - s * 0.14), (cx + s, cy - s * 0.14), (cx + s * 0.78, cy + s * 0.22), (cx - s, cy + s * 0.22)], rgb(0x00D1FF));
            ui.p.fill_poly(&[(cx - s, cy + s * 0.88), (cx + s * 0.78, cy + s * 0.88), (cx + s, cy + s * 0.50), (cx - s * 0.78, cy + s * 0.50)], rgb(0x9945FF));
        }
        "ETH" | "WETH" | "BASE" | "ARB" | "OP" => {
            let bg = match symbol.to_ascii_uppercase().as_str() {
                "BASE" => rgb(0x0052FF),
                "ARB" => rgb(0x28A0F0),
                "OP" => rgb(0xFF0420),
                _ => rgb(0x627EEA).alpha(0.24),
            };
            ui.p.circle(cx, cy, rad, bg);
            if matches!(symbol.to_ascii_uppercase().as_str(), "ETH" | "WETH") {
                let s = rad * 0.62;
                ui.p.fill_poly(&[(cx, cy - s), (cx + s * 0.62, cy + s * 0.05), (cx, cy + s * 0.36), (cx - s * 0.62, cy + s * 0.05)], rgb(0x8FA8FF));
                ui.p.fill_poly(&[(cx, cy - s), (cx + s * 0.62, cy + s * 0.05), (cx, cy + s * 0.36)], Color::WHITE.alpha(0.92));
                ui.p.fill_poly(&[(cx, cy + s * 0.52), (cx + s * 0.60, cy + s * 0.22), (cx, cy + s)], rgb(0xA6BAFF));
                ui.p.fill_poly(&[(cx, cy + s * 0.52), (cx - s * 0.60, cy + s * 0.22), (cx, cy + s)], rgb(0x627EEA));
            } else {
                let lbl = if symbol.eq_ignore_ascii_case("BASE") {
                    "B"
                } else if symbol.eq_ignore_ascii_case("ARB") {
                    "A"
                } else {
                    "OP"
                };
                ui.center(lbl, r, 12.5, 700, Color::WHITE);
            }
        }
        "BTC" | "WBTC" => {
            ui.p.circle(cx, cy, rad, rgb(0xF7931A));
            ui.center("₿", r, 15.5, 700, Color::WHITE);
        }
        "USDC" => {
            ui.p.circle(cx, cy, rad, rgb(0x2775CA));
            ui.p.ring(cx, cy, rad * 0.72, 1.15, 1.0, Color::WHITE.alpha(0.55), Color::BLACK.alpha(0.0));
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

fn draw_sparkline(ui: &Ui, r: Rect, pts: &[f32], col: Color, progress: f32) {
    if pts.len() < 2 {
        return;
    }
    let min = pts.iter().copied().fold(f32::INFINITY, f32::min);
    let max = pts.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(1e-4);
    let pad_y = 4.0;
    let h = (r.h - pad_y * 2.0).max(8.0);
    let step = r.w / (pts.len() - 1) as f32;

    let all: Vec<(f32, f32)> = pts.iter().enumerate().map(|(i, &v)| (r.x + i as f32 * step, r.bottom() - pad_y - ((v - min) / span) * h)).collect();
    let p = progress.clamp(0.05, 1.0);
    let segs = (all.len() - 1) as f32;
    let fidx = p * segs;
    let last_i = (fidx.floor() as usize).min(all.len() - 2);
    let frac = fidx - last_i as f32;
    let mut coords: Vec<(f32, f32)> = all[..=last_i].to_vec();
    let a = all[last_i];
    let b = all[last_i + 1];
    coords.push((a.0 + (b.0 - a.0) * frac, a.1 + (b.1 - a.1) * frac));

    // Whisper-subtle translucent curve glow (no heavy opaque fill).
    let mut area = Vec::with_capacity(coords.len() + 2);
    area.push((r.x, r.bottom()));
    area.extend_from_slice(&coords);
    if let Some(&(lx, _)) = coords.last() {
        area.push((lx, r.bottom()));
    }
    ui.p.fill_poly(&area, col.alpha(if ui.c.dark { 0.065 } else { 0.055 }));
    ui.p.polyline(&coords, 3.6, col.alpha(0.18), false);
    ui.p.polyline(&coords, 1.65, col, false);
    if let Some(&(lx, ly)) = coords.last() {
        ui.p.circle(lx, ly, 4.4, col.alpha(0.25));
        ui.p.circle(lx, ly, 2.2, col);
    }
}

fn draw_qr(ui: &Ui, card: Rect, text: &str) {
    ui.p.fill(card, 22.0, Color::WHITE);
    let Some(qr) = smooth_core::qr::code(text) else {
        ui.center("QR unavailable", card, 12.0, 500, rgb(0x111827));
        return;
    };
    let quiet = 16.0;
    let inner = card.inset(quiet, quiet);
    let cell = (inner.w.min(inner.h) / qr.size as f32).floor().max(2.0);
    let total = cell * qr.size as f32;
    let ox = inner.cx() - total * 0.5;
    let oy = inner.cy() - total * 0.5;
    let ink = rgb(0x0E1117);
    let rad = (cell * 0.30).min(1.8);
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
    let st = ui.st;
    let a = ui.p.area().inset(16.0, 14.0);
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

    // 1. Ultra-clean Apple floating header directly on Liquid Glass.
    let mut top = a.cut_top(32.0);
    glass_circle_btn(ui, top.cut_right(28.0).center(28.0, 28.0), g::REFRESH, tr("Refresh"), false, Act::WalletRefresh);
    top.cut_right(6.0);
    glass_circle_btn(ui, top.cut_right(28.0).center(28.0, 28.0), g::LOCK, loc("Privacy mode", "Mode discret"), cfg.discrete, Act::WalletDiscrete);
    top.cut_right(6.0);

    let cur_lbl = cfg.currency.symbol();
    let cur_r = top.cut_right(28.0).center(28.0, 28.0);
    glass_pill(ui, cur_r, 14.0, None);
    ui.spot(cur_r, loc("Switch EUR / USD", "Basculer EUR / USD"), 14.0, Act::WalletCurrency);
    ui.center(cur_lbl, cur_r, 12.5, 600, c.text.alpha(0.86));
    top.cut_right(10.0);

    // Floating Family-style wallet selector (no chunky dark box).
    let single = cfg.wallets.len() == 1;
    let shown_acc = active_wallet(st).or_else(|| single.then(|| &cfg.wallets[0]));
    let (w_name, w_sym, w_col) = match shown_acc {
        Some(w) => (format!("{}  ▾", w.name), w.chain.short(), rgb(if w.color != 0 { w.color } else { w.chain.default_color() })),
        None => (format!("{}  ▾", loc("All Wallets", "Tous")), "ALL", rgb(0x6366F1)),
    };
    let nw = (ui.p.measure(&w_name, 13.5, 600).ceil() + 34.0).clamp(96.0, top.w.max(96.0));
    let sel_r = top.cut_left(nw).center(nw, 30.0);
    ui.spot(sel_r, loc("Switch wallet", "Changer de wallet"), 15.0, Act::WalletView(WalletView::Wallets));
    let mut sq = sel_r;
    let ico_r = sq.cut_left(24.0).center(22.0, 22.0);
    if w_sym == "ALL" {
        ui.p.circle(ico_r.cx(), ico_r.cy(), 10.5, w_col.alpha(0.28));
        draw_wallet_mark(ui, ico_r, c.text);
    } else {
        draw_coin_icon(ui, ico_r, w_sym);
    }
    sq.cut_left(7.0);
    ui.text(&w_name, sq, 13.5, 600, c.text);

    a.cut_top(16.0);

    // 2. Pure Apple Typography Hero Balance directly on glass (animated count-up / morph).
    let now = Instant::now();
    let reveal = st.wallet.reveal_progress(now);
    let (total, ch_val, ch_pct) = st.wallet.portfolio.total(cfg.currency, cfg.active.as_deref());
    let shown_total = st.wallet.display_balance(total, now);
    let up = ch_pct >= -0.005;
    let trend_col = if up { c.good } else { c.bad };

    let bal_str = format_fiat(shown_total, cfg.currency, cfg.discrete);
    let lift = (1.0 - reveal) * 5.0;
    let bal_r = a.cut_top(44.0);
    ui.center(&bal_str, rect(bal_r.x, bal_r.y + lift, bal_r.w, bal_r.h), 36.0, 700, c.text.alpha(0.35 + 0.65 * reveal));
    a.cut_top(2.0);

    let delta_row = a.cut_top(22.0);
    if cfg.discrete {
        let pill = delta_row.center(112.0, 20.0);
        glass_pill(ui, pill, 10.0, None);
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
        let pr = rect(sx + aw + 8.0, delta_row.y + 1.0, pw, 20.0);
        ui.p.fill(pr, 10.0, trend_col.alpha(if c.dark { 0.18 } else { 0.14 }));
        ui.center(&pct_str, pr, 11.5, 600, trend_col);
    }
    a.cut_top(8.0);

    if !cfg.discrete && st.wallet.portfolio.sparkline.len() >= 2 {
        let spark_r = a.cut_top(36.0).inset(4.0, 1.0);
        draw_sparkline(ui, spark_r, &st.wallet.portfolio.sparkline, trend_col, reveal);
        a.cut_top(12.0);
    } else {
        a.cut_top(10.0);
    }

    // 3. Sleek translucent iOS 26 Liquid Glass Action Capsules (Receive | Wallets).
    let act_row = a.cut_top(38.0);
    let cols = act_row.columns(2, 10.0);
    for (r, glyph, lbl, view) in [(cols[0], g::ARROW_DOWN, loc("Receive", "Recevoir"), WalletView::Receive), (cols[1], g::FOLDER, loc("Wallets", "Wallets"), WalletView::Wallets)] {
        glass_pill(ui, r, 19.0, None);
        ui.spot(r, lbl, 19.0, Act::WalletView(view));
        let tw = ui.p.measure(lbl, 13.0, 600).ceil();
        let content_w = 18.0 + tw;
        let sx = r.cx() - content_w * 0.5;
        ui.p.icon(glyph, rect(sx, r.y, 16.0, r.h), 12.5, c.text.alpha(0.86));
        ui.text(lbl, rect(sx + 19.0, r.y, tw + 4.0, r.h), 13.0, 600, c.text);
    }
    a.cut_top(14.0);

    // 4. Family Wallet signature underline tabs with smooth 120 Hz sliding indicator.
    let tab_row = a.cut_top(30.0);
    let tcols = tab_row.columns(2, 0.0);
    for (r, lbl, tab) in [(tcols[0], "Tokens", WalletTab::Tokens), (tcols[1], loc("Activity", "Activité"), WalletTab::Activity)] {
        let on = st.wallet.tab == tab;
        ui.spot(r, lbl, 8.0, Act::WalletTab(tab));
        ui.center(lbl, rect(r.x, r.y, r.w, r.h - 3.0), 13.0, if on { 600 } else { 500 }, if on { c.text } else { c.dim });
    }
    let tp = st.wallet.tab_progress(now);
    let ind_w = 78.0;
    let cx = tcols[0].cx() + (tcols[1].cx() - tcols[0].cx()) * tp;
    ui.p.fill(rect(cx - ind_w * 0.5, tab_row.bottom() - 2.0, ind_w, 2.0), 1.0, c.text);
    hairline(ui, a.x, tab_row.bottom() - 0.5, a.w);
    a.cut_top(4.0);

    // 5. Open-canvas Token / Activity list.
    match st.wallet.tab {
        WalletTab::Tokens => {
            let items = visible_holdings(st);
            if items.is_empty() {
                let msg = if st.wallet.loading { loc("Syncing balances…", "Synchronisation…") } else { loc("No token balances found", "Aucun solde détecté") };
                ui.empty(a, g::GLOBE, msg, loc("Watch-only · Public RPC", "Lecture seule · RPC public"));
            } else {
                ui.out.body = Some((a, items.len() as f32 * TOKEN_ROW_H));
            }
        }
        WalletTab::Activity => {
            let items = visible_activity(st);
            if items.is_empty() {
                let msg = if st.wallet.loading { loc("Loading activity…", "Chargement…") } else { loc("No recent activity", "Aucune activité récente") };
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
    glass_circle_btn(ui, top.cut_left(28.0).center(28.0, 28.0), g::BACK, loc("Back", "Retour"), false, Act::WalletView(WalletView::Home));
    ui.center(loc("Receive", "Recevoir"), rect(a.x, top.y, a.w, top.h), 14.5, 600, c.text);
    a.cut_top(14.0);

    let Some(w) = active_wallet(st).or_else(|| st.cfg.wallet.wallets.first()) else {
        ui.empty(a, g::GLOBE, loc("No wallet added", "Aucun wallet ajouté"), "");
        return;
    };

    if st.cfg.wallet.wallets.len() > 1 {
        let mut strip = a.cut_top(28.0);
        for acc in st.cfg.wallet.wallets.iter().take(4) {
            let on = acc.id == w.id;
            let lbl = format!("{} · {}", acc.name, acc.chain.short());
            let lw = (ui.p.measure(&lbl, 11.0, 600).ceil() + 18.0).clamp(64.0, 124.0);
            if strip.w < lw {
                break;
            }
            let r = strip.cut_left(lw).center(lw, 24.0);
            strip.cut_left(6.0);
            let col = rgb(if acc.color != 0 { acc.color } else { acc.chain.default_color() });
            glass_pill(ui, r, 12.0, on.then_some(col));
            ui.spot(r, &acc.name, 12.0, Act::WalletSelect(Some(acc.id.clone())));
            ui.center(&lbl, r, 11.0, 600, if on { c.text } else { c.dim });
        }
        a.cut_top(14.0);
    }

    // Crisp pure-white Apple Pay / Family QR card.
    let qr_box = a.cut_top(212.0).center(212.0, 212.0);
    draw_qr(ui, qr_box, &w.address);
    a.cut_top(16.0);

    let w_col = rgb(if w.color != 0 { w.color } else { w.chain.default_color() });
    let chip_txt = format!("{} · {}", w.name, w.chain.label());
    let cw = (ui.p.measure(&chip_txt, 12.0, 600).ceil() + 22.0).min(a.w);
    let chip = a.cut_top(24.0).center(cw, 24.0);
    glass_pill(ui, chip, 12.0, Some(w_col));
    ui.center(&chip_txt, chip, 12.0, 600, c.text);
    a.cut_top(12.0);

    let addr_card = a.cut_top(42.0);
    glass_pill(ui, addr_card, 13.0, None);
    ui.center(&w.address, addr_card.inset(12.0, 4.0), 11.0, 500, c.text.alpha(0.78));
    a.cut_top(14.0);

    let btns = a.cut_top(38.0);
    let cols = btns.columns(2, 10.0);
    let copy_lbl = loc("Copy address", "Copier l'adresse");
    glass_pill(ui, cols[0], 19.0, Some(c.accent));
    ui.spot(cols[0], copy_lbl, 19.0, Act::WalletCopyAddr(w.address.clone()));
    ui.center(copy_lbl, cols[0], 13.0, 600, c.text);

    let exp_lbl = loc("Explorer", "Explorateur");
    glass_pill(ui, cols[1], 19.0, None);
    ui.spot(cols[1], exp_lbl, 19.0, Act::Url(wallet::explorer_addr_url(w.chain, &w.address)));
    ui.center(exp_lbl, cols[1], 13.0, 600, c.text.alpha(0.88));

    let foot = a.cut_bottom(18.0);
    ui.center(loc("Watch-only · Zero private keys", "Lecture seule · Zéro clé privée"), foot, 11.0, 400, c.faint);
}

fn draw_wallets(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let cfg = &st.cfg.wallet;

    // Minimalist Apple top bar: circular `<` back, centered title, circular `+` / `×`.
    let mut top = a.cut_top(32.0);
    if !cfg.wallets.is_empty() {
        glass_circle_btn(ui, top.cut_left(28.0).center(28.0, 28.0), g::BACK, loc("Back", "Retour"), false, Act::WalletView(WalletView::Home));
    }
    glass_circle_btn(
        ui,
        top.cut_right(28.0).center(28.0, 28.0),
        if st.wallet.adding { g::CLOSE } else { g::ADD },
        if st.wallet.adding { loc("Close", "Fermer") } else { loc("Add wallet", "Ajouter un wallet") },
        st.wallet.adding,
        Act::WalletAddToggle(!st.wallet.adding),
    );
    ui.center(loc("Wallets", "Wallets"), rect(a.x + 40.0, top.y, a.w - 80.0, top.h), 15.0, 600, c.text);
    a.cut_top(14.0);

    if st.wallet.adding || cfg.wallets.is_empty() {
        draw_add_form(ui, a);
        return;
    }

    // Unified "All Wallets" glass strip (only shown when user has 2+ wallets — zero clutter with 1!).
    if cfg.wallets.len() > 1 {
        let all_r = a.cut_top(54.0);
        let all_on = cfg.active.is_none();
        glass_pill(ui, all_r, 16.0, all_on.then_some(c.accent));
        ui.spot(all_r, loc("All Wallets", "Tous les wallets"), 16.0, Act::WalletSelect(None));
        let mut aq = all_r.inset(14.0, 0.0);
        let (tot, _, _) = st.wallet.portfolio.total(cfg.currency, None);
        let tot_s = format_fiat(tot, cfg.currency, cfg.discrete);
        let tw = ui.p.measure(&tot_s, 14.0, 600).ceil() + 4.0;
        ui.text(&tot_s, rect(aq.right() - tw, all_r.y, tw, all_r.h), 14.0, 600, c.text);
        aq.cut_right(tw + 6.0);
        if all_on {
            ui.p.icon(g::CHECK, aq.cut_right(20.0), 13.0, c.accent);
        }
        ui.text(loc("All Wallets", "Tous les wallets"), rect(aq.x, all_r.y + 9.0, aq.w, 18.0), 13.5, 600, c.text);
        let sub = format!("{} wallets · Multi-chain", cfg.wallets.len());
        ui.text(&sub, rect(aq.x, all_r.y + 28.0, aq.w, 15.0), 11.5, 400, c.dim);
        a.cut_top(12.0);
    }

    // Full-width luminous Apple Wallet Liquid Glass Passes (staggered glide-in animation).
    let reveal = st.wallet.reveal_progress(Instant::now());
    for (idx, acc) in cfg.wallets.iter().enumerate() {
        let slot = a.cut_top(88.0);
        let stagger = ((reveal - idx as f32 * 0.08) / (1.0 - idx as f32 * 0.08).max(0.25)).clamp(0.0, 1.0);
        let glide = (1.0 - stagger) * 10.0;
        let r = rect(slot.x, slot.y + glide, slot.w, slot.h);
        let col = rgb(if acc.color != 0 { acc.color } else { acc.chain.default_color() });
        let selected = cfg.active.as_deref() == Some(acc.id.as_str()) || cfg.wallets.len() == 1;
        glass_pass(ui, r, col, selected);

        // Subtle circular remove button at top-right.
        let del = rect(r.right() - 32.0, r.y + 12.0, 20.0, 20.0);
        ui.p.fill(del, 10.0, Color::WHITE.alpha(0.10));
        ui.spot(del, tr("Remove"), 10.0, Act::WalletRemove(acc.id.clone()));
        ui.p.icon(g::CLOSE, del, 9.0, c.text.alpha(0.65));

        // Clicking anywhere else on the pass selects it.
        ui.spot(rect(r.x, r.y, r.w - 38.0, r.h), &acc.name, 20.0, Act::WalletSelect(Some(acc.id.clone())));

        let mut pq = r.inset(16.0, 14.0);
        // Left coin emblem.
        let ico = pq.cut_left(38.0).center(34.0, 34.0);
        draw_coin_icon(ui, ico, acc.chain.short());
        pq.cut_left(12.0);

        // Right-aligned live balance & native quantity.
        let (bal_txt, nat_txt) = st.wallet.portfolio.by_wallet.get(&acc.id).map_or_else(
            || (format_fiat(0.0, cfg.currency, cfg.discrete), acc.chain.label().to_string()),
            |b| {
                let v = match cfg.currency {
                    WalletCurrency::Eur => b.total_eur,
                    WalletCurrency::Usd => b.total_usd,
                };
                (format_fiat(v, cfg.currency, cfg.discrete), format_qty(b.native_amount, &b.native_symbol, cfg.discrete))
            },
        );
        let bw = ui.p.measure(&bal_txt, 15.0, 700).ceil() + 2.0;
        let nw = ui.p.measure(&nat_txt, 11.5, 500).ceil() + 2.0;
        let right_edge = r.right() - 16.0;
        ui.text(&bal_txt, rect(right_edge - bw, r.bottom() - 42.0, bw, 20.0), 15.0, 700, c.text);
        ui.text(&nat_txt, rect(right_edge - nw, r.bottom() - 23.0, nw, 15.0), 11.5, 500, c.text.alpha(0.68));

        // Left title + network + truncated address.
        ui.text(&acc.name, rect(pq.x, r.y + 16.0, pq.w - bw - 8.0, 20.0), 15.0, 600, c.text);
        ui.text(acc.chain.label(), rect(pq.x, r.y + 37.0, pq.w - bw - 8.0, 15.0), 11.5, 500, c.text.alpha(0.70));
        ui.text(&wallet::short_address(&acc.address), rect(pq.x, r.y + 56.0, pq.w - bw - 8.0, 15.0), 11.0, 400, c.text.alpha(0.48));

        a.cut_top(10.0);
    }

    let foot = a.cut_bottom(18.0);
    ui.center(loc("Watch-only · Tap a pass to focus or + to add", "Lecture seule · Clique un pass ou + pour ajouter"), foot, 11.0, 400, c.faint);
}

fn draw_empty_onboarding(ui: &mut Ui, mut a: Rect) {
    let (_, c) = (ui.st, ui.c);
    let head = a.cut_top(76.0);
    let ico = head.center(48.0, 48.0);
    glass_pill(ui, ico, 16.0, Some(c.accent));
    draw_wallet_mark(ui, ico, c.text);
    ui.center(loc("Wallet", "Wallet"), a.cut_top(26.0), 20.0, 700, c.text);
    ui.center(loc("Watch-only multi-chain · Zero private keys", "Multi-chaîne lecture seule · Zéro clé privée"), a.cut_top(18.0), 12.0, 400, c.dim);
    a.cut_top(16.0);
    draw_add_form(ui, a);
}

fn draw_add_form(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let card = a.cut_top(314.0);
    glass_pill(ui, card, 18.0, None);
    let mut q = card.inset(16.0, 16.0);

    ui.text(loc("Add public address", "Ajouter une adresse publique"), q.cut_top(20.0), 14.0, 600, c.text);
    ui.text(loc("Public address only — never a seed phrase.", "Adresse publique uniquement — jamais de seed phrase."), q.cut_top(16.0), 11.5, 400, c.dim);
    q.cut_top(12.0);

    ui.text(loc("Name", "Nom"), q.cut_top(16.0), 11.5, 600, c.dim);
    q.cut_top(4.0);
    ui.field(q.cut_top(34.0), Field::WalletName, loc("Phantom, Ledger, Main…", "Phantom, Ledger, Principal…"), None, 12.5);
    q.cut_top(10.0);

    ui.text(loc("Public address (SOL · 0x… · bc1…)", "Adresse publique (SOL · 0x… · bc1…)"), q.cut_top(16.0), 11.5, 600, c.dim);
    q.cut_top(4.0);
    ui.field(q.cut_top(34.0), Field::WalletAddr, "0x…  ·  bc1…  ·  Solana", None, 12.0);
    q.cut_top(12.0);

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
        glass_pill(ui, r, 12.0, on.then_some(col));
        ui.spot(r, ch.label(), 12.0, Act::WalletDraftChain(ch));
        ui.center(lbl, r, 10.5, 600, if on { c.text } else { c.dim });
    }
    q.cut_top(12.0);

    let mut foot = q.cut_top(34.0);
    let save_lbl = loc("Add", "Ajouter");
    let sw = (ui.p.measure(save_lbl, 13.0, 600).ceil() + 34.0).clamp(88.0, 126.0);
    let sb = foot.cut_right(sw);
    glass_pill(ui, sb, 17.0, Some(c.accent));
    ui.spot(sb, save_lbl, 17.0, Act::WalletAddSubmit);
    ui.center(save_lbl, sb, 13.0, 600, c.text);

    for &hex in FAMILY_COLORS {
        let r = foot.cut_left(24.0).center(20.0, 20.0);
        foot.cut_left(4.0);
        ui.p.circle(r.cx(), r.cy(), 8.0, rgb(hex));
        if st.wallet.draft_color == hex {
            ui.p.ring(r.cx(), r.cy(), 10.2, 1.4, 1.0, c.text, Color::BLACK.alpha(0.0));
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
            let items = visible_holdings(st);
            let total = items.len();
            for (idx, h) in items.into_iter().enumerate() {
                let r = a.cut_top(TOKEN_ROW_H);
                let mut q = r.inset(6.0, 0.0);

                if let Some(acc) = st.cfg.wallet.wallets.iter().find(|w| w.id == h.wallet_id) {
                    ui.spot(r, &h.name, 12.0, Act::Url(wallet::explorer_addr_url(acc.chain, &acc.address)));
                }

                // Razor-sharp right-aligned fiat value + 24h change (flush right like Apple Stocks / Family).
                let val_s = format_fiat(h.value(cfg.currency), cfg.currency, cfg.discrete);
                let ch_s = if cfg.discrete { "•••".into() } else { format!("{}{:.2}%", if h.change_24h >= 0.0 { "+" } else { "" }, h.change_24h) };
                let vw = ui.p.measure(&val_s, 13.5, 600).ceil() + 2.0;
                let chw = ui.p.measure(&ch_s, 11.5, 600).ceil() + 2.0;
                let rw = vw.max(chw) + 4.0;
                let right_r = q.cut_right(rw);
                ui.text(&val_s, rect(right_r.right() - vw, r.y + 11.0, vw, 18.0), 13.5, 600, c.text);
                let ch_col = if cfg.discrete {
                    c.dim
                } else if h.change_24h >= -0.005 {
                    c.good
                } else {
                    c.bad
                };
                ui.text(&ch_s, rect(right_r.right() - chw, r.y + 30.0, chw, 15.0), 11.5, 600, ch_col);
                q.cut_right(8.0);

                let ico = q.cut_left(36.0).center(34.0, 34.0);
                draw_coin_icon(ui, ico, &h.symbol);
                q.cut_left(12.0);

                ui.text(&h.name, rect(q.x, r.y + 11.0, q.w, 18.0), 14.0, 600, c.text);
                let sub = format!("{} · {}", format_qty(h.amount, &h.symbol, cfg.discrete), h.chain.label());
                ui.text(&sub, rect(q.x, r.y + 30.0, q.w, 15.0), 11.5, 400, c.dim);

                if idx + 1 < total {
                    hairline(ui, q.x, r.bottom() - 0.5, r.right() - q.x - 6.0);
                }
            }
        }
        WalletTab::Activity => {
            let items = visible_activity(st);
            let total = items.len();
            for (idx, tx) in items.into_iter().enumerate() {
                let r = a.cut_top(TX_ROW_H);
                ui.spot(r, &tx.summary, 12.0, Act::Url(wallet::explorer_tx_url(tx.chain, &tx.hash)));
                let mut q = r.inset(6.0, 0.0);

                let d_col = match tx.incoming {
                    Some(true) => c.good,
                    Some(false) => c.bad,
                    None => c.text,
                };
                let delta_shown = if cfg.discrete { "••••".into() } else { tx.delta.clone() };
                let dw = ui.p.measure(&delta_shown, 13.0, 600).ceil() + 2.0;
                ui.text(&delta_shown, rect(q.right() - dw, r.y, dw, r.h), 13.0, 600, d_col);
                q.cut_right(dw + 8.0);

                let ico = q.cut_left(32.0).center(30.0, 30.0);
                ui.p.fill(ico, 15.0, d_col.alpha(0.14));
                let glyph = match tx.incoming {
                    Some(true) => g::ARROW_DOWN,
                    Some(false) => g::ARROW_UP,
                    None => g::GLOBE,
                };
                ui.p.icon(glyph, ico, 12.5, d_col);
                q.cut_left(12.0);

                ui.text(&tx.summary, rect(q.x, r.y + 10.0, q.w, 18.0), 13.5, 600, c.text);
                let st_txt = if tx.confirmed { loc("Confirmed", "Confirmé") } else { loc("Pending", "En attente") };
                ui.text(&format!("{} · {st_txt}", tx.chain.label()), rect(q.x, r.y + 29.0, q.w, 15.0), 11.5, 400, c.dim);

                if idx + 1 < total {
                    hairline(ui, q.x, r.bottom() - 0.5, r.right() - q.x - 6.0);
                }
            }
        }
    }
}
