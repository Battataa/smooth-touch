## New in 0.7.1-touch.1

### New

- **iPadOS-style Liquid Glass Touch Keyboard**: dock left, right, or bottom above the bar, drag freely with mouse or finger, long-press accents, built-in WinRT voice dictation, and smart tablet double-tap auto-open without scroll false positives.
- **Multi-VPN and System Proxy island**: borderless Miller Natural Earth 50m world map, 150 vector country flags, mouse pan and zoom, 120 Hz finite animations, native Windows System Proxy editor, and multi-provider support (NordVPN, Mullvad, Windscribe, Tailscale, Proton VPN, WireGuard, and generic Windows tunnels).
- **Apple-style Liquid Glass Watch-Only Wallet**: multi-chain public-address portfolio (Solana, Ethereum, Base, Arbitrum, Polygon, Optimism, Bitcoin), 1-click EUR/USD toggle, Privacy Mode, translucent glass passes, Direct2D sparkline, native ISO QR Receive card, and 120 Hz finite animations.
- **Zero-Storage Password Manager island**: bridges official local CLIs (Proton Pass, NordPass, Dashlane, 1Password, Bitwarden, KeePassXC) with private Windows clipboard (excluded from Win+V, 20s auto-clear) plus an offline BCryptGenRandom password and passphrase generator.
- **Tablet & Surface Pro extras**: Liquid Glass notifications, attached T3 Code AI chat drawer with dictation and screenshots, word-by-word synced lyrics, emoji picker in Start, BLE/HID/Xbox peripheral batteries, and native ARM64 EcoQoS optimizations.

## New in 0.7.1-light.1

### New

- **The music pill can stay when the bar hides**: "Keep the pill while music plays", under Settings → Bar. It goes away with the music, and in full screen. Off at first.
- **Alt+Tab as 3D cards**: Settings → Alt+Tab → Look of Alt+Tab. Turn them with Tab, the arrow keys or the mouse wheel, or click one. The grid stays the standard.
- **Discord on the bar**: mute, deafen and leave the call from a pill of its own, see new messages, and open recent chats and servers. Turn it on under Settings → Steam and network → Discord. It reads Discord's own window, so it needs no account, and is there while Discord runs. Servers you scroll past in Discord are remembered, in the same order. Tried with one version of Discord only: with another, some of it may be missing.
- **Less memory while you do other things**: once Smooth has not been used for a while it lets go of what it does not need in RAM, by itself.
- **Alt+Tab without its background**: turn off "Background of Alt+Tab", under Settings → Alt+Tab, and only the windows are shown. Works with the grid and the cards.

### Fixed

- Smooth no longer starts with Windows as administrator. Whoever had it that way is moved to the usual start, with no question from Windows. While a program that runs as administrator is in front, its keys may not reach Smooth; to have that back, start Smooth with "Run as administrator".
- A click on the media player opens the browser tab that is playing, not only the browser.
- The address of an online calendar (.ics) is kept when you paste it and close the settings without pressing Enter.
- Tray icons that came without a picture are asked for again, and so are those of programs without a window of their own. If Discord is still missing for you, please say so.
- The list of programs that use the network counts IPv6 too, and says when the speeds need Smooth to run as administrator.

### New from Smooth 0.7.1

- Notifications show at once again. In 0.7.0 they could come many seconds late, or only with the next one.
- A click on a notification of Discord, and of many other programs made with Electron, leads to the chat it is about.

## New in 0.7.0-light.1

### Fixed

- Dragging files or text over the bar no longer closes Smooth. This was broken in light.8 and light.9.
- Tray icons that were missing until Smooth was started again are asked for once more, and pinned ones are known again after a restart.
- The bar no longer leaves and comes back when a screenshot tool covers the screen, and it hides where Lossless Scaling fills the screen.
- A maximised Windows Terminal leaves no gap at the edge, and the login code is taken instead of an order number next to it.
- The buttons of the music are spaced evenly, in the pill and in the home panel.
- The dots under the icons stay in place while a bar at the top magnifies, and the light of a click stays inside the highlight.
- What a click on the clock opens is a plain choice now, the calendar or Home: Settings → Home panel.

