# How the Screen Time Widget works

A beginner-friendly tour of how a native Windows app works, comparing things to web development where it helps.

## The big picture

```
 ┌──────────────── Chrome ────────────────┐
 │ content.js  (in every page)            │
 │   "a video started/stopped"            │
 │        │                               │
 │        ▼                               │
 │ background.js                          │
 │   "active tab = youtube.com, playing"  │
 └────────┬───────────────────────────────┘
          │ HTTP POST to 127.0.0.1:47613 (never leaves the laptop)
          ▼
 ┌──────────── ScreenTimeWidget.exe ───────────────┐
 │ server.rs   (background thread)                 │
 │   stores the latest {url, playing}              │
 │                                                 │
 │ ui.rs       (main thread, the message loop)     │
 │   every 1s:  tracker.rs → "what's in front?"    │
 │              config.rs  → "which category?"     │
 │              storage.rs → add 1s to today       │
 │   on paint:  draw the widget                    │
 └─────────────────────────────────────────────────┘
          │
          ▼
 data\days\2026-11-17.json   (inside the project folder)
```

## 1. Every Windows app is a message loop

On the web, the browser runs an event loop and calls your `onclick` handlers.
A native Windows app does the same thing, but by hand:

```rust
while GetMessageW(&mut msg, ...) {   // wait for the next message
    DispatchMessageW(&msg);          // → calls our wndproc()
}
```

`wndproc` is one giant `match` over message types:

| Message | Web equivalent | What we do |
|---|---|---|
| `WM_PAINT` | render | Draw the whole widget |
| `WM_TIMER` | `setInterval` | Every 1s: track. Every 15ms during the slide animation: animate |
| `WM_LBUTTONDOWN/UP` | `mousedown/up` | Click a row, or start a drag |
| `WM_MOUSEMOVE` | `mousemove` | Hover highlight; if the button is held, hand the drag to Windows |
| `WM_RBUTTONUP` | `contextmenu` | Show the right-click menu |
| `WM_INPUT` | a global `keydown` / `mousemove` listener | Note that you're at the computer (`input.rs`) |
| `WM_DISPLAYCHANGE` | `resize` on `window.screen` | A monitor was plugged in or out: after 1.5s, move to the spot saved for this screen setup (`screens.rs`) |
| `WM_DESTROY` | `beforeunload` | Save and quit |

## 2. How tracking works (`tracker.rs`)

