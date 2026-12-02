//! The "Time's up" popup for the fun limit (config.json "limit").
//!
//! Where it fits: it's a second, small window, run by the same UI thread and message loop as the
//! widget. Every 1-second tick, the widget works out today's budget and calls `tick`. If you're
//! on Entertainment with no earned time left, the popup appears in the middle of your screen,
//! jumps in front of everything and takes the keyboard. Dismiss it and it comes back after
//! `popup_every_secs` (60s) if you're still on Entertainment. On purpose there's no snooze.
//! Games and apps can't be paused like a video, so for them it comes back after 3 seconds
//! (ui.rs `GAME_POPUP_SECS`): it keeps taking the keyboard, so you can't keep playing.
//! (Pausing the video is separate: the widget tells the Chrome extension via `server::set_pause`.
//! A playing video checks in every 3s, so the pause arrives within ~3s.)

use std::cell::RefCell;
use std::time::Instant;

use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ui::{self, Gfx};

const W: f32 = 320.0;
const H: f32 = 136.0;
const PAD: f32 = 22.0;
const BTN_W: f32 = 84.0;
const BTN_H: f32 = 32.0;
const CLASS: windows::core::PCWSTR = w!("ScreenTimeWidgetNag");

/// How the popup looks: the limited category's icon and colour, and the earning category's
/// colour for the button. Deliberately just one line of text.
pub struct NagText {
    pub icon: String,
    /// The limited category's colour (Entertainment orange).
    pub color: D2D1_COLOR_F,
    /// The earning category's colour (Work blue), used for the button.
    pub button_color: D2D1_COLOR_F,
}

struct Fonts {
    title: IDWriteTextFormat,
    line: IDWriteTextFormat,
    button: IDWriteTextFormat,
    icon: IDWriteTextFormat,
}

struct Nag {
    d2d: ID2D1Factory,
    fonts: Fonts,
    /// The popup window while it's open.
    hwnd: Option<HWND>,
    dpi: u32,
    gfx: Option<Gfx>,
    text: Option<NagText>,
    hover: bool,
    closed_at: Option<Instant>,
    last_raise: Instant,
}

thread_local! {
    static NAG: RefCell<Option<Nag>> = const { RefCell::new(None) };
}

