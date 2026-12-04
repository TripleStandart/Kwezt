# Editing Kwezt in Godot

Who this is for: whoever takes over Kwezt. It says what you can change from the Godot editor,
what lives outside Godot (on purpose), and which parts are reusable addons for other projects.

Open the project: start Godot 4.7.2, choose **Import**, pick `app/project.godot`.
To run it with real tasks you also need the Rust core library once:
`cd gdext && cargo build --release && mkdir -p ../app/bin/linux && cp target/release/libkwezt_gdext.so ../app/bin/linux/`.

## What you change where

| What | Where | In the editor? |
|---|---|---|
| App colours, corner rounding, border width, text size | `app/ui/kwezt_palette.tres` | Yes: double-click it, edit in the Inspector |
| Colours of the quick-add word chips (day, time, repeat…) | `kwezt_palette.tres` > Extra | Yes |
| Ready-made looks users can pick (Daylight, Ember, Ocean) | `app/ui/palettes/*.tres` | Yes: duplicate one to add a look, it appears in the app automatically |
| How the palette turns into button/text box/menu styles | `app/addons/theme_palette/theme_palette_builder.gd` | Script editor |
| Default widget colours | palette (`widget_background` extra + accent/text/muted/bad) and `WidgetStyle.kt` | Palette yes; the Kotlin fallback is outside Godot |
| Celebration banner (length, colours, size) | `app/addons/toast/toast.gd` exports, set in `main.gd` `_build_ui` | Script editor |
| Frame rates when active / idle / in background | `app/addons/perf_kit/idle_governor.gd` exports | Script editor |
| Focus tab (pomodoro card) | `app/screens/focus_screen.tscn` | Yes: open it in the 2D editor, move/restyle nodes, edit texts in the Inspector |
| Label styles used by scenes | Theme Type Variation `TitleLabel`, `HintLabel`, `DisplayLabel` (from the palette) | Yes |
| App frame: title, Favor line, quick-add row, tab buttons, scrolling area | `app/ui/shell.tscn` | Yes. Keep the tab buttons in the order of `TABS` in `main.gd` |
| Every tab: Today, Calendar, Tasks, Habits, Focus, Shop, Progress, More | `app/screens/*_screen.tscn` | Yes: open in the 2D editor. Where a card's contents depend on the data or the device (More, Habits, Shop), the scene has an empty *Slot box the card is drawn into; move a slot to reorder |
| Building blocks (card, task row, habit row, event row, agenda row, day cell, chip, stat, badge tile, chest button) | `app/ui/components/*.tscn` | Yes: change once, every screen follows |
| Icons (tabs, buttons, rows) | `app/ui/icons/*.svg`, names in `icons.gd` | Yes: drop in a white-stroke SVG (Lucide, ISC licence); the theme tints it, `icon_max_width` sizes it |
| Rows inside Shop sections, bad-habit cards, charts | `app/main.gd`, `app/ui/*.gd`, `app/devices_card.gd` | Script editor (built in code, see below) |
| Guide page texts | `app/ui/guide.gd` | Script editor |
| Window size, renderer, version, Android/Linux/Windows export | Project > Project Settings, Project > Export | Yes |
| Desktop window: widest column, smallest window | `shell.tscn` root (`max_column_width`), `main.gd` `_ready` (`min_size`) | Yes / script editor |
| App icon | `app/icon.svg` (Android, Linux), `app/icon.ico` (Windows exe and window) | Replace the files |
| Rules, economy, sync, adapters | `core/` (Rust) | No, by design (shared with the Android widgets and CLI) |
| Android widgets, quick capture, Quick Settings tile, reminders | `android/` (Kotlin) | No, by design (must open without starting Godot, under 300 ms) |
| Game hooks (RetroArch, launcher gate, Steam) | `core/src/bin/kwezt-games`, `overlay/` (Godot project) | Overlay yes, the rest is Rust |

**Honest summary:** everything visual in the Godot app is editable inside the Godot editor, and the
look is now a resource you edit in the Inspector. The app frame and every tab are real scenes you edit by
dragging nodes; the other screens are still built by GDScript, so for those you change layout in
the script editor until they are moved to scenes too. The Rust core and the Kotlin widgets are deliberately outside Godot because the fixed
decisions require them (shared rules, instant widgets); Godot talks to them through
`KweztCore` (GDExtension) and the `KweztNative` Android plugin.

## Testing the UI without a phone

- `app/native/native_standin.gd` stands in for the Android helper on a computer: every method
  the app calls on the phone has a twin there with sample data. Turn it on with Project Settings >
  kwezt/debug/native_standin (or `KWEZT_NATIVE_STANDIN=1`) and the phone-only cards (Widget look,
  Phone calendar, reminders, start-up times, inbox) appear when you press Play in the editor.
  Keep it in step with `KweztNativePlugin.kt`.
- `app/tools/screenshots.gd` saves a picture of every tab, in any look and text size:
  `godot --path app -s res://tools/screenshots.gd -- out_dir ocean 30` (on a server, wrap it
  in `xvfb-run`; `KWEZT_SHOT_HEIGHT=2000` for long screens).
- `app/tests/test_big_text.gd` fails when anything runs off a phone screen at the biggest text
  size; `app/tests/test_touch_guard.gd` checks scrolling vs tapping.

## Reusable addons (copy into any Godot 4.4+ project)

Each folder in `app/addons/` except `kwezt_native` has no Kwezt code in it. Copy the folder into
another project's `addons/`; the classes are available at once (enabling the plugin is optional).

- **theme_palette**: `ThemePalette` resource (colours, rounding, border, text size, extra named
  colours; save/load JSON; list saved looks) and `ThemePaletteBuilder.build(palette) -> Theme`,
  a complete non-default look for every common Control.
- **toast**: `Toast` node, pop-up banners with a queue, fade, per-message colour, tap to dismiss.
- **perf_kit**: `IdleGovernor` (low-processor mode, frame cap that drops when idle and in the
  background, `poke()` for animations) and `StartupClock` (first-frame time against a budget).
- **pomodoro**: `Pomodoro` node, focus/break timer with `tick`, `started` and `round_ended`
  signals and a replaceable clock. No UI, no saving.
- **mobile_ui**: `TouchGuard` (phone touch rules for every ScrollContainer: a finger must move
  more than the touch slop before it scrolls, a still tap clicks or focuses, sliders move only on
  sideways drags, flings) and `TextFit` (long tick-box and button texts wrap at big text sizes).
- **json_store**: `JsonStore`, a JSON settings file with defaults, atomic saves and
  `reload_if_changed()` that notices edits by other processes (widgets, sync).
- **widget_bridge**: `WidgetBridge`, publishes JSON snapshots for Android home-screen widgets (or
  desktop tools) and asks the native plugin to redraw; skips unchanged data. The Kotlin side is
  in `WidgetSnapshot.kt.txt`.

Tests: `app/tests/test_godot_kit.gd` (run with
`godot --headless --path app -s res://tests/test_godot_kit.gd`).

## Still to do to make more of it editable

1. Move each remaining screen from code into its own scene, following `app/screens/focus_screen.tscn`:
   layout in the `.tscn`, nodes found with `%UniqueName`, long-lived state in a node owned by
   `main.gd` (like the Pomodoro), colours from theme type variations. Best done screen by screen.
2. Generate the Kotlin widget defaults from the palette at export time (an export plugin step in
   `addons/kwezt_native/export_plugin.gd`), so `WidgetStyle.kt` needs no hand-kept colours.
3. Move the remaining hand-made `StyleBoxFlat`s in `main.gd` (cards, banner) to theme type
   variations so they follow the palette's rounding too.
