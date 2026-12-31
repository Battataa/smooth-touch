//! Pure Apple iOS 26 / iPadOS 26 Liquid Glass AZERTY touch keyboard.
//! Creamy GPU-frosted Liquid Glass backdrop, 3D curved translucent glass keycap pillows
//! with delicate top-only specular catch-light, Spacebar Trackpad cursor scrubbing,
//! concentric corner chrome, and airy iOS 26 bottom chin.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Painter;
use smooth_core::color::{rgb, Color};
use smooth_core::stash::StashKind;
use smooth_core::touch_kb::{self, KeyAction, ShiftState};
use smooth_core::{rect, Rect};

const PAD_TOP: f32 = 10.0;
const TOP_H: f32 = 28.0;
const TOP_GAP: f32 = 9.0;
const CHIN_H: f32 = 40.0;
const PAD_BOTTOM: f32 = 8.0;
/// Extra horizontal inset on the top & bottom strips so corner icons sit concentrically inside the 32px radius.
const CORNER_INSET: f32 = 7.0;

/// Resolves the active docked layout: Full-width in compact tablet mode, Right-fused in desktop taskbar, unless user chose otherwise.
pub fn effective_dock(st: &State) -> KeyboardDockMode {
    st.touch_kb.dock_mode.unwrap_or(if st.tablet && st.cfg.touch.compact_bar { KeyboardDockMode::Full } else { KeyboardDockMode::Right })
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let kb = &st.touch_kb;
    let wide = !kb.floating && effective_dock(st) == KeyboardDockMode::Full;
    let w = if kb.floating {
        (ctx.w - 32.0).clamp(420.0, 468.0)
    } else if wide {
        (ctx.w - 16.0).max(460.0)
    } else {
        (ctx.w - 32.0).clamp(500.0, 568.0)
    };
    let row_h = if kb.floating {
        43.0
    } else if wide {
        54.0
    } else {
        47.0
    };
    let row_gap = if wide { 10.5 } else { 9.5 };
    let h = PAD_TOP + TOP_H + TOP_GAP + 4.0 * row_h + 3.0 * row_gap + CHIN_H + PAD_BOTTOM;
    let max_h = if wide { (ctx.h * 0.44).clamp(290.0, 380.0) } else { ctx.h - 72.0 };
    (w.round(), h.min(max_h).round())
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let kb = &st.touch_kb;
    let wide = !kb.floating && effective_dock(st) == KeyboardDockMode::Full;
    let full = ui.p.area();
    let pad_x = if wide { 18.0 } else { 13.0 };
    let key_gap = if wide { 9.0 } else { 7.0 };
    let row_gap = if wide { 10.5 } else { 9.5 };
    let row3_side_gap = if wide { 16.0 } else { 11.5 };

    let mut a = full;
    a.cut_top(PAD_TOP);
    a.cut_bottom(PAD_BOTTOM);
    a = a.inset(pad_x, 0.0);

    // 1. Quiet, concentric top accessory strip (morphs into a soft frosted pill ONLY for accents / clips / dictation)
    let top = a.cut_top(TOP_H);
    a.cut_top(TOP_GAP);
    draw_top_strip(ui, top);

    // Reserve airy iOS 26 bottom chin (Globe left + pure open glass + Mic right)
    let mut chin = a.cut_bottom(CHIN_H);
    a.cut_bottom(4.0);

    // 2. Four Apple iOS 26 curved Liquid Glass keycap rows (grid-locked across rows 1–4)
    let all_rows = touch_kb::rows(kb.layer);
    let row_h = ((a.h - 3.0 * row_gap) / 4.0).max(34.0);
    let upper = kb.shift.upper();
    let flash_act = kb.flash.filter(|(_, until)| std::time::Instant::now() < *until).map(|(act, _)| act);
    let key_radius = if kb.floating {
        11.0
    } else if wide {
        12.5
    } else {
        12.0
    };
    let letter_size = if kb.floating {
        19.0
    } else if wide {
        22.5
    } else {
        20.5
    };
    let std_key_w = (a.w - 9.0 * key_gap) / 10.0;
    let row3_mid_n = all_rows[2].len().saturating_sub(2);
    let row3_mid_total = row3_mid_n as f32 * std_key_w + (row3_mid_n.saturating_sub(1) as f32) * key_gap;
    let row3_side_w = ((a.w - row3_mid_total - 2.0 * row3_side_gap) / 2.0).max(std_key_w * 1.15);

    for (row_idx, keys) in all_rows.iter().enumerate() {
        let row_r = a.cut_top(row_h);
        if row_idx < 3 {
            a.cut_top(row_gap);
        }

        let mut rects = Vec::with_capacity(keys.len());
        if row_idx == 2 && keys.len() >= 3 {
            let mid_n = keys.len() - 2;
            let mid_total = mid_n as f32 * std_key_w + (mid_n.saturating_sub(1) as f32) * key_gap;
            let side_w = ((row_r.w - mid_total - 2.0 * row3_side_gap) / 2.0).max(std_key_w * 1.15);
            let mid_start = row_r.x + side_w + row3_side_gap;
            rects.push(rect(row_r.x, row_r.y, side_w, row_r.h));
            for i in 0..mid_n {
                rects.push(rect(mid_start + i as f32 * (std_key_w + key_gap), row_r.y, std_key_w, row_r.h));
            }
            rects.push(rect(row_r.right() - side_w, row_r.y, side_w, row_r.h));
        } else if row_idx == 3 && keys.len() == 4 {
            // Lock Row 4 cleanly to Row 3's architectural grid:
            // [123] matches Shift's exact width, [é] is a balanced pill, [↵] anchors flush right, [Space] spans center.
            let w_123 = row3_side_w;
            let w_acc = (std_key_w * 1.12).round();
            let w_ret = (row3_side_w * 1.38).round();
            let w_spc = (row_r.w - w_123 - w_acc - w_ret - 3.0 * key_gap).max(80.0);
            let mut x = row_r.x;
            for kw in [w_123, w_acc, w_spc, w_ret] {
                rects.push(rect(x, row_r.y, kw, row_r.h));
                x += kw + key_gap;
            }
        } else {
            let total_weight: f32 = keys.iter().map(|k| k.weight).sum();
            let gaps = (keys.len().saturating_sub(1) as f32) * key_gap;
            let unit = (row_r.w - gaps) / total_weight.max(1.0);
            let mut x = row_r.x;
            for k in *keys {
                let kw = (k.weight * unit).max(24.0);
                rects.push(rect(x, row_r.y, kw, row_r.h));
                x += kw + key_gap;
            }
        }

        for (k, kr) in keys.iter().zip(rects) {
            let is_char = matches!(k.action, KeyAction::Char(_) | KeyAction::Space);
            let is_shift = k.action == KeyAction::Shift;
            let is_enter = k.action == KeyAction::Enter;
            let is_space = k.action == KeyAction::Space;
            let is_accent_btn = k.action == KeyAction::Accents;
            let is_flashed = flash_act == Some(k.action);
            let shift_lit = is_shift && kb.shift != ShiftState::Off;
            let space_scrub = is_space && kb.trackpad;
            let radius = key_radius;

            // Pure borderless translucent glass pillows (zero borders, zero dark veil, zero gradients)
            let (fill, fg) = if is_flashed || space_scrub {
                if c.dark {
                    (Color::WHITE.alpha(0.34), Color::WHITE)
                } else {
                    (Color::WHITE.alpha(0.95), c.text)
                }
            } else if shift_lit {
                if c.dark {
                    (Color::WHITE.alpha(0.92), rgb(0x111318))
                } else {
                    (c.accent.alpha(0.90), c.on_accent)
                }
            } else if is_accent_btn && kb.accents.is_some() {
                if c.dark {
                    (Color::WHITE.alpha(0.28), Color::WHITE)
                } else {
                    (c.accent.alpha(0.22), c.text)
                }
            } else if is_char {
                if c.dark {
                    (Color::WHITE.alpha(0.145), Color::WHITE.alpha(0.96))
                } else {
                    (Color::WHITE.alpha(0.76), c.text)
                }
            } else if is_enter {
                if c.dark {
                    (Color::WHITE.alpha(0.10), Color::WHITE.alpha(0.94))
                } else {
                    (Color::WHITE.alpha(0.54), c.text)
                }
            } else if c.dark {
                (Color::WHITE.alpha(0.085), Color::WHITE.alpha(0.92))
            } else {
                (Color::WHITE.alpha(0.46), c.text)
            };

            ui.p.fill(kr, radius, fill);

            match k.action {
                KeyAction::Shift => draw_shift_icon(ui.p, kr, kb.shift, fg),
                KeyAction::Backspace => draw_backspace_icon(ui.p, kr, fg),
                KeyAction::Enter => draw_return_icon(ui.p, kr, fg),
                KeyAction::Space => {
                    if space_scrub {
                        ui.center("‹   Curseur   ›", kr, 12.0, 500, Color::WHITE.alpha(0.92));
                    } else {
                        let badge = rect(kr.right() - 26.0, kr.bottom() - 17.0, 20.0, 13.0);
                        let badge_col = if c.dark { Color::WHITE.alpha(0.28) } else { c.dim };
                        ui.right("FR", badge, 10.0, 500, badge_col);
                    }
                }
                KeyAction::Layer(_) => ui.center(k.shown(upper), kr, 14.5, 400, fg),
                KeyAction::Accents => ui.center(k.shown(upper), kr, 17.0, 400, fg),
                KeyAction::Char('\'') if !upper => {
                    let text_r = rect(kr.x, kr.y + 1.0, kr.w, kr.h);
                    ui.center("’", text_r, letter_size + 1.5, 400, fg);
                }
                _ => {
                    let text_r = rect(kr.x, kr.y - 0.5, kr.w, kr.h);
                    ui.center(k.shown(upper), text_r, letter_size, 400, fg);
                }
            }

            let spot_label = if is_space { "Espace" } else { k.shown(upper) };
            let spot = ui.spot(kr, spot_label, radius, Act::KeyTap(k.action));
            if is_space {
                spot.tip = Some("Espace (glisser gauche/droite pour déplacer le curseur)".into());
            } else if let KeyAction::Char(ch) = k.action {
                let acc = touch_kb::accents_for(ch);
                if !acc.is_empty() {
                    spot.alt = Act::KeyShowAccents(ch);
                }
            }
        }
    }

    // 3. Pure Apple iOS 26 bottom chin: concentric Globe left + open breathing glass + concentric Mic right
    chin.cut_top(6.0);
    let mut chin_in = chin.inset(CORNER_INSET, 0.0);
    let chin_fg = if c.dark { Color::WHITE.alpha(0.86) } else { c.text.alpha(0.80) };
    let red = rgb(0xef4444);

    let left_r = chin_in.cut_left(36.0);
    if kb.show_clips {
        ui.p.fill(left_r.center(32.0, 32.0), 16.0, if c.dark { Color::WHITE.alpha(0.16) } else { c.accent.alpha(0.18) });
    }
    draw_globe_icon(ui.p, left_r, if kb.show_clips { Color::WHITE } else { chin_fg });
    let left_spot = ui.spot(left_r, "Presse-papiers", 16.0, Act::KeyTap(KeyAction::Clipboard));
    left_spot.alt = Act::KeyTap(if kb.floating { KeyAction::Compact } else { KeyAction::DockSide });
    left_spot.tip = Some("Presse-papiers (clic droit : gauche/droite)".into());

    let mic_r = chin_in.cut_right(36.0);
    if kb.listening {
        ui.p.fill(mic_r.center(32.0, 32.0), 16.0, red.alpha(0.90));
        ui.p.icon(g::STOP, mic_r, 13.0, Color::WHITE);
    } else {
        draw_mic_icon(ui.p, mic_r, chin_fg);
    }
    ui.spot(mic_r, if kb.listening { "Arrêter la dictée" } else { "Dictée vocale" }, 16.0, Act::KeyTap(KeyAction::Dictate)).tip =
        Some(if kb.listening { "Arrêter la dictée" } else { "Dictée vocale" }.into());

    // Center chin: completely open breathing space (invisible drag handle)
    let center = chin_in.inset(8.0, 0.0);
    if center.w > 24.0 {
        let s = ui.spot(center, "Glisser pour déplacer le clavier", 12.0, Act::KeyDrag);
        s.glow = None;
    }
}

