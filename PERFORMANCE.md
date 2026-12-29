# Liquid Glass Performance

Before/after comparison of **Live Liquid Glass** on Smooth (`v0.6.0-fork.3.2`), crediting **[RuslanAdyghe/smooth-light](https://github.com/RuslanAdyghe/smooth-light)** (`0.6.0-light.2`) for the region-based live capture architecture.

## Test Specs

| Component | Spec |
|---|---|
| CPU | AMD Ryzen 5 7500F (6 cores / 12 threads) |
| GPU | NVIDIA GeForce RTX 5060 (1920 × 1080 @ 60 Hz) |
| RAM | 16 GB |
| OS | Windows 11 Pro (Build 26200) |
| Glass Settings | `material = "glass"`, `glass = "live"`, `refraction = 100`, `depth = 51`, `dispersion = 37`, `frost = 7.5` (`11.5` in patch microbench), `splay = 78`, `border = 0`, `shadow = false` |
| Desktop State | Wallpaper Engine (`wallpaper64`), Chrome, Windows Terminal, Discord maximized (`n = 12` 1 Hz samples after 10 s settle) |

---

## True Live Liquid Glass (`blur_in_fullscreen = false`)

| Metric | Before (`0.6.0-fork.3.1`) | `liquid-glass-perf.patch`\* | `Smooth Light` (`0.6.0-light.2`) | **After (this PR)** |
|---|---|---|---|---|
| **CPU (% of 1 core)** | `33.08%` | `29.26%` | **`0.96%`** | **`3.32%`** (`-90.0%`, `10×` lower) |
| **CPU (% total)** | `2.76%` | `2.44%` | **`0.08%`** | **`0.28%`** |
| **GPU Total (avg)** | `19.55%` (min `15.41%`) | `13.85%` steady | **`0.51%`** | **`0.81%`** (`-95.9%`, `24×` lower) |
| **GPU Copy Engine** | `0.14%` | `0.03%` | **`0.00%`** | **`0.01%`** |
| **Working Set RAM** | `171.44 MB` | `170.32 MB` | `152.32 MB` | **`144.48 MB`** (`-27.0 MB`) |
| **Private Bytes RAM** | `172.58 MB` | `182.76 MB` | `158.53 MB` | **`158.48 MB`** (`-14.1 MB`) |
| **Dedicated VRAM** | **`54.03 MB`** | `56.10 MB` | `54.07 MB` | `55.97 MB` |
| **Shared VRAM** | `20.30 MB` | `20.41 MB` | `8.53 MB` | **`8.35 MB`** (`-58.9%`, `2.4×` lower) |

*\*`liquid-glass-perf.patch` was measured earlier on `d8a28b7` with Wallpaper Engine visible and `frost = 11.5`. Baseline `0.6.0-fork.3.1` differs from `d8a28b7` by only a 1-line preview backing-border fix in `crates/shell/src/views/widgets.rs`.*

With `blur_in_fullscreen = true` (default user config), this PR measured **`2.60%` single-core CPU (`0.22%` total), `0.96%` GPU (`0.01%` Copy), `152.60 MB` WS, `170.35 MB` Private, `58.71 MB` Dedicated VRAM, and `9.91 MB` Shared VRAM**.

---

## What Changed (and Why It Worked)

- **Watch only behind visible glass** (`crates/core/src/live.rs`, `crates/shell/src/overlay.rs`, `crates/shell/src/jobs.rs`): Replaced unconditional 60 Hz full-screen `1920 × 1080` (`8.29 MB`) `MagCapture` with tight 8px-quantized bounding strips (`Eye` slots for the bar and open panel/menu/cargo), using `capture_desktop` once for the initial full-screen image.
- **Dirty-rect GPU patching** (`crates/compose/src/liquid_gpu.rs`): Added `LiquidGpu::patch()` using `D3D11_BOX` partial `UpdateSubresource` so only the changed pixel rectangle (`live::changed`) is uploaded and updated (`live::touch`). Static regions trigger zero GPU uploads and zero UI wakeups.
- **Adaptive pacing & magnifier reuse** (`crates/platform/src/wallpaper.rs`, `crates/shell/src/jobs.rs`, `crates/platform/src/wins.rs`): Added `MagCapture::resize()` + message pumping (`listen()`) + black/stale-frame guard (`DOUBT`), adaptive `Pace` (`16.6 ms` moving → `100 ms` bar / `40 ms` panel resting), dynamic `timeBeginPeriod(1)` only while moving, `Rush` scaling (1 → 3 magnifiers only during >47 fps motion), and instant wakeup on `glass_stir` / `glass_drag` (`EVENT_SYSTEM_MOVESIZESTART`).
- **Smoother animations & clean shutdown** (`crates/compose/src/glass.rs`, `crates/compose/src/liquid_gpu.rs`, `crates/shell/src/app.rs`): Kept `GpuLens` sized to its target while animating to avoid flicker, capped spring rebakes to `6 ms` with one crisp final bake on settle, added `BarReady` pre-capture for returning hidden bars, and added `jobs::stop_glass()` + `LiquidGpu::close()` on exit.

### Why `liquid-glass-perf.patch` Wasn't Enough

In earlier D3D11 `D3D11_QUERY_EVENT` microbenchmarks on the RTX 5060, the full-screen 4-pass blur took only **`0.179 ms/frame`**, whereas uploading the full `1920 × 1080` frame took **`~1.0–1.1 ms/frame`** — and even a 1-pixel change defeated `frame_hash` (`+0.666 ms/frame` CPU). `smooth-light`'s region-capture + partial-patch design removes the real bottleneck directly.

## Caveats

- Active full-screen motion directly behind the bar (visible animated wallpaper, video, fast window dragging) will raise CPU/GPU usage above the idle/covered numbers above.
- All existing fork features are preserved: auto-updater (`release.rs`), PR #808 device batteries (`peripherals.rs`), PR #1091 `Win+X` system tools menu, Liquid Glass controls, Wallpaper Engine controls, Spotify SMTC, animated pills, MRU `Alt+Tab`, and preview fixes.

## Credits

Live Liquid Glass region capture, dirty-rect patching, adaptive pacing, and magnifier reuse are adapted from **[smooth-light](https://github.com/RuslanAdyghe/smooth-light)** by **[RuslanAdyghe](https://github.com/RuslanAdyghe)**.
