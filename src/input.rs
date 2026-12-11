//! Are you really there? Windows' own "last input" time resets on any twitch of the mouse, so a
//! wobbly table can keep the widget counting an empty chair. This listens to the input events
//! themselves (Raw Input, delivered to our window as `WM_INPUT`) and counts:
//!   - any key, mouse button or scroll: right away;
//!   - mouse movement: only if it carries on for a second AND actually goes somewhere.
//!
//! Privacy: it only notes WHEN something happened, never which key or button.

use std::cell::RefCell;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows::Win32::UI::WindowsAndMessaging::GetMessageTime;

/// Mouse movement has to last this long to count...
const MOVE_MS: u32 = 1000;
/// ...without a pause longer than this...
const GAP_MS: u32 = 300;
/// ...and cover this much ground (mouse units, about 1-2 mm). A shaking table stays in place.
const MIN_TRAVEL: i32 = 50;
/// Windows saw input this much newer than anything we were told about: something else (touch, pen).
const OTHER_MS: i32 = 250;

#[derive(Clone, Copy)]
enum Input {
    /// A key, a mouse button or the scroll wheel.
    Press,
    Move(i32, i32),
}

/// One stretch of continuous mouse movement: where it is and the area it has covered.
#[derive(Default)]
struct Run {
    start: u32,
    last: u32,
    x: i32,
    y: i32,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

/// Times are in milliseconds since Windows started (`GetTickCount`).
struct Presence {
    last_real: u32,
    last_seen: u32,
    unseen: Option<u32>,
    run: Option<Run>,
}

impl Presence {
    fn new(windows_last: u32) -> Self {
        Presence { last_real: windows_last, last_seen: windows_last, unseen: None, run: None }
    }

    fn input(&mut self, t: u32, what: Input) {
        self.last_seen = t;
        let (dx, dy) = match what {
            Input::Press => {
                self.last_real = t;
                return;
            }
            Input::Move(0, 0) => return,
            Input::Move(dx, dy) => (dx, dy),
        };
        if self.run.as_ref().map_or(true, |r| t.wrapping_sub(r.last) > GAP_MS) {
            self.run = Some(Run { start: t, ..Default::default() });
        }
        let Some(r) = self.run.as_mut() else { return };
        r.last = t;
        r.x = r.x.saturating_add(dx);
        r.y = r.y.saturating_add(dy);
        r.left = r.left.min(r.x);
        r.right = r.right.max(r.x);
        r.top = r.top.min(r.y);
        r.bottom = r.bottom.max(r.y);
        if t.wrapping_sub(r.start) >= MOVE_MS {
            if (r.right - r.left).max(r.bottom - r.top) >= MIN_TRAVEL {
                self.last_real = t;
            }
            *r = Run { start: t, last: t, ..Default::default() }; // judge the next second afresh
        }
    }