### New from Smooth 0.7.0

- The bar can stand upright at the left or the right edge: Settings → Bar → Place on the screen. Our stats pill, the magnified icons and the panels go along with it.
- 40 languages. Arabic and Persian are laid out from right to left.
- USB sticks and external disks can be opened and ejected in the quick settings.
- AI limits show the session and the week together, and several accounts of Claude Code. The pill can tell about Copilot and OpenCode, too.
- A hidden bar can come out when a program wants attention, and apps whose tray icon blinks turn amber.
- The menu of an app lists the files it opened last. A right click on a message keeps its app quiet from then on.
- A second calendar below the days, the weather of where you are, and a tile for the second screen as with Win+P.

### Good to know

- The clipboard list is encrypted on the disk now. If you go back to an older version, it starts with an empty list.
- The stats pill, the graphics card, the animations, the notification island, Steam and Liquid Glass are those of Smooth Light, as before.

## New in 0.6.1-light.9

### Fixed

- The accent colour you choose is used again. In light.8 Smooth ignored it and took one from the wallpaper. Your choice was kept, so it is
  back as soon as you update.

### New

- Shadows can wait until something is open: "Shadow only when expanded", under Settings → Appearance. The pills on the bar have no shadow
  then, and it fades in with the panel. Off at first.
- The processor and the graphics card have circles in the shared stats pill, like the memory and the disk.

## New in 0.6.1-light.8

### Music and lyrics

- Lyrics show line by line in the pill, and all of them in Home, where a click jumps to a line. If you had them on, they stay on.
- With Spotify's DJ, songs that are cut short get their lyrics too. This is new: if the words run ahead or behind, please say so.
- When the lyrics site does not answer, Smooth asks again after a few seconds instead of a minute.
- The player shows its own volume, and it is there as soon as the panel opens.
- The pill can show how far the song is with a thin line, and leave out players you choose.

### Liquid Glass and updates

- "Reset Liquid Glass" puts its sliders and the tint back to the defaults. It is at the end of "Liquid Glass options".
- The window about a new version shows what has changed, and nothing else.

### From the original Smooth

With everything new by fursonek and contributors up to 29 December 2026, except what is listed further down.

- **Start**: drag pinned apps into order and make folders, see all apps as a list, choose its size and where it opens.
- **The pill**: choose what it shows at rest. It can show Caps Lock, brightness and finished downloads.
- **The bar**: what an app offers in its menu, badges, a recycle bin, an island for virtual desktops, and use with a finger.
- **Notifications**: a card in a corner, reminders before events, and quiet while your screen is shared.
- **More**: seven days of weather, a calendar behind the clock, a stopwatch, copying the text in a picture, and QR codes for links.
- **Settings**: any page, or all of them, can be put back. New sliders for shadows and corners, and contrast themes are followed.

### Fixed

- A timer goes on after a restart of Smooth or Windows.
- File dialogs no longer leave an empty icon on the bar.
- Store games in full screen are on the bar, and Alt+Tab gets out of them.
- A second click on the button that opened Start or a panel closes it.

### Different from before

- Your settings are taken over. Three are gone: the fixed width of the pill with lyrics, the shuffle and repeat buttons on the music card
  (they are still in the pill when you point at it, if there is room), and "Open Start above the logo", which is now "Where Start opens".
- This edition keeps its own stats pill, graphics card panel and animations. So these parts of the original are not in it: "End task" in
  the lists of programs, choosing a drive or a network adapter, and its correction of the processor load before Windows 11 24H2.

## About this edition

