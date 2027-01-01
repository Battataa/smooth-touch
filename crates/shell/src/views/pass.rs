//! Zero-storage Liquid Glass Password Manager island (Apple Passwords aesthetic).
//! Delegates decryption & authentication solely to official local CLIs (`pass-cli`, `np`, `dcli`,
//! `op`, `bw`, `keepassxc-cli`), fetches secrets strictly on click via Windows' private clipboard
//! (excluded from `Win+V` & Cloud Sync, auto-cleared after 20s), and purges volatile RAM on close.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::{language_code, tr};
use smooth_core::{rect, Rect};
use smooth_platform::pass::{self, Item, SecretKind, VaultStatus};
use std::time::Instant;

const ROW_H: f32 = 52.0;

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
    (448.0, 560.0f32.min(ctx.h - 24.0))
}

/// Minimalist monochrome vector key-in-ring mark for the taskbar island and header badge.
pub fn draw_pass_mark(ui: &mut Ui, box_r: Rect, col: Color) {
    let (cx, cy) = (box_r.cx(), box_r.cy());
    ui.p.ring(cx - 2.6, cy, 3.6, 1.45, 1.0, col, Color::BLACK.alpha(0.0));
    ui.p.fill(rect(cx + 0.8, cy - 0.75, 6.2, 1.5), 0.75, col);
    ui.p.fill(rect(cx + 4.4, cy + 0.5, 1.4, 2.3), 0.6, col);
    ui.p.fill(rect(cx + 2.2, cy + 0.5, 1.4, 1.7), 0.6, col);
}

fn glass_card(ui: &Ui, r: Rect, radius: f32, tint: Option<Color>) {
    let c = ui.c;
    let bg = if c.dark { rgb(0x14161D).alpha(0.56) } else { Color::WHITE.alpha(0.66) };
    ui.p.fill(r, radius, bg);
    if let Some(t) = tint {
        ui.p.fill(r, radius, t.alpha(if c.dark { 0.14 } else { 0.10 }));
    }
}

pub fn detail(st: &State) -> String {
    if let Some((_, ref lbl, until)) = st.pass.copied {
        let secs = until.saturating_duration_since(Instant::now()).as_secs();
        if secs > 0 {
            return format!("{lbl} ({secs}s)");
        }
    }
    match st.pass.snap.status {
        VaultStatus::Ready => format!("{} {}", st.pass.snap.items.len(), loc("items", "éléments")),
        VaultStatus::Locked => loc("Locked", "Verrouillé").into(),
        VaultStatus::NoCli => loc("Generator", "Générateur").into(),
    }
}

pub fn first_match(st: &State) -> Option<usize> {
    filtered_indices(st).into_iter().next()
}

fn filtered_indices(st: &State) -> Vec<usize> {
    let q = st.draft(Field::Pass).trim().to_ascii_lowercase();
    let items = &st.pass.snap.items;
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let mut hits: Vec<(i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| {
            let t = it.title.to_ascii_lowercase();
            let u = it.username.to_ascii_lowercase();
            let d = it.url.to_ascii_lowercase();
            let v = it.vault_name.to_ascii_lowercase();
            let score = if t == q {
                1000
            } else if t.starts_with(&q) {
                700
            } else if t.contains(&q) {
                500
            } else if u.contains(&q) || d.contains(&q) {
                350
            } else if v.contains(&q) {
                200
            } else {
                smooth_core::search::score(&q, &it.title)?
            };
            Some((score, i))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| items[a.1].title.cmp(&items[b.1].title)));
    hits.into_iter().map(|(_, i)| i).collect()
}

fn domain_initial(it: &Item) -> String {
    it.title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "K".into())
}