    /// Milliseconds since you really did something. `windows_last` = Windows' last input of any
    /// kind. If it's newer than every event we got (touch, pen, or Raw Input not working), it
    /// counts too; we wait one tick first, in case the event is still in the message queue.
    fn idle_ms(&mut self, now: u32, windows_last: u32) -> u32 {
        if let Some(t) = self.unseen.take() {
            if newer(t, self.last_seen, OTHER_MS) && newer(t, self.last_real, 0) {
                self.last_real = t;
            }
        }
        if newer(windows_last, self.last_seen, OTHER_MS) {
            self.unseen = Some(windows_last);
        }
        // An event can be a few ms "ahead" of `now`; that's zero idle, not 49 days.
        (now.wrapping_sub(self.last_real) as i32).max(0) as u32
    }
}

/// Is `a` more than `by` ms after `b`? (Still right when the tick counter wraps around.)
fn newer(a: u32, b: u32, by: i32) -> bool {
    a.wrapping_sub(b) as i32 > by
}

thread_local! {
    // Only the UI thread uses this: it gets WM_INPUT and runs the tracking tick.
    static PRESENCE: RefCell<Option<Presence>> = const { RefCell::new(None) };
}

fn windows_last_input() -> Option<u32> {
    let mut lii = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { GetLastInputInfo(&mut lii).as_bool().then_some(lii.dwTime) }
}

fn with_presence<T>(f: impl FnOnce(&mut Presence) -> T) -> T {
    PRESENCE.with(|p| {
        let mut p = p.borrow_mut();
        f(p.get_or_insert_with(|| Presence::new(windows_last_input().unwrap_or(0))))
    })
}

/// Ask Windows to send our window every mouse and keyboard event, even while other apps are in
/// front. If this fails, idle detection simply works the old way (see `idle_ms`).
pub fn register(hwnd: HWND) {
    // Usage page 1 (generic desktop): 2 = mouse, 6 = keyboard.
    let devices = [2u16, 6].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    });
    unsafe {
        let _ = RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// Handle one `WM_INPUT` message.
pub fn on_raw_input(handle: HRAWINPUT) {
    let mut raw = RAWINPUT::default();
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let header = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let (read, time) = unsafe {
        let data = &mut raw as *mut RAWINPUT as *mut _;
        (GetRawInputData(handle, RID_INPUT, Some(data), &mut size, header), GetMessageTime() as u32)
    };
    if read == u32::MAX {
        return;
    }
    let what = if raw.header.dwType == RIM_TYPEKEYBOARD.0 {
        Input::Press
    } else if raw.header.dwType == RIM_TYPEMOUSE.0 {
        let (mouse, buttons) = unsafe { (raw.data.mouse, raw.data.mouse.Anonymous.Anonymous.usButtonFlags) };
        // "Absolute" positions come from remote desktop and tablets: count those as real.
        let absolute = mouse.usFlags.0 & 1 != 0;
        if buttons != 0 || absolute {
            Input::Press
        } else {
            Input::Move(mouse.lLastX, mouse.lLastY)
        }
    } else {
        return;
    };
    with_presence(|p| p.input(time, what));
}

/// Seconds since you last really used the keyboard or mouse.
pub fn idle_secs() -> u64 {
    let Some(windows_last) = windows_last_input() else { return 0 };
    let now = unsafe { GetTickCount() };
    with_presence(|p| p.idle_ms(now, windows_last) as u64 / 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u32 = 1_000_000;
    const LATER: u32 = START + 100_000;

    /// Mouse movement every 10 ms from `from` for `ms`; `step(i)` gives each move.
    fn moves(p: &mut Presence, from: u32, ms: u32, step: impl Fn(u32) -> (i32, i32)) {
        for i in 0..=ms / 10 {
            let (dx, dy) = step(i);
            p.input(from + i * 10, Input::Move(dx, dy));
        }
    }

    fn idle(p: &mut Presence, now: u32) -> u32 {
        p.idle_ms(now, p.last_seen)
    }

    #[test]
    fn a_shaking_table_is_not_you() {
        let mut p = Presence::new(START);
        moves(&mut p, LATER, 10_000, |i| if i % 2 == 0 { (2, 1) } else { (-2, -1) });
        assert_eq!(idle(&mut p, LATER + 10_000), 110_000);
    }

    #[test]
    fn a_short_bump_is_not_you() {
        let mut p = Presence::new(START);
        moves(&mut p, LATER, 500, |_| (10, 4));
        moves(&mut p, LATER + 2_000, 500, |_| (10, 4));
        assert_eq!(idle(&mut p, LATER + 3_000), 103_000);
    }

    #[test]
    fn moving_the_mouse_for_a_second_is_you() {
        let mut p = Presence::new(START);
        moves(&mut p, LATER, 1_200, |_| (3, 0));
        assert!(idle(&mut p, LATER + 1_200) <= 200);
    }

    #[test]
    fn keys_clicks_and_scrolls_count_at_once() {
        let mut p = Presence::new(START);
        p.input(LATER, Input::Press);
        assert_eq!(idle(&mut p, LATER), 0);
    }

    #[test]
    fn input_we_were_not_told_about_still_counts() {
        // Touch, pen, or Raw Input not working: only Windows' own "last input" moves.
        let mut p = Presence::new(START);
        p.idle_ms(LATER + 500, LATER);
        assert_eq!(p.idle_ms(LATER + 1_500, LATER), 1_500);
    }
}