fn draw_top_strip(ui: &mut Ui, bar: Rect) {
    let (st, c) = (ui.st, ui.c);
    let kb = &st.touch_kb;
    let fg = if c.dark { Color::WHITE.alpha(0.90) } else { c.text };
    let soft = if c.dark { Color::WHITE.alpha(0.60) } else { c.dim };
    let red = rgb(0xef4444);

    // Contextual modes get a soft borderless frosted pill
    if let Some(accents) = kb.accents {
        ui.p.fill(bar, bar.h / 2.0, if c.dark { Color::WHITE.alpha(0.09) } else { Color::BLACK.alpha(0.05) });
        let mut inner = bar.inset(8.0, 2.0);
        let close_r = inner.cut_right(26.0);
        draw_check_icon(ui.p, close_r, fg);
        ui.spot(close_r, "Fermer les accents", 10.0, Act::KeyTap(KeyAction::Accents));
        inner.cut_right(4.0);

        let n = accents.len().max(1);
        let cell_w = ((inner.w - (n.saturating_sub(1) as f32) * 3.0) / n as f32).min(36.0);
        let total_w = cell_w * n as f32 + (n.saturating_sub(1) as f32) * 3.0;
        inner.x += ((inner.w - total_w) / 2.0).max(0.0);
        let upper = kb.shift.upper();
        for (idx, &ch) in accents.iter().enumerate() {
            let c_out = touch_kb::apply_case(ch, upper);
            let cr = rect(inner.x + idx as f32 * (cell_w + 3.0), inner.y, cell_w, inner.h);
            ui.p.fill(cr, 9.0, Color::WHITE.alpha(if c.dark { 0.14 } else { 0.72 }));
            let mut buf = [0u8; 4];
            let s_txt = c_out.encode_utf8(&mut buf);
            ui.center(s_txt, cr, 15.5, 400, fg);
            ui.spot(cr, s_txt, 9.0, Act::KeyAccent(c_out));
        }
        return;
    }

    if kb.listening {
        ui.p.fill(bar, bar.h / 2.0, red.alpha(if c.dark { 0.20 } else { 0.12 }));
        let mut inner = bar.inset(12.0, 2.0);
        let stop_r = inner.cut_right(40.0);
        ui.center("Stop", stop_r, 11.5, 600, fg);
        ui.spot(stop_r, "Arrêter la dictée", 10.0, Act::KeyTap(KeyAction::Dictate));
        let dot = inner.cut_left(12.0);
        ui.p.circle(dot.cx(), dot.cy(), 3.2, red);
        inner.cut_left(4.0);
        let live = if kb.partial_speech.trim().is_empty() { "Écoute en cours…".to_string() } else { format!("« {} »", kb.partial_speech.trim()) };
        ui.text(&live, inner, 12.0, 400, fg);
        return;
    }

    if kb.show_clips {
        ui.p.fill(bar, bar.h / 2.0, if c.dark { Color::WHITE.alpha(0.09) } else { Color::BLACK.alpha(0.05) });
        let mut inner = bar.inset(8.0, 2.0);
        let close_r = inner.cut_right(26.0);
        draw_check_icon(ui.p, close_r, fg);
        ui.spot(close_r, "Fermer le presse-papiers", 10.0, Act::KeyTap(KeyAction::Clipboard));
        inner.cut_right(4.0);
        let clips: Vec<String> = st
            .stash
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                StashKind::Text(t) if !t.trim().is_empty() => Some(t.clone()),
                StashKind::Code { code, .. } if !code.trim().is_empty() => Some(code.clone()),
                _ => None,
            })
            .take(3)
            .collect();
        if clips.is_empty() {
            ui.center("Presse-papiers vide", inner, 11.5, 400, soft);
        } else {
            let cols = inner.columns(clips.len(), 5.0);
            for (cr, txt) in cols.into_iter().zip(clips) {
                let preview = txt.replace(['\r', '\n'], " ");
                let short = if preview.chars().count() > 18 { format!("{}…", preview.chars().take(17).collect::<String>()) } else { preview };
                ui.p.fill(cr, 9.0, Color::WHITE.alpha(if c.dark { 0.13 } else { 0.70 }));
                ui.center(&short, cr.inset(6.0, 0.0), 11.5, 400, fg);
                ui.spot(cr, &short, 9.0, Act::KeyPaste(txt));
            }
        }
        return;
    }

    // Default state: concentric Apple chrome — Undo + Ctrl on left, dead-center grabber, keyboard-down dismiss on right.
    let mut inner = bar.inset(CORNER_INSET, 0.0);

    let undo_r = inner.cut_left(28.0);
    draw_undo_icon(ui.p, undo_r, soft);
    ui.spot(undo_r, "Annuler (Ctrl+Z)", 10.0, Act::KeyTap(KeyAction::Undo)).tip = Some("Annuler (Ctrl+Z)".into());
    inner.cut_left(6.0);

    let ctrl_r = inner.cut_left(34.0);
    if kb.ctrl {
        ui.p.fill(ctrl_r.inset(0.0, 3.0), 9.0, c.accent.alpha(if c.dark { 0.62 } else { 0.28 }));
    }
    ui.center("Ctrl", ctrl_r, 11.5, if kb.ctrl { 600 } else { 400 }, if kb.ctrl { Color::WHITE } else { soft });
    ui.spot(ctrl_r, "Ctrl", 9.0, Act::KeyTap(KeyAction::Ctrl)).tip = Some("Ctrl (prochaine touche)".into());
    inner.cut_left(6.0);

    // Right: classic Apple keyboard-down dismiss icon with generous finger target
    let done_r = inner.cut_right(42.0);
    draw_hide_keyboard_icon(ui.p, done_r, fg);
    ui.spot(done_r, "Masquer le clavier", 10.0, Act::KeyTap(KeyAction::Hide)).tip = Some("Masquer le clavier".into());
    inner.cut_right(4.0);

    if kb.floating {
        let dock_r = inner.cut_right(28.0);
        draw_redock_icon(ui.p, dock_r, soft);
        ui.spot(dock_r, "Rattacher à la barre des tâches", 10.0, Act::KeyTap(KeyAction::Compact)).tip = Some("Rattacher à la barre des tâches".into());
        inner.cut_right(6.0);
    }

    // Center: dead-center whisper-quiet Apple grabber pill
    if inner.w > 28.0 {
        if let Some(err) = &kb.error {
            ui.center(err, inner, 11.0, 500, c.warn);
        } else {
            let grab_x = (bar.cx() - 18.0).clamp(inner.x, (inner.right() - 36.0).max(inner.x));
            let grab = rect(grab_x, inner.cy() - 1.75, 36.0, 3.5);
            ui.p.fill(
                grab,
                1.75,
                Color::WHITE.alpha(if kb.dragging {
                    0.55
                } else if c.dark {
                    0.24
                } else {
                    0.30
                }),
            );
            let s = ui.spot(inner, "Glisser pour déplacer le clavier", 10.0, Act::KeyDrag);
            s.glow = None;
            s.tip = Some(if kb.floating { "Glisser pour déplacer (en bas pour rattacher)" } else { "Glisser gauche/droite ou vers le haut pour détacher" }.into());
        }
    }
}

