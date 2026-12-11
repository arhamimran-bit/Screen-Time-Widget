# Screen Time Widget

A tiny, private screen-time widget for Windows. It shows **where your laptop time actually goes**: how much is work and how much is entertainment, and **at what time of day** you're most productive.

> **Windows only** (Windows 10/11). It uses Windows APIs directly, so it won't run on macOS or Linux.

[![Download for Windows](https://img.shields.io/badge/Download-for%20Windows-3D8BFF?style=for-the-badge)](https://github.com/arhamimran-bit/Screen-Time-Widget/releases/latest/download/ScreenTimeWidget.zip)

![Screen Time Widget](docs/screenshot.png)

- **Native and tiny**: a single ~0.5 MB `.exe`. Uses about 10 MB of RAM and about 0% CPU. No Electron, no web view, nothing to install.
- **100% local**: no account, no server, no telemetry. Your data stays on your own disk.
- **Apps and websites**: tracks the app in front (VS Code, Discord…) and, with the small Chrome extension, the exact website (github.com, youtube.com…).
- **Your own categories**: put any app or site into Work, Entertainment, or anything you like. Everything else goes to *Other*.

---

## Download and install (no coding needed)

1. **[Download ScreenTimeWidget.zip](https://github.com/arhamimran-bit/Screen-Time-Widget/releases/latest/download/ScreenTimeWidget.zip)** (or pick a version on the [Releases page](https://github.com/arhamimran-bit/Screen-Time-Widget/releases)).
2. **Unzip it into a folder you'll keep**, for example *Documents* (not *Downloads*: the widget and the Chrome extension run from there).
3. **Run `ScreenTimeWidget.exe`.** The widget appears in the top-right corner.
   If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. This appears for any app that isn't code-signed (signing costs money every year); the full source code is right here.
4. **Right-click the widget → Start with Windows**, so it keeps tracking after a restart.
5. **Optional, to track websites:** install the Chrome extension.
   1. In Chrome, go to `chrome://extensions` and turn on **Developer mode** (top right).
   2. Click **Load unpacked** and choose the `extension` folder from the zip.
   3. Using several Chrome profiles? Do this in each one.

   Without the extension, all browser time shows as "Google Chrome". The extension only talks to the widget on your own computer (`127.0.0.1`).

The zip also contains `INSTALL.txt` with the same steps.

**Update to a new version:** right-click the widget → *Exit*, unzip the new version over the old folder, and run `ScreenTimeWidget.exe` again. Then click the reload icon (↻) on the extension in `chrome://extensions`, in every profile. Your history is kept.

**Uninstall:** right-click → untick *Start with Windows* → *Exit*, then delete the folder. Your history is in `%LOCALAPPDATA%\ScreenTimeWidget` (right-click → *Open data folder*); delete that too if you want it gone.

## Using it

- **Drag** to move it. It remembers a spot for each screen setup, so with a monitor plugged in it goes back to where you put it on the monitor, and unplugged it goes back to its laptop spot. **Today / 7D / 30D** switches between today and your daily average over the last 7 or 30 days.
- **Click the big number** (in 7D/30D) to switch between *average per day* and *total* for the whole 7 or 30 days, e.g. how many hours you spent in VS Code this month. In total mode the chart shows one bar per day (Mon, Tue… or the last 30 days), so you can compare days. Click again to switch back.
- **Click a bar** in the chart to see its exact time in a small box ("Mon Dec 1 · 3h 12m", or "8pm · 42m"). Click it again, anywhere empty, or on any other window to hide it. The chart's scale always fits your busiest bar, from 10 minutes up to 24 hours.
- **Click a category** to see every app and site in it, with their logos. Scroll with the mouse wheel.
- **Right-click** for the menu:

| Menu item | What it does |
|---|---|
| Always on top | Keep the widget above other windows. |
| Lock position | Stop it from being dragged by accident. |
| Start with Windows | Launch it automatically when you sign in. |
| Fun limit (earn it by working) | Limit Entertainment to half of today's Work (see below). Off by default. |
| Theme | Pick the widget's colors: *Original* (blue, orange, grey) or one color in shades: Blue, Sky, Indigo, Purple, Pink, Orange, Teal. Your history isn't touched. |
| Edit categories (config.json) | Add, move or remove apps and websites (see below). |
| Open data folder | Your settings and history. |
| Help | Opens this page. |

## Features

| | |
|---|---|
| **Hour-of-day chart** | 24 bars stacked by category. In 7D/30D each bar is your *average* for that hour, so patterns like "I work most at night" jump out. |
| **Peak hours** | "Work peaks 8pm–11pm": the 3-hour window when you do the most of it (in Today view: based on your last 7 days). |
| **Trends** | Each category shows ▲/▼ and by how much: Today vs your average over the last 7 days *up to the same time of day*, 7D/30D vs the previous 7/30 days. Green when it moves the way you want (more Work, less Entertainment). Appears once there's a week of history (two weeks for 30D). |
| **Smart idle detection** | Stops counting 2 minutes after you walk away (a mouse twitching on a wobbly desk doesn't count: keys, clicks and scrolling do, and so does moving the mouse for a second or more), but keeps counting while a video plays (any Chrome tab, or any app playing sound). The desktop, taskbar, Start menu and desktop widgets count as "Not tracking", unless a video is still playing on another screen. |
| **Calls win** | In a call on one screen and clicking around on the other? While you're in a call, the time goes to the call: an app using the microphone (Zoom, Discord…), or a call in a Chrome tab (Google Meet, Zoom web…), even muted or just listening to a class. |
| **Fun limit** *(optional)* | Entertainment can use at most half of today's Work: 1 hour of work earns 30 minutes of fun. A small pill shows what's left ("34m left"). When it runs out, a *Time's up* popup (with an alert sound) appears every minute while you're on Entertainment, and videos on that site are paused. Games and apps can't be paused, so for them the popup comes back 3 seconds after you close it and keeps taking the keyboard: no playing on. (A browser game counts as a game when it has `"count_while_video_plays": false`, see below.) Resets at midnight. |
| **Per-profile sites** *(optional, advanced)* | With several Chrome profiles, a site can count in a category only in one of them, e.g. YouTube is Entertainment in your *fun* profile but Other in your study profile. Each profile's rows in Other get a small coloured dot. |

## Add, move or remove apps and websites

Right-click the widget → **Edit categories (config.json)**. It opens in Notepad (or your code editor). Save, and the widget updates within a few seconds. Moving something to another category also re-sorts your past history; nothing is ever deleted.

- **Add a website**: in a category's `"sites"` list, add `{ "name": "Notion", "domain": "notion.so" },`. Subdomains count too (`youtube.com` also matches `m.youtube.com`).
- **Add an app**: in `"apps"`, add `{ "name": "Discord", "exe": "Discord.exe" },`. The exe name is in Task Manager → *Details*.
- **Move** something: cut its line and paste it into another category's list.
- **Remove** it: delete its line. Its time moves to *Other*.
- **Watch the commas**: every line in a list ends with `,` except the last one. If the file has a mistake, the widget shows "config.json error" in red and keeps using the last good version.

<details>
<summary><b>All config options</b> (new categories, ignore list, idle times, per-profile sites, limit settings)</summary>

```jsonc
{
  "day_starts_at_hour": 0,            // 0 = the day resets at midnight
  "ignore": ["SomeOverlay.exe"],      // never tracked; their past time is hidden too
  "categories": [
    {
      "name": "Work",
      "color": "#3D8BFF",
      "icon": "",               // a glyph from the "Segoe Fluent Icons" font
      "goal": "more",                 // "more" | "less" | "": colours the trend arrows
      "idle_secs": 120,               // stop counting after 2 min without keyboard/mouse
      "count_while_video_plays": true, // ...unless a video/audio is playing
      "apps": [ { "name": "VS Code", "exe": "Code.exe" } ],
      "sites": [
        { "name": "GitHub", "domain": "github.com" },
        { "name": "Play Console", "domain": "play.google.com/console" }  // only part of a site
      ]
    }
  ],
  "other": { "name": "Other", "color": "#8E8E93", "icon": "", "idle_secs": 120 }
}
```
*(`//` comments are only for this explanation; JSON files can't contain them.)*

- **New category**: copy a whole category block and give it a new name and colour.
- **Colours**: the `"color"` values are used with the *Original* theme. Any other theme from the right-click menu colours the categories for you (1st category vivid, 2nd light, the rest deep, *Other* muted).
- **Per-item rules**: any app or site can override `idle_secs` and `count_while_video_plays`. A browser game can use `"idle_secs": 60, "count_while_video_plays": false`, so it only counts while you're actually playing (and the fun limit treats it as a game).
- **Only in one Chrome profile**: add the Google account that profile is signed in with: `{ "name": "YouTube", "domain": "youtube.com", "account": "you.fun@gmail.com" }`. In your other profiles it goes to *Other*. Give each profile a dot colour with a top-level `"accounts": [{ "email": "you.work@gmail.com", "name": "work", "color": "#F4511E" }]`.
- **Fun limit settings**: the menu switch uses half of Work. For a different share, add a top-level `"limit": { "category": "Entertainment", "earned_by": "Work", "ratio": 0.5, "popup_every_secs": 60 }` (`ratio` 1.0 = as much fun as work).

</details>

## Privacy

Everything stays on your computer. The widget makes no internet connections: it only listens on `127.0.0.1` for the Chrome extension, which sends the current site's address, whether a video is playing, and the profile's account email (used only for per-profile rules). Nothing about page contents is read or sent.

To know whether you're at the computer, Windows tells the widget when a key, click, scroll or mouse movement happens. It only notes **when**: which key you pressed is never read, saved or sent ([`src/input.rs`](src/input.rs)).

| Where | What |
|---|---|
| `config.json` | Your categories |
| `days\YYYY-MM-DD.json` | One small file per day: seconds per app/site, plus seconds per hour |
| `settings.json` | Widget position (one per screen setup) and switches |
| `icons\`, `apps.json` | Cached logos |

The folder is `%LOCALAPPDATA%\ScreenTimeWidget` for the downloaded app, or the project's `data\` folder when you build it yourself.

---

## For developers

### Build from source

You need [Rust](https://rustup.rs). Any Windows toolchain works. Without Visual Studio, use the GNU toolchain, which needs nothing else:

```sh
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
git clone https://github.com/arhamimran-bit/Screen-Time-Widget.git
cd Screen-Time-Widget
cargo build --release
```

Run `target\release\ScreenTimeWidget.exe` and load `extension\` as an unpacked extension. A build from source keeps its data in the project's `data\` folder (git-ignored), so keep the folder where it is. Set `STW_DATA_DIR` to point it at another folder, e.g. one with fake data for testing UI changes.

`cargo run` gives a debug build with a console window. The running widget locks the exe, so exit it before rebuilding.

### Make it yours

It's small and readable (about 3,300 lines of Rust, no UI framework), so it's easy to change, by hand or by asking your AI. A beginner-friendly tour of how it works is in [docs/HOW_IT_WORKS.md](docs/HOW_IT_WORKS.md). In short: every second it asks Windows which window is in front (`GetForegroundWindow`), which `.exe` owns it, and how long since the last keyboard/mouse input (`GetLastInputInfo`). For Chrome, it uses the site the extension reported. It looks that up in your categories and adds a second to today's file. Drawing uses Direct2D and DirectWrite.

```
src/
  main.rs       entry point: single instance, DPI awareness, start server + UI
  ui.rs         window, message loop, mouse, menu, animations, all drawing
  nag.rs        the "Time's up" popup for the fun limit
  theme.rs      the color themes in the right-click menu
  tracker.rs    which app/site is in front
  input.rs      idle detection: are you really there? (ignores a twitching mouse)
  calls.rs      which apps are in a call (using the microphone)
  config.rs     categories and matching rules
  storage.rs    one JSON file per day
  icons.rs      app logos (Windows shell) and site favicons
  server.rs     tiny localhost HTTP listener for the extension
  screens.rs    names the connected screens (to remember a spot per setup)
  dates.rs, settings.rs, autostart.rs, util.rs
extension/      Chrome extension (Manifest V3, plain JS)
config.default.json   the categories a new install starts with
```

### Releases

Pushing a version tag builds and publishes the downloadable zip automatically (`.github/workflows/release.yml`):

```sh
git tag v1.0.0
git push origin v1.0.0
```

## License

[MIT](LICENSE): free to use, copy, modify and share.
