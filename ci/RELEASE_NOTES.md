**Test build, not a usable app yet.** Spike 1 measures whether Godot starts fast enough on your phone
and whether native quick capture opens in under 300 ms. Nothing is graded or synced yet.

**New in 0.1.1:** a home-screen quick-capture widget, and the journal now scrolls with a finger drag.
It installs over 0.1.0 and keeps your inbox.

| File | For |
| --- | --- |
| `kwezt-android.apk` | Android phone (Android 7 or newer, 64-bit; nearly every phone since 2017) |
| `kwezt-linux-x86_64.tar.gz` | Linux Mint (64-bit PC) |
| `kwezt-windows-x86_64.zip` | Windows 10/11 (64-bit PC) |

### Android

1. On the phone, open this page and tap `kwezt-android.apk`. *You see:* the download finishing.
2. Tap the downloaded file. If Android asks, allow your browser to "install unknown apps", then tap **Install**.
   Play Protect may warn about an unknown developer: tap **More details → Install anyway**.
3. **Measure cold start:** close Kwezt fully (swipe it away in Recent apps), wait 5 seconds, then open it.
   *You see:* "Journal ready in N ms" in green (within the 1500 ms budget) or red (over). Repeat 3 times;
   the "median" line shows your typical time.
4. **Add the tile:** swipe down twice from the top, tap the pencil (edit) icon, drag **Kwezt quest** into the tiles.
5. Tap the **Kwezt quest** tile. *You see:* a small "Quick capture" box with the keyboard up and
   "ready in N ms" under the text field. Type a task and tap **Add**. *You see:* "Saved to Kwezt inbox".
6. Open Kwezt. *You see:* your task in **Inbox** and the capture time (budget 300 ms) in **Quick capture**.
7. **Add the widget:** long-press an empty spot on the home screen → **Widgets** → **Kwezt** →
   drag **Kwezt quick capture** onto the screen. *You see:* a dark bar saying "New quest…".
   Tap it: the same capture box opens.
8. Bonus: long-press the Kwezt icon on the home screen and pick **Quick capture**.
9. In Kwezt, drag the page up and down with your finger. *You see:* it scrolls.

### Linux Mint

1. Download `kwezt-linux-x86_64.tar.gz` and double-click it, then extract `kwezt.x86_64`.
2. Right-click `kwezt.x86_64` → **Properties → Permissions** → tick **Allow executing file as program**.
3. Double-click it. *You see:* the Kwezt window with the start-up time.

### Windows

1. Download `kwezt-windows-x86_64.zip`, right-click it → **Extract All**.
2. Double-click `Kwezt.exe`. If SmartScreen says "Windows protected your PC", click **More info → Run anyway**
   (the test build is not code-signed).
3. *You see:* the Kwezt window with the start-up time.

Please send the numbers from steps 3 and 6 (Android) back in the Kwezt project.