An unofficial edition of [Smooth](https://github.com/fursonek/smooth), the taskbar and Start replacement for Windows 11. It is built on
[123gg456atonix's Liquid Glass fork](https://github.com/123gg456atonix/smooth/releases/tag/v0.6.0-fork.2) and keeps the glass live,
at much less cost.

**Made by many people:**

- [fursonek and the Smooth contributors](https://github.com/fursonek/smooth): Smooth itself
- [123gg456atonix](https://github.com/123gg456atonix): the Liquid Glass fork this is built on
- [SaMaili](https://github.com/SaMaili/liquid-glass-renderer): the model for how the glass bends and splits light
- [Darkmuzishn0001](https://github.com/Darkmuzishn0001): the new animations, the search at the bottom of Start, islands per screen
- adame: the T3 Code chat
- [ChamathSadaru](https://github.com/ChamathSadaru): notifications at the top of the screen
- [avram-florin](https://github.com/avram-florin): the fix for notifications writing to the disk without end
- [Tanuj-Sood](https://github.com/Tanuj-Sood): lyrics, mouse battery, custom widgets, unit conversion
- [SinghZoren](https://github.com/SinghZoren): logos and rings for the AI limits
- [basarersek](https://github.com/basarersek): the 3D cards of Alt+Tab
- [Kanggod9](https://github.com/Kanggod9) and Phạm Thanh Huy: fixes for missing tray icons

**This is a beta, tested on one PC.** Problems with it belong here, not with the original projects.

## Getting this version

**From light.4 or older you have to do it by hand once**, because those versions never look for new ones: quit Smooth, put the new
`smooth.exe` in place of the old one and start it. If you used `--install`, run `smooth.exe --install` again with
the new file.

**From light.5 on it updates itself.** The pill tells you when there is a new version of this edition, and one click brings it. Nothing is
installed without that click. To switch it off: *Settings* → *About* → *Look for new versions*.

![New in light.5: Steam games, a bar with a left and a right end, the graphics card in detail, choosable quick settings](docs/images/light-5.webp)

*Drawn by Smooth itself with sample content; the live glass looks different on a real desktop.*

## New in 0.6.1-light.7

**Better**

- Moving games in the Steam panel is calmer. The others stay where they are, a line shows the gap your game will go into, and they make
  room once, when you let go.
- The game you hold is a little smaller, so that it does not hide the line. It stays under the pointer, and glides to its place however
  fast you moved it.
- **From the original Smooth**, with everything by fursonek and contributors up to 29 December 2026:
  - Win+E and folders open with the file manager you use, if it has registered itself for folders.
  - A right click on another app goes straight to its menu, without a click to close the first one.
  - The glow at the edge of the screen that calls a hidden bar can be switched off.

**Fixed**

- Windows' question whether a program may make changes comes to the front, instead of waiting behind other windows.
- Smooth starts with Windows again after its file was moved.
- White tray icons turn dark on light glass, so that they can be seen.
- An app has its own icon again when the picture you chose for it is gone.
- The sound after changing the volume plays at the new volume, and not at all while the sound is off.
- Events in calendars that write the time with a small "z" are at the right hour.
- With Blur, the glass of the bar no longer flashes when something opens above it.

**Your settings**

- **Your settings stay as they are.** Only light.6 put its own look in place of them, once. If you skipped it, nothing of yours is
  changed.
- If light.6 did change yours, you can still go back: *Settings* → *Privacy* → *Settings from a file* → *Load…*, and choose
  `config-before-light-6.toml` in `%LOCALAPPDATA%\Smooth`.

## New in 0.6.1-light.6

- **New standard settings**: a dark look with a blue accent and calm animations, slightly smaller; computer stats in one pill; Start above
  its logo; Steam and the graphics card on the bar; notifications at the top of the screen; a clock with seconds. The bar makes
  room for windows that cover it. Liquid Glass is clearer and deeper. A first start still begins with Blur.
- The size slider works live: the bar, the panels and the settings grow and shrink while you drag it.
- The buttons that come to the song under the pointer, and the colour picker, move with every frame of the monitor.
- Fixed: the accent colour you choose is shown as it is, where blues and dark colours became pale on dark glass; the Steam pill stays away
  on a computer without Steam.

## New in 0.6.1-light.5

**New in this edition**
- **Your Steam games on the bar**, as covers: click one to play, drag it to its place, right-click it for more. Downloads are on top.
- **The graphics card in detail**: a second tab with its memory, temperatures, clocks, power and fan, from the driver of AMD or NVIDIA.
- **Computer stats in one pill**, if you like: *Islands* → *Computer stats in one pill*.
- **Start above its logo**, as a panel of its own, if you like: *Bar* → *Open Start above the logo*.
- **Updates**, as described above.
- A click on a notification opens what it is about, such as the chat, when its app listens for clicks.
- Smoother from the window previews of one app to those of the next: panels no longer slide past each other.
- Fixed: notifications you cleared came back after a restart; a Steam download that was called off stayed on the bar as paused; memory
  kept growing, because Windows keeps a part of every magnifier that is closed.

**From the original Smooth**, with everything by fursonek and contributors up to 29 December 2026
- A left and a right end for the bar, a layout as in Windows, and settings for each screen. Choose its distance from the edge and any size
  from 70 to 150 %.
- A search in the settings, and settings that can be saved to a file and loaded from one.
- Quick settings you choose and put in order, with new tiles: dark mode, airplane mode, hotspot, VPN, battery saver and mute.
- Connect Bluetooth headphones and speakers, and see the batteries of Bluetooth devices.
- Seconds, date and symbols next to the clock, and the language of the keyboard.
- Many fixes for games in full screen, several screens, Alt+Tab, the search, the calendar and icons in the background.

**From 123gg456atonix's newer versions**
- A colour wheel for the accent colour, a much faster search for files, and apps you can drag onto the bar from the Explorer.
- An island for the batteries of your devices, the programs that use the network, and buttons for the music when you point at the pill.

## New in 0.6.0-light.3

- **How busy the graphics card is**, on the bar and with the programs that use it most.
- **Settings in four groups**, with pages of their own for music, Steam, devices and the AI.
- **New animations**, by Darkmuzishn0001.
- **Chat with T3 Code** in the panel of the AI limits, by adame.
- **A button to close a window** in Alt+Tab.
- **The search is at the bottom of Start.**
- Liquid Glass looks clearer when you switch it on for the first time. It is still off at first.
- Fixed: glass that moves keeps up with fast monitors; panels no longer hitch when springs are off; the lists of programs for memory and
  processor are there at once; Alt+Tab no longer begins with an old picture when the bar is hidden.

## Everything this edition adds to the fork

What light.4 already had, compared with 123gg456atonix's v0.6.0-fork.2. New in 0.6.0-light.3: ★

**Glass and motion**
- Live Liquid Glass that costs much less. It only looks at what is behind the glass, slows down when nothing moves, and stops when a
  full-screen program hides the bar.
- ★ Glass that moves is drawn once for every frame of the monitor.
- ★ Islands open, close and switch along drawn curves, and content slides instead of fading. Springs can be switched off.
- ★ App icons grow together with their island, if you like, and windows minimise into their icon.

**The bar**
- Steam downloads, with the game's picture, a speed graph, pause and resume. A second click opens Steam.
- ★ The graphics card, with a graph and the programs that use it most.
- ★ With several screens, choose which islands the others show.
- Speeds in MB/s or Mbps, for downloads and the network.

**Music**
- Choose what stands beside the song: the sound wave, the buttons, or the buttons with a progress bar.
- Drag the playback bar in the pill or in quick settings, or turn the mouse wheel on it for five seconds at a time.
- A music player in quick settings (Win+A), with a button to switch between players. Off at first: *Music* → *Player in quick settings*.

**Notifications, panels and settings**
- Notifications at the top of the screen, in glass, with a countdown ring and stacking. You choose their size, speed and screen.
  By ChamathSadaru.
- ★ Chat with T3 Code: your threads, new ones, dictation and pictures of the screen. It needs T3 Code on the same PC, and can be
  switched off under *AI and T3 Code*.
- ★ A button to close a window in Alt+Tab.
- ★ The search at the bottom of Start.
- ★ The daily brief opens from the date and time you click, and their buttons stay while a panel is open.
- ★ Settings in four groups: Look, Bar and panels, Apps and connections, System.

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

**Fixed**
- Notifications could make Windows write to the disk without end. Based on work by avram-florin.
- Window previews flickered, most of all while a video was playing.
- The colour picker flickered and could show the window underneath.
- Panels opened with a visible jump in quality, and pills jittered at the end of opening.
- A hidden bar came back with an old picture in its glass, and the light at the edge flickered twice. ★ The same picture in Alt+Tab.
- ★ The lists of programs for memory and processor came a second late.
- The fog symbol in the weather was a white box.
- Several ways in which memory kept growing.

## What the fork already added to Smooth

Compared with the official Smooth 0.6.0, you also get all of this. It came with 123gg456atonix's fork.

- The Liquid Glass material, with sliders for refraction, depth, dispersion, frost, light, splay and border. It can change to Blur in
  full-screen programs.
- Sliders for the blur, and for the size and strength of the shadow.
- Wallpaper Engine: choose, pause and resume its wallpapers from the bar.
- Shuffle and repeat for Spotify, and Spotify can go first when several players are open.
- Lyrics in time with the song, the battery of a wireless mouse, widgets of your own, and conversion of units in the search.
  By Tanuj-Sood.
- Logos and rings for the AI limits, and the limits of Antigravity. By SinghZoren.
- Three ways for icons to answer a press (Bubbly, macOS, Windows), and a logo of your own.
- Previews of minimised windows on the bar and in Alt+Tab.

## What it costs

Ryzen 5 7500F, Radeon RX 9060 XT, one 1080p screen at 144 Hz, live glass on, nothing being touched:

| | The fork (v0.6.0-fork.2) | Smooth Light |
|---|---|---|
| Graphics card | 11–14 % | 0.2–1.3 % |
| Processor, of one core | 36–44 % | 0–12 % |
| Memory | 208–254 MB | about 220–290 MB, nearly 400 MB for a while in heavy use |

These are short measurements of the first version on one PC, so yours will differ. This version, a few minutes after its start on the same
PC, took 1–2.5 % of one core with nothing being touched, and 250–300 MB. With a window
moving fast behind the bar, Smooth Light took 3–4 % of the graphics card and 15–26 % of one core.

## Getting it

1. Quit any other Smooth first. This one takes its place and **shares its settings**, in `%LOCALAPPDATA%\Smooth`. Keep a copy of
   `config.toml` from there if you may go back.
2. Run `smooth.exe --try` to see it beside your normal taskbar, or `smooth.exe` for the real thing.
   `--quit` ends it, and `--restore` brings the Windows taskbar back.
3. Live glass is **off at first**. In the settings: *Appearance* → *Material*. Notifications at the top, Steam and the graphics card are
   on from the start for new users.

**Windows will probably warn you**, because the file is not signed. With Smart App Control on, Windows may refuse to
run it at all. Please do not switch that off for Smooth: keep the version you have. Compare it with `SHA256SUMS.txt`, or build it from the source.

## Good to know

- Needs Windows 11 on x64. Tried on build 26300 only, with one AMD graphics card and one screen.
- Memory is usually around 250 MB. It can jump for a moment when a lot is happening, and comes back down by itself.
- This version takes in a lot from the original, so it is a big step. If something is wrong, the older versions are still there to go back to.
- Updating by itself was tried from light.6 to light.7 on one PC. If it does not work for you, please say so.
- The T3 Code chat was tried with sample data only, not with a real conversation.
- Windows shows its own notification pop-ups too, until you turn on *Do not disturb* in Windows.
- Some of the new settings are in English only.

## Credits and licence

By [fursonek and the Smooth contributors](https://github.com/fursonek/smooth), [123gg456atonix](https://github.com/123gg456atonix),
[SaMaili](https://github.com/SaMaili/liquid-glass-renderer), [ChamathSadaru](https://github.com/ChamathSadaru), [avram-florin](https://github.com/avram-florin),
[Darkmuzishn0001](https://github.com/Darkmuzishn0001), adame, [Tanuj-Sood](https://github.com/Tanuj-Sood), [SinghZoren](https://github.com/SinghZoren),
[basarersek](https://github.com/basarersek), [Kanggod9](https://github.com/Kanggod9) and Phạm Thanh Huy. `CREDITS.md` in the source says who did what.
The changes new in this edition were written with Claude, an AI model by Anthropic.

Free software under the GNU GPL, version 3. The full source is in the zip next to the program.