fn badge_tint(it: &Item) -> Color {
    let h = it.title.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    const PALETTE: &[u32] = &[0x6C5CE7, 0x0A84FF, 0x30D158, 0xFF9F0A, 0xBF5AF2, 0x64D2FF, 0xFF375F, 0x5E5CE6];
    rgb(PALETTE[(h as usize) % PALETTE.len()])
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(14.0, 14.0);
    let mgr = st.pass.snap.manager;
    let ready = st.pass.snap.status == VaultStatus::Ready;

    // 1. Floating Header Capsule (Manager emblem, status, provider switcher, refresh & lock/wipe).
    let head = a.cut_top(48.0);
    glass_card(ui, head, 14.0, ready.then_some(c.good));
    let mut hq = head.inset(12.0, 7.0);

    if ready {
        ui.icon_button(hq.cut_right(28.0).center(26.0, 26.0), g::LOCK, loc("Lock & wipe RAM", "Verrouiller et purger la RAM"), Act::PassLock);
        hq.cut_right(4.0);
    }
    if st.pass.tab == PassTab::Vault {
        ui.icon_button(hq.cut_right(28.0).center(26.0, 26.0), g::REFRESH, tr("Refresh"), Act::PassRefresh);
        hq.cut_right(6.0);
    }
    if st.pass.snap.managers.len() > 1 {
        let cur = st.pass.snap.managers.iter().position(|&m| m == mgr).unwrap_or(0);
        let next = st.pass.snap.managers[(cur + 1) % st.pass.snap.managers.len()];
        let pill_txt = format!("{} ⇄", mgr.label());
        let pw = (ui.p.measure(&pill_txt, 11.0, 600).ceil() + 18.0).clamp(74.0, 120.0);
        let pr = hq.cut_right(pw).center(pw, 24.0);
        hq.cut_right(6.0);
        ui.p.fill(pr, 12.0, c.well);
        let tip = format!("{} {}", loc("Switch to", "Passer à"), next.label());
        ui.spot(pr, &tip, 12.0, Act::PassManager(next));
        ui.center(&pill_txt, pr, 11.0, 600, c.dim);
    }

    let badge = hq.cut_left(30.0).center(28.0, 28.0);
    let badge_col = if ready { c.good } else { c.accent };
    ui.p.fill(badge, 14.0, badge_col.alpha(if ready { 0.22 } else { 0.16 }));
    draw_pass_mark(ui, badge, badge_col);
    hq.cut_left(10.0);

    ui.text(mgr.label(), rect(hq.x, hq.y + 1.0, hq.w, 18.0), 13.5, 600, c.text);
    let sub = if st.pass.loading {
        loc("Syncing via official CLI…", "Synchronisation via CLI officiel…").into()
    } else if ready {
        if st.pass.snap.account.is_empty() {
            format!("{} · {}", loc("Zero storage", "Zéro stockage"), mgr.cli_name())
        } else {
            format!("{} · {}", st.pass.snap.account, loc("Zero storage", "Zéro stockage"))
        }
    } else if st.pass.snap.status == VaultStatus::Locked {
        format!("{} · {}", loc("Sign in via terminal", "Connexion via terminal"), mgr.cli_name())
    } else {
        loc("Local CSPRNG generator · Zero storage", "Générateur local · Zéro stockage").into()
    };
    ui.text(&sub, rect(hq.x, hq.y + 19.0, hq.w, 14.5), 11.0, 400, if ready { c.good } else { c.dim });

    a.cut_top(10.0);

    // 2. Segmented tab control (Vault | Generator).
    let seg_r = a.cut_top(30.0);
    let seg_bg = if c.dark { rgb(0x14161D).alpha(0.50) } else { Color::WHITE.alpha(0.60) };
    ui.p.fill(seg_r, 15.0, seg_bg);
    let tabs = [
        (loc("Vault", "Coffre").to_string(), st.pass.tab == PassTab::Vault, Act::PassTab(PassTab::Vault)),
        (loc("Generator", "Générateur").to_string(), st.pass.tab == PassTab::Generator, Act::PassTab(PassTab::Generator)),
    ];
    ui.segments(seg_r, &tabs);
    a.cut_top(10.0);

    // 3. Active private clipboard countdown banner (only while a secret is in clipboard).
    if let Some((_, ref lbl, until)) = st.pass.copied {
        let secs = until.saturating_duration_since(Instant::now()).as_secs();
        if secs > 0 {
            let bar = a.cut_top(34.0);
            glass_card(ui, bar, 11.0, Some(c.good));
            let mut bq = bar.inset(10.0, 0.0);
            let clr_lbl = loc("Clear", "Effacer");
            let cw = (ui.p.measure(clr_lbl, 11.0, 600).ceil() + 16.0).max(52.0);
            let cb = bq.cut_right(cw).center(cw, 22.0);
            ui.p.fill(cb, 11.0, c.well);
            ui.spot(cb, clr_lbl, 11.0, Act::PassClearClip);
            ui.center(clr_lbl, cb, 11.0, 600, c.text);
            bq.cut_right(6.0);
            ui.p.icon(g::SHIELD, bq.cut_left(16.0), 12.0, c.good);
            bq.cut_left(6.0);
            let msg = if is_fr() { format!("{lbl} copié · hors Win+V · effacé dans {secs}s") } else { format!("{lbl} copied · hidden from Win+V · clears in {secs}s") };
            ui.text(&msg, bq, 11.5, 500, c.text);
            a.cut_top(8.0);
        }
    }

    // 4. Active tab body.
    match st.pass.tab {
        PassTab::Vault => draw_vault_tab(ui, a),
        PassTab::Generator => draw_generator_tab(ui, a),
    }
}