/// Run `f` with the popup state, unless it's already in use (Windows can call our window
/// procedure again while we're inside it, e.g. during DestroyWindow).
fn with_nag<R>(f: impl FnOnce(&mut Nag) -> R) -> Option<R> {
    NAG.with(|n| n.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

pub fn init(d2d: &ID2D1Factory, dw: &IDWriteFactory) {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: HINSTANCE(hinst.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let Ok(fonts) = create_fonts(dw) else { return };
        let nag = Nag {
            d2d: d2d.clone(),
            fonts,
            hwnd: None,
            dpi: 96,
            gfx: None,
            text: None,
            hover: false,
            closed_at: None,
            last_raise: Instant::now(),
        };
        NAG.with(|n| *n.borrow_mut() = Some(nag));
    }
}

/// Called every second by the widget. `text` is Some while you're over the limit AND on
/// Entertainment right now.
pub fn tick(text: Option<NagText>, every_secs: u64) {
    let show = with_nag(|n| {
        if n.hwnd.is_some_and(|h| unsafe { !IsWindow(h).as_bool() }) {
            n.close(); // closed some other way
        }
        let open = n.hwnd.is_some();
        if let Some(t) = text {
            n.text = Some(t);
            if open {
                // Keep it in front of everything (a video going fullscreen can't bury it).
                if n.last_raise.elapsed().as_secs() >= 3 {
                    n.last_raise = Instant::now();
                    if let Some(h) = n.hwnd {
                        unsafe {
                            let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                    }
                }
                n.invalidate();
                return false;
            }
            return n.closed_at.map_or(true, |t| t.elapsed().as_secs() >= every_secs);
        }
        false
    });
    if show == Some(true) {
        unsafe { open() };
    }
}

impl Nag {
    fn invalidate(&self) {
        if let Some(h) = self.hwnd {
            unsafe {
                let _ = InvalidateRect(h, None, false);
            }
        }
    }

    fn dip(&self, px: i32) -> f32 {
        px as f32 * 96.0 / self.dpi as f32
    }

    fn on_button(&self, x: i32, y: i32) -> bool {
        let (x, y) = (self.dip(x), self.dip(y));
        x >= W - PAD - BTN_W && x <= W - PAD && y >= H - PAD - BTN_H && y <= H - PAD
    }

    fn close(&mut self) {
        self.closed_at = Some(Instant::now());
        self.gfx = None;
        self.hover = false;
        if let Some(h) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    unsafe fn paint(&mut self) {
        let Some(hwnd) = self.hwnd else { return };
        if self.gfx.is_none() {
            self.gfx = ui::create_gfx(&self.d2d, hwnd, self.dpi).ok();
        }
        if let Err(e) = self.draw() {
            if e.code() == D2DERR_RECREATE_TARGET {
                self.gfx = None;
            }
        }
    }

    unsafe fn draw(&self) -> Result<()> {
        let (Some(g), Some(t)) = (&self.gfx, &self.text) else { return Ok(()) };
        let f = &self.fonts;
        g.rt.BeginDraw();
        g.rt.Clear(Some(&ui::BG));

        // Category badge, "Time's up", one line.
        ui::round(g, PAD, PAD, PAD + 40.0, PAD + 40.0, 10.0, t.color);
        ui::text(g, &t.icon, &f.icon, PAD, PAD, PAD + 40.0, PAD + 40.0, ui::WHITE);
        let tx = PAD + 54.0;
        ui::text(g, "Time's up", &f.title, tx, PAD - 3.0, W - PAD, PAD + 22.0, ui::TEXT);
        ui::text(g, "Work more to get more fun time.", &f.line, tx, PAD + 21.0, W - PAD, PAD + 41.0, ui::SUB);

        // "OK" button.
        let (bl, bt) = (W - PAD - BTN_W, H - PAD - BTN_H);
        let col = if self.hover { lighten(t.button_color) } else { t.button_color };
        ui::round(g, bl, bt, W - PAD, H - PAD, 8.0, col);
        ui::text(g, "OK", &f.button, bl, bt, W - PAD, H - PAD, ui::WHITE);

        g.rt.EndDraw(None, None)
    }
}

fn lighten(c: D2D1_COLOR_F) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r + (1.0 - c.r) * 0.15, g: c.g + (1.0 - c.g) * 0.15, b: c.b + (1.0 - c.b) * 0.15, a: c.a }
}

/// Create the popup in the middle of the screen you're looking at, and pull it to the front.
unsafe fn open() {
    // Centre it on the monitor of the window you're using.
    let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(mon, &mut mi);
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let dpi = dx.max(96);
    let (w, h) = ((W * dpi as f32 / 96.0).round() as i32, (H * dpi as f32 / 96.0).round() as i32);
    let wa = mi.rcWork;
    let (x, y) = (wa.left + (wa.right - wa.left - w) / 2, wa.top + (wa.bottom - wa.top - h) / 2);

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let Ok(hwnd) = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        CLASS,
        w!("Time's up"),
        WS_POPUP,
        x,
        y,
        w,
        h,
        HWND::default(),
        HMENU::default(),
        HINSTANCE(hinst.0),
        None,
    ) else {
        return;
    };
    ui::round_corners(hwnd);
    with_nag(|n| {
        n.hwnd = Some(hwnd);
        n.dpi = dpi;
        n.gfx = None;
        n.last_raise = Instant::now();
    });
    let _ = ShowWindow(hwnd, SW_SHOW);
    force_foreground(hwnd);
    // The same sound Windows plays when the battery is low (whatever your sound scheme says),
    // so it's just as hard to ignore. ASYNC: it plays in the background while we carry on.
    let _ = PlaySoundW(w!("LowBatteryAlarm"), HMODULE::default(), SND_ALIAS | SND_ASYNC);
}

/// Windows normally stops a background app from taking focus. Briefly joining the input of the
/// app in front lets the popup take it, so your keyboard stops going to the game/video.
unsafe fn force_foreground(hwnd: HWND) {
    let fg = GetForegroundWindow();
    let fg_thread = GetWindowThreadProcessId(fg, None);
    let me = GetCurrentThreadId();
    let attach = fg_thread != 0 && fg_thread != me;
    if attach {
        let _ = AttachThreadInput(me, fg_thread, true);
    }
    let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(hwnd);
    if attach {
        let _ = AttachThreadInput(me, fg_thread, false);
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let handled = match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                with_nag(|n| n.paint());
                let _ = EndPaint(hwnd, &ps);
                Some(())
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEMOVE => with_nag(|n| {
                let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
                let hover = n.on_button(x, y);
                if hover != n.hover {
                    n.hover = hover;
                    n.invalidate();
                }
            }),
            WM_LBUTTONUP => with_nag(|n| {
                let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
                if n.on_button(x, y) {
                    n.close();
                }
            }),
            WM_SETCURSOR => {
                if with_nag(|n| n.hover) == Some(true) {
                    SetCursor(LoadCursorW(None, IDC_HAND).unwrap_or_default());
                    return LRESULT(1);
                }
                None
            }
            WM_KEYDOWN => {
                let k = wp.0 as u16;
                if k == VK_RETURN.0 || k == VK_ESCAPE.0 || k == VK_SPACE.0 {
                    with_nag(|n| n.close())
                } else {
                    None
                }
            }
            // Alt+F4 counts as dismissing it too.
            WM_CLOSE => with_nag(|n| n.close()),
            _ => None,
        };
        if handled.is_some() && msg != WM_SETCURSOR {
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

unsafe fn create_fonts(dw: &IDWriteFactory) -> Result<Fonts> {
    let text = w!("Segoe UI Variable Text");
    let display = w!("Segoe UI Variable Display");
    let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
    let center = DWRITE_TEXT_ALIGNMENT_CENTER;
    let reg = DWRITE_FONT_WEIGHT_REGULAR;
    let semi = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    Ok(Fonts {
        title: ui::font(dw, display, 20.0, semi, lead, true)?,
        line: ui::font(dw, text, 13.0, reg, lead, true)?,
        button: ui::font(dw, text, 13.0, semi, center, false)?,
        icon: ui::font(dw, w!("Segoe Fluent Icons"), 18.0, reg, center, false)?,
    })
}