fn draw_check_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.polyline(&[(cx - 5.2, cy + 0.4), (cx - 1.4, cy + 4.2), (cx + 5.6, cy - 4.0)], 1.6, col, false);
}

/// Classic Apple iPadOS keyboard-down dismiss icon (mini keyboard outline + 3 dots + spacebar + down chevron).
fn draw_hide_keyboard_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.stroke(rect(cx - 8.2, cy - 7.4, 16.4, 10.2), 3.0, 1.35, col);
    for dx in [-4.0, 0.0, 4.0] {
        p.circle(cx + dx, cy - 4.1, 0.95, col);
    }
    p.polyline(&[(cx - 3.6, cy - 0.6), (cx + 3.6, cy - 0.6)], 1.25, col, false);
    p.polyline(&[(cx - 3.0, cy + 5.0), (cx, cy + 7.6), (cx + 3.0, cy + 5.0)], 1.45, col, false);
}

fn draw_globe_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    let rad = 8.6;
    p.stroke(rect(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, 1.2, col);
    p.stroke(rect(cx - 4.0, cy - rad, 8.0, rad * 2.0), 4.0, 1.0, col);
    p.polyline(&[(cx - rad + 0.5, cy), (cx + rad - 0.5, cy)], 1.0, col, false);
    p.polyline(&[(cx - 7.0, cy - 3.9), (cx + 7.0, cy - 3.9)], 0.9, col, false);
    p.polyline(&[(cx - 7.0, cy + 3.9), (cx + 7.0, cy + 3.9)], 0.9, col, false);
}