fn draw_vault_tab(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mgr = st.pass.snap.manager;

    match st.pass.snap.status {
        VaultStatus::Ready => {
            let sr = a.cut_top(34.0);
            ui.field(sr, Field::Pass, loc("Search sites, emails, vaults…", "Rechercher un site, email, coffre…"), Some(g::SEARCH), 13.0);
            a.cut_top(8.0);

            let hits = filtered_indices(st);
            if hits.is_empty() {
                let empty_sub = if st.pass.snap.items.is_empty() { loc("No active items returned by the CLI", "Aucun élément actif renvoyé par le CLI") } else { st.draft(Field::Pass) };
                ui.empty(a, g::KEY, tr("Nothing found"), empty_sub);
            } else {
                ui.out.body = Some((a, hits.len() as f32 * ROW_H));
            }
        }
        VaultStatus::Locked => {
            let card = a.inset(4.0, 12.0);
            glass_card(ui, card, 16.0, None);
            let mut q = card.inset(20.0, 22.0);
            let ico = q.cut_top(48.0).center(44.0, 44.0);
            ui.p.fill(ico, 22.0, c.accent.alpha(0.18));
            draw_pass_mark(ui, ico, c.accent);
            q.cut_top(12.0);

            ui.center(loc("Sign in safely via official CLI", "Connecte ton coffre en toute sécurité"), q.cut_top(22.0), 14.5, 600, c.text);
            q.cut_top(8.0);
            let note1 = loc("Smooth never asks for or stores your master password.", "Smooth ne demande et ne stocke jamais ton mot de passe maître.");
            let note2 = loc("Authenticate once in your own terminal, then refresh:", "Authentifie-toi une fois dans ton terminal, puis actualise :");
            ui.center(note1, q.cut_top(18.0), 12.0, 400, c.dim);
            ui.center(note2, q.cut_top(18.0), 12.0, 400, c.dim);
            q.cut_top(12.0);

            let cmd_box = q.cut_top(30.0).center(230.0, 28.0);
            ui.p.fill(cmd_box, 9.0, c.well);
            ui.center(mgr.login_hint(), cmd_box, 12.0, 600, c.accent);
            q.cut_top(16.0);

            let mut row = q.cut_top(34.0);
            let login_lbl = loc("Open login terminal", "Ouvrir le terminal");
            let lw = (ui.p.measure(login_lbl, 12.5, 600).ceil() + 26.0).clamp(140.0, 210.0);
            let ref_lbl = tr("Refresh");
            let rw = (ui.p.measure(ref_lbl, 12.5, 600).ceil() + 24.0).clamp(84.0, 120.0);
            let total = lw + 10.0 + rw;
            let start_x = row.cx() - total / 2.0;
            row.x = start_x;
            ui.button(rect(start_x, row.y, lw, 32.0), None, login_lbl, Kind::Primary, Act::PassLogin);
            ui.button(rect(start_x + lw + 10.0, row.y, rw, 32.0), None, ref_lbl, Kind::Normal, Act::PassRefresh);

            let foot = q.cut_bottom(22.0);
            ui.center(loc("Zero storage · Zero network · Excluded from Win+V", "Zéro stockage · Zéro réseau · Exclu de Win+V"), foot, 11.0, 400, c.faint);
        }
        VaultStatus::NoCli => {
            let card = a.inset(4.0, 12.0);
            glass_card(ui, card, 16.0, None);
            let mut q = card.inset(20.0, 22.0);
            let ico = q.cut_top(48.0).center(44.0, 44.0);
            ui.p.fill(ico, 22.0, c.accent.alpha(0.18));
            draw_pass_mark(ui, ico, c.accent);
            q.cut_top(12.0);

            ui.center(loc("No password manager CLI detected", "Aucun CLI de mots de passe détecté"), q.cut_top(22.0), 14.5, 600, c.text);
            q.cut_top(8.0);
            ui.center(loc("Install an official CLI for zero-knowledge vault access:", "Installe un CLI officiel pour accéder à ton coffre sans risque :"), q.cut_top(18.0), 12.0, 400, c.dim);
            ui.center("Proton Pass (pass-cli) · NordPass (np) · Dashlane (dcli)", q.cut_top(18.0), 11.5, 500, c.faint);
            ui.center("1Password (op) · Bitwarden (bw) · KeePassXC", q.cut_top(18.0), 11.5, 500, c.faint);
            q.cut_top(16.0);

            let row = q.cut_top(34.0);
            let gen_lbl = loc("Open local generator", "Utiliser le générateur");
            let gw = (ui.p.measure(gen_lbl, 12.5, 600).ceil() + 26.0).clamp(150.0, 220.0);
            if pass::gui_path(mgr).is_some() {
                let app_lbl = format!("{} {}", loc("Open", "Ouvrir"), mgr.label());
                let aw = (ui.p.measure(&app_lbl, 12.5, 600).ceil() + 24.0).clamp(110.0, 165.0);
                let sx = row.cx() - (gw + 10.0 + aw) / 2.0;
                ui.button(rect(sx, row.y, gw, 32.0), None, gen_lbl, Kind::Primary, Act::PassTab(PassTab::Generator));
                ui.button(rect(sx + gw + 10.0, row.y, aw, 32.0), None, &app_lbl, Kind::Normal, Act::PassOpenApp);
            } else {
                ui.button(row.center(gw, 32.0), None, gen_lbl, Kind::Primary, Act::PassTab(PassTab::Generator));
            }
        }
    }
}

