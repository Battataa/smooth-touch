# Tablet and optical glass checks

Build with the Windows SDK installed. The compose build script uses the host SDK's fxc.exe for both the ARM64 and x64 targets. A build without that compiler uses native glass.

Run `.\target\release\smooth.exe --try`. The Windows taskbar and system key bindings stay in place. Use Smooth's own launchers and Clipboard button during this trial. Quit the trial with `.\target\release\smooth.exe --quit`.

## Controls

In Settings → Bar → Touch, select **On** for a manual trial. **Automatic** uses the touch digitizer count and Windows' convertible slate metric. Devices whose firmware does not report attachment changes may need the manual setting.

```toml
[touch]
tablet_mode = "auto" # "auto", "on", "off"
palm_rejection = true
tablet_utility_island = true
direct_scrub_sliders = true

[look]
glass = "live"
glass_style = "liquid_optical" # "standard", "liquid", "liquid_optical"
```

Merge the keys into existing sections if editing config.toml. The default glass style is standard.

## Surface Pro checklist

1. Attach and detach the keyboard in Automatic mode. Check for the extra four buttons and wider app spacing. Switch to Off and confirm the usual bar, mouse, pen and keyboard behavior. Switch back to On.
2. Tap beside a small control, scroll a long list and tap to stop it. Check long-press menus, horizontal Clipboard filters, and pulling a panel toward the screen edge to dismiss. Hold a pen near the bar while resting a palm beside it. Try a fingertip again after moving the pen away.
3. Tap Start search, the Clipboard filter and a Home to-do or calendar field. Check that the touch keyboard opens once, the field stays above the keyboard and the layout returns after dismissal.
4. Maximize a regular app with the pointer away from the bar. Pull the center handle inward. Release before 26 DIPs to cancel, at 26–127 DIPs to reveal the bar or at 128 DIPs or more to open the switcher. Repeat at the top edge with the direction reversed. Fullscreen games with **Step aside for games** enabled take priority.
5. Swipe left and right across Apps with several windows open. Swipe the media pill left for next and right for previous. Drag horizontally from the left half of the status island for volume or from the right half for brightness. The right half also uses volume if the display has no brightness control. Check the pill indicator. Turn off direct scrubbing and repeat.
6. In the switcher tap a live card to activate it. With a disposable window, drag up 110 interface units and return before lifting to cancel. Repeat and release above the threshold to request a close. Drag a card horizontally at least 76 units and release within 36 units of either edge to place it in that half of the work area. Check the preview and repeat on the opposite edge. Minimized windows show icons.
7. Test the utility buttons in order. Select a screenshot region, open Clipboard, type in a scratch document and tap Undo, then open a menu in that app and tap Escape. Test the utility island toggle. With screenshot notifications and Clipboard enabled, hover with the pen over an app, tap a screenshot pill to annotate in the existing editor, then drag a second shot into a document.
8. Enable Windows transparency. In Settings → Appearance choose Live and compare Standard, Liquid Glass and Optical over colorful details, a white window and dark text. Check the Optical status line. Check both themes and the Tint slider. Inspect opposite corner glints, quiet horizontal edges, the absence of an inset ring and the fading finger light. Rotate the device. Toggle Battery Saver and confirm native fallback.
9. For idle measurements let animations settle with a static desktop, then record private working set, process CPU time and GPU engine activity. Check the Optical status before recording. Open and close a panel repeatedly and confirm that memory settles. Repeat with a moving background and with the panel closed.

## Rendering and fallback

Liquid Glass uses Composition with a one-physical-pixel diagonal edge. Optical uses one blocking DXGI duplication worker per visible output. The acquired resource stays on the GPU. The UI thread queues cropped copies, then acknowledges the frame. The worker's timeout lets it notice shutdown. Dirty and move rectangles restrict redraws. Each visible lens has a crop and a two-buffer Composition swap chain under the shared tint and foreground. The shader uses a rounded-rectangle distance field, a binomial blur, dispersion, luminance-dependent edge light and a local ripple. The native brush remains behind it.

Protected frames drop the optical tiles until a usable frame arrives. Battery Saver, disabled transparency and non-live backgrounds bypass capture. If capture initialization or presentation fails, switch away from Optical and back to retry. Display affinity can also hide Smooth from other screen-capture tools while Optical is running.

Run `cargo test -p smooth-compose synthetic_lens -- --ignored` on an interactive GPU desktop to check presentation, damage filtering and masked-frame cleanup without capturing the desktop.