Windows has APIs for:
- `GetForegroundWindow()`: which window is in front
- `GetWindowThreadProcessId()` + `QueryFullProcessImageNameW()`: which `.exe` owns it (e.g. `Code.exe`)
- **Raw Input** (`input.rs`): Windows sends the widget a `WM_INPUT` message for every key and mouse event, which gives the idle time. Keys, clicks and scrolls count at once; mouse movement only if it lasts a second and actually goes somewhere, so a shaking table doesn't count. It only notes *when*, never which key. For anything Raw Input doesn't report (touch, pen), `GetLastInputInfo()` (Windows' own "last touched" time) is used.

If the exe is `chrome.exe`, we use the website the extension last reported instead.

Then the **idle rule** decides whether this second counts:
```
counting = idle < idle_secs  OR  (video playing AND the rule allows video)
```
That's how YouTube keeps counting while you just watch, but a browser game can stop after 60 seconds with no input.

## 3. Why Chrome needs an extension

To Windows, every tab is just "chrome.exe". Only code inside Chrome knows the URL.
The extension is plain JS:
- `content.js` runs in each page and listens for `play` / `pause` on `<video>` elements.
- `background.js` watches tab switches and URL changes, and POSTs `{url, playing}` to the widget.

It's like calling your own API, except the "server" is a few lines in `server.rs`, listening only on your own laptop.

**Calls in a tab** (`mic.js`). To give a Google Meet call the time while you click around on another screen, the widget has to know a tab is in a call. `mic.js` runs inside the page itself and notices two things: the page getting a live microphone (`getUserMedia`), or a WebRTC connection (the technology browser calls use) that's connected and receiving someone's audio. The second one is why a muted call, or just listening to a class with your mic off, still counts. It only ever reports "in a call: yes/no", never any audio. Desktop apps (Zoom, Discord) are spotted differently: Windows keeps a record of which apps are using the microphone right now (`calls.rs`).

Each Chrome profile also sends the Google account it's signed in with (`chrome.identity`). That's how "YouTube counts as Entertainment only in the fun profile" works: for sites with an `account` rule, the time is saved under a key with the account attached (`site:youtube.com#you@gmail.com`), and the config decides at draw time which category that key belongs to.

## 4. Drawing (`ui.rs`)

There's no HTML or CSS. We draw like on a `<canvas>`:
- **Direct2D**: rectangles, rounded rectangles, lines (like `ctx.fillRect`)
- **DirectWrite**: text (like `ctx.fillText`, but with proper fonts and ellipsis trimming)

Every paint redraws everything from scratch. It's a 460×214 image, so it takes under a millisecond.
The slide animation just draws the summary and the detail panel shifted by an x-offset that moves from 0 to 1 over 220ms.

**Noticing a click somewhere else.** The widget never takes keyboard focus (so clicking it doesn't pull you out of the app you're working in). The downside: Windows doesn't tell it when you click another window. So while a chart bar's time box is showing, the widget installs a *low-level mouse hook* (`SetWindowsHookExW(WH_MOUSE_LL)`): Windows calls a tiny function for every mouse click anywhere. If the click is outside the widget, it posts itself a message (`WM_UNPICK`) that hides the box, and removes the hook straight away. While no box is showing, there's no hook at all.

**A second window: the "Time's up" popup (`nag.rs`).** One app can own several windows. The popup is its own window class with its own `wndproc`, but it's run by the *same* message loop and thread as the widget, so no extra thread is needed. Every 1-second tick, the widget adds up today's Work and Entertainment, works out what's left, and calls `nag::tick`. If you're on Entertainment with nothing left, the popup window is created in the middle of your screen and pulled to the front. Windows normally doesn't let a background app steal focus, so it briefly attaches to the input of the app in front (`AttachThreadInput`) to be allowed to. Clicking "OK" destroys the window, and the next tick a minute later can create it again. A game or a desktop app can't be paused like a video, so for those (`Config::pausable` says no) the popup returns 3 seconds after OK instead of a minute: each time it takes the keyboard away from the game again, so you can't keep playing.

**Pausing the video.** The widget can't push messages to Chrome; only the extension starts requests. So the widget hides its order in its *reply*: while you're over the limit on a site, every answer to the extension includes `pause:youtube.com`. The trick is timing: the extension only reports when something happens, and a video that simply keeps playing makes nothing happen. So while a video plays, `content.js` checks in every 3 seconds; the reply to one of those carries the pause, so the video stops within ~3s of running out of fun time (and again within 3s if you dismiss the popup and press play). Pressing play also reports straight away, so it's paused again instantly.

## 5. Data and config

| File (in the project's `data\` folder) | What |
|---|---|
| `config.json` | Your categories, apps, sites and idle rules. Edit it and the widget reloads within ~3s. |
| `days/2026-11-17.json` | Seconds per app/site, plus seconds per hour (for the chart) |
| `settings.json` | Widget position (one per screen setup), always-on-top, lock, theme |

Categories aren't saved in the day files. They're worked out when drawing, so if you move a site from Other to Work, today's history moves with it.

**Themes (`theme.rs`).** Colors work the same way: nothing is saved with your history. Picking *Theme ▸ Purple* from the menu stores the word "Purple" in `settings.json`; every time the config is loaded, `theme::apply` paints over the category colors with that theme's four shades (vivid, light, deep, muted). *Original* stores nothing, so the colors from `config.json` show.

## 6. Why it's so light

| | This widget | A Tauri app | An Electron app |
|---|---|---|---|
| Exe size | ~0.4 MB | ~5-10 MB | ~100+ MB |
| Own memory | ~7 MB | ~50-100 MB | ~150+ MB |

No browser engine, no runtime, no framework: just calls into Windows itself.