fn draw_generator_tab(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let opts = st.pass.gen_opts;
    let bits = pass::entropy_bits(opts);
    let (strength, scol) = if bits >= 95.0 {
        (loc("Very strong", "Très fort"), c.good)
    } else if bits >= 65.0 {
        (loc("Strong", "Fort"), c.accent)
    } else {
        (loc("Good", "Correct"), c.warn)
    };

    // 1. Frosted password display card.
    let card = a.cut_top(104.0);
    glass_card(ui, card, 14.0, Some(scol));
    let mut q = card.inset(14.0, 10.0);

    let mut top = q.cut_top(20.0);
    let badge_txt = format!("{} bits · {strength}", bits.round() as u32);
    let bw = ui.p.measure(&badge_txt, 11.0, 600).ceil() + 14.0;
    let br = top.cut_left(bw);
    ui.p.fill(br, 10.0, scol.alpha(0.20));
    ui.center(&badge_txt, br, 11.0, 600, scol);
    q.cut_top(6.0);

    let shown = if st.pass.generated.is_empty() { "••••••••••••••••••••" } else { &st.pass.generated };
    let val_r = q.cut_top(24.0);
    ui.text(shown, val_r, 15.0, 600, c.text);
    q.cut_top(6.0);

    let mut btns = q.cut_top(28.0);
    let copy_lbl = loc("Copy", "Copier");
    let cw = (ui.p.measure(copy_lbl, 12.0, 600).ceil() + 44.0).clamp(88.0, 130.0);
    ui.button(btns.cut_left(cw), Some(g::COPY), copy_lbl, Kind::Primary, Act::PassCopyGen);
    btns.cut_left(8.0);
    let new_lbl = loc("New", "Nouveau");
    let nw = (ui.p.measure(new_lbl, 12.0, 600).ceil() + 44.0).clamp(88.0, 134.0);
    ui.button(btns.cut_left(nw), Some(g::REFRESH), new_lbl, Kind::Normal, Act::PassRegen);

    a.cut_top(10.0);

    // 2. Password vs Passphrase segmented switch.
    let mode_r = a.cut_top(28.0);
    let mode_bg = if c.dark { rgb(0x14161D).alpha(0.46) } else { Color::WHITE.alpha(0.56) };
    ui.p.fill(mode_r, 14.0, mode_bg);
    let modes = [(loc("Password", "Mot de passe").to_string(), !opts.passphrase, Act::PassGenMode(false)), ("Passphrase".to_string(), opts.passphrase, Act::PassGenMode(true))];
    ui.segments(mode_r, &modes);
    a.cut_top(8.0);

    // 3. Length / Words stepper row.
    let step_r = a.cut_top(36.0);
    glass_card(ui, step_r, 12.0, None);
    let mut sq = step_r.inset(12.0, 0.0);
    let plus = sq.cut_right(28.0).center(26.0, 24.0);
    ui.p.fill(plus, 8.0, c.well);
    ui.spot(plus, "+", 8.0, Act::PassGenStep(if opts.passphrase { 1 } else { 2 }));
    ui.center("+", plus, 14.0, 600, c.text);
    sq.cut_right(6.0);
    let val_lbl = if opts.passphrase { format!("{}", opts.words) } else { format!("{}", opts.length) };
    ui.center(&val_lbl, sq.cut_right(32.0), 13.0, 600, c.text);
    sq.cut_right(6.0);
    let minus = sq.cut_right(28.0).center(26.0, 24.0);
    ui.p.fill(minus, 8.0, c.well);
    ui.spot(minus, "−", 8.0, Act::PassGenStep(if opts.passphrase { -1 } else { -2 }));
    ui.center("−", minus, 14.0, 600, c.text);
    let len_title = if opts.passphrase { loc("Word count", "Nombre de mots") } else { loc("Length", "Longueur") };
    ui.text(len_title, sq, 12.5, 500, c.text);
    a.cut_top(6.0);

    // 4. Character-set toggle rows.
    let toggles: Vec<(&str, bool, u8)> = if opts.passphrase {
        vec![(loc("Capitalize first word", "Majuscule initiale"), opts.upper, 0), (loc("Append number", "Ajouter un nombre"), opts.digits, 2)]
    } else {
        vec![
            (loc("Uppercase (A–Z)", "Majuscules (A–Z)"), opts.upper, 0),
            (loc("Lowercase (a–z)", "Minuscules (a–z)"), opts.lower, 1),
            (loc("Digits (0–9)", "Chiffres (0–9)"), opts.digits, 2),
            (loc("Symbols (!@#$…)", "Symboles (!@#$…)"), opts.symbols, 3),
        ]
    };
    for (lbl, on, id) in toggles {
        let r = a.cut_top(34.0);
        glass_card(ui, r, 11.0, None);
        let tq = r.inset(12.0, 0.0);
        ui.toggle(r, 11.0, 11.0, on, lbl, Act::PassGenToggle(id));
        ui.text(lbl, rect(tq.x, tq.y, tq.w - 48.0, tq.h), 12.5, 500, c.text);
        a.cut_top(5.0);
    }

    let foot = a.cut_bottom(18.0);
    ui.center(loc("Windows BCryptGenRandom · 100% offline · Hidden from Win+V", "BCryptGenRandom Windows · 100 % hors-ligne · Masqué de Win+V"), foot, 10.5, 400, c.faint);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let hits = filtered_indices(st);
    let mut a = ui.p.area();

    for idx in hits {
        let Some(it) = st.pass.snap.items.get(idx) else { continue };
        let r = a.cut_top(ROW_H).inset(0.0, 2.5);
        glass_card(ui, r, 12.0, None);
        let mut q = r.inset(10.0, 0.0);

        // Right-aligned on-demand private copy buttons (2FA, Password, Username).
        if it.has_totp {
            let b = q.cut_right(44.0).center(42.0, 26.0);
            ui.p.fill(b, 8.0, c.accent.alpha(if c.dark { 0.22 } else { 0.16 }));
            ui.spot(b, loc("Copy 2FA code", "Copier le code 2FA"), 8.0, Act::PassCopy(idx, SecretKind::Totp));
            ui.center("2FA", b, 11.0, 600, c.accent);
            q.cut_right(5.0);
        }
        let pw_btn = q.cut_right(32.0).center(30.0, 28.0);
        ui.p.fill(pw_btn, 8.0, c.good.alpha(if c.dark { 0.20 } else { 0.15 }));
        ui.spot(pw_btn, loc("Copy password (private)", "Copier le mot de passe (privé)"), 8.0, Act::PassCopy(idx, SecretKind::Password));
        ui.p.icon(g::KEY, pw_btn, 13.0, c.good);
        q.cut_right(5.0);

        if !it.username.is_empty() {
            let u_btn = q.cut_right(30.0).center(28.0, 28.0);
            ui.p.fill(u_btn, 8.0, c.well);
            ui.spot(u_btn, loc("Copy username", "Copier l'identifiant"), 8.0, Act::PassCopy(idx, SecretKind::Username));
            ui.p.icon(g::USER, u_btn, 12.5, c.dim);
            q.cut_right(8.0);
        }

        // Clicking the row itself copies the password directly (Apple Passwords / Raycast ergonomics).
        let main_r = rect(r.x, r.y, (q.right() - r.x).max(40.0), r.h);
        ui.spot(main_r, &it.title, 12.0, Act::PassCopy(idx, SecretKind::Password));

        let tint = badge_tint(it);
        let mono = q.cut_left(32.0).center(30.0, 30.0);
        ui.p.fill(mono, 10.0, tint.alpha(if c.dark { 0.26 } else { 0.18 }));
        ui.center(&domain_initial(it), mono, 13.5, 600, tint);
        q.cut_left(10.0);

        ui.text(&it.title, rect(q.x, r.y + 7.0, q.w, 18.0), 13.0, 600, c.text);
        let sub = if !it.username.is_empty() {
            it.username.as_str()
        } else if !it.url.is_empty() {
            it.url.as_str()
        } else {
            it.vault_name.as_str()
        };
        ui.text(sub, rect(q.x, r.y + 25.0, q.w, 15.0), 11.5, 400, c.dim);
    }
}