fn draw_shift_icon(p: &Painter, r: Rect, state: ShiftState, col: Color) {
    let (cx, cy) = (r.cx(), r.cy() - if state == ShiftState::Caps { 1.5 } else { 0.0 });
    let pts = [(cx, cy - 6.8), (cx - 7.0, cy + 0.5), (cx - 3.1, cy + 0.5), (cx - 3.1, cy + 6.0), (cx + 3.1, cy + 6.0), (cx + 3.1, cy + 0.5), (cx + 7.0, cy + 0.5)];
    if state == ShiftState::Off {
        p.polyline(&pts, 1.5, col, true);
    } else {
        p.fill_poly(&pts, col);
        p.polyline(&pts, 1.0, col, true);
        if state == ShiftState::Caps {
            p.fill(rect(cx - 4.0, cy + 8.0, 8.0, 2.0), 1.0, col);
        }
    }
}

fn draw_backspace_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    let outline = [(cx - 9.0, cy), (cx - 3.6, cy - 5.6), (cx + 8.2, cy - 5.6), (cx + 8.2, cy + 5.6), (cx - 3.6, cy + 5.6)];
    p.polyline(&outline, 1.45, col, true);
    let x0 = cx + 2.0;
    p.polyline(&[(x0 - 2.6, cy - 2.6), (x0 + 2.6, cy + 2.6)], 1.45, col, false);
    p.polyline(&[(x0 + 2.6, cy - 2.6), (x0 - 2.6, cy + 2.6)], 1.45, col, false);
}

