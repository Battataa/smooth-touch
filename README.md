<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Smooth Light</h1>
<p align="center">A lighter Liquid Glass edition of <a href="https://github.com/fursonek/smooth">Smooth</a>, a taskbar and Start replacement for Windows 11.</p>
<p align="center"><a href="RELEASE_NOTES.md">What is new and how to get it</a> · <a href="CREDITS.md">Credits</a></p>

> **Unofficial, and a beta.** This is a modified version of [fursonek/smooth](https://github.com/fursonek/smooth) 0.6.0, by way of
> [123gg456atonix/smooth](https://github.com/123gg456atonix/smooth) v0.6.0-fork.2, changed in December 2026. Please do not take problems
> with it to those projects. It has been tested on one computer. `smooth --try` starts it next to the normal taskbar and changes nothing. Big credit to [123gg456atonix/smooth](https://github.com/123gg456atonix/smooth) 
This fork is mainly just a combination of a lot of wonderful work by the community that hasnt made it into the main furson build. 

**Only in this edition:** live glass at a fraction of the cost, new animations, Steam downloads and the graphics card on the bar,
notifications at the top of the screen, a choice of what stands beside the song, a music player in quick settings, a chat with T3 Code,
a button to close windows in Alt+Tab, and settings in groups. [RELEASE_NOTES.md](RELEASE_NOTES.md) has the whole list and the measurements.

![New in light.3: settings in groups, the graphics card on the bar and its panel, closing windows from Alt+Tab, the T3 Code chat](docs/images/light-3.webp)

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

*Drawn by Smooth itself with sample content; the live glass looks different on a real desktop.*

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

*This picture, the banner and those further down are from the official Smooth.*

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, graphics card, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper. Drag islands and apps to reorder them. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. The springs can be switched off, and there
are three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete or the button on a window to close it. Previews stay available for
minimized windows (including after <kbd>Win</kbd>+<kbd>D</kbd>) in both the bar hover popover and Alt+Tab, open
immediately on frame 0 with a dark backing tile, show the app icon in the top-left corner of bar previews, cross-fade
and track the moving glass as you switch between apps, and fall back to the app icon (or album art for minimized media
players) only when DWM cannot provide a thumbnail.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power
mode, colour picker, night light, and the icons other programs keep in the notification area.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations.

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. A better word
or another language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen.

Turn on *Settings → Bar → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

To keep a notification-area icon on the bar, open quick settings and choose *Pin icons* beside *In the background*.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest in quick settings.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

`smooth.exe` comes with each release of this edition. It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand. They are only deleted if you say so.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

**Updates** do not come from inside. The updater is switched off, because it would put the official Smooth in the place of this one.

It uses the same settings and the same place in Windows as the official Smooth, so only one of them runs at a time.

## Privacy

There is no telemetry and no account. Nothing talks to the network until you switch it on:

| | |
|---|---|
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| Lyrics | the title, artist and length of the song, to [LRCLIB](https://lrclib.net) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Features that came with the fork

- **Liquid Glass & backdrop controls:** D3D11 HLSL Liquid Glass material (`Material::Glass`) with `MagCapture` live background refraction, bevel refraction, chromatic dispersion, directional specular light, splay sheen, border hairline, linear zero-tint frost diffusion, collapsible options, resource warning menu, and `games.blur_in_fullscreen` auto-fallback/prune. Blur mode includes a `0–24` blur radius slider, and both modes support shadow toggle, radius (`0–64`), and opacity (`0.0–1.0`). Configured through `GlassOptions` in `smooth-compose`.
- **Press styles & custom logo:** App icon press animation styles (`Bubbly`, `macOS`, `Windows`) and a custom logo image picker (`look.logo`) replacing the built-in mark on the Start button and Welcome/Settings views.
- **Wallpaper Engine & Spotify SMTC:** Lists Wallpaper Engine projects with `All` / `Wallpaper Engine` / `Windows` tabs, Active/Recent badges, CLI switching, and Pause/Play + open footer. Adds Spotify shuffle/repeat controls, `home.prefer_spotify`, and fallback accent colour.
- **Community PR integrations:** Includes **#11** (synced LRCLIB lyrics via `home.lyrics`, wireless dongle mouse battery via `bar.mouse_battery`, custom JSON metric widgets via `Island::Custom` / `[[widgets]]`, search unit conversions) and **#119** (AI provider logos, `Detail::Accounts`, `Ring::{Single, Dual, Off}`, `ai.{logos, names, numbers, antigravity}`, `claude_keep`, and Antigravity CLI support). **#52** and **#75** are already in `v0.6.0`.
- **Autostart, tray & window fixes:** Elevated Task Scheduler logon task (`\Smooth`, `HKCU\...\Run` fallback), UIPI message filters and elevated tray right-click handoff, `SPI_SETWORKAREA` loop guard, `Win+D` desktop coverage checks, and the bar/Alt+Tab preview fixes above.

## Licence

[CREDITS.md](CREDITS.md) says who made what. The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