fn draw_return_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.polyline(&[(cx + 6.8, cy - 4.4), (cx + 6.8, cy + 1.4), (cx - 6.2, cy + 1.4)], 1.6, col, false);
    p.polyline(&[(cx - 2.1, cy - 2.5), (cx - 6.4, cy + 1.4), (cx - 2.1, cy + 5.3)], 1.6, col, false);
}

fn draw_mic_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy() - 0.5);
    p.stroke(rect(cx - 3.1, cy - 7.4, 6.2, 9.8), 3.1, 1.35, col);
    p.arc(cx, cy - 0.6, 5.6, 1.35, 0.25, 0.75, col);
    p.polyline(&[(cx, cy + 5.0), (cx, cy + 8.1)], 1.35, col, false);
    p.polyline(&[(cx - 3.3, cy + 8.1), (cx + 3.3, cy + 8.1)], 1.35, col, false);
}

fn draw_undo_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.polyline(&[(cx - 4.8, cy - 1.7), (cx + 1.5, cy - 1.7), (cx + 4.6, cy + 0.6), (cx + 4.6, cy + 2.9), (cx + 1.7, cy + 5.0), (cx - 2.2, cy + 5.0)], 1.4, col, false);
    p.polyline(&[(cx - 1.9, cy - 4.5), (cx - 5.0, cy - 1.7), (cx - 1.9, cy + 1.1)], 1.4, col, false);
}

fn draw_redock_icon(p: &Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.polyline(&[(cx, cy - 4.8), (cx, cy + 2.0)], 1.4, col, false);
    p.polyline(&[(cx - 2.8, cy - 0.8), (cx, cy + 2.2), (cx + 2.8, cy - 0.8)], 1.4, col, false);
    p.polyline(&[(cx - 5.8, cy + 5.2), (cx + 5.8, cy + 5.2)], 1.4, col, false);
}
