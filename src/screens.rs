//! Which screens are connected, so the widget can remember a spot for each screen setup
//! (e.g. laptop alone vs. laptop + monitor) and go back there when you plug a monitor in or out.
//!
//! A setup is named by its screens' rectangles: laptop alone = "0,0,1920,1080",
//! laptop + a monitor on the left = "-1920,-598,1920,1080|0,0,1920,1080". Windows gives every
//! screen a fixed place in one big desktop, so plugging the same monitor in again gives the same name.

use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};

/// The name of the screen setup connected right now.
pub fn setup_name() -> String {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let out = &mut *(lp.0 as *mut Vec<RECT>);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut mi).as_bool() {
            out.push(mi.rcMonitor);
        }
        true.into()
    }
    let mut rects: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(each), LPARAM(&mut rects as *mut _ as isize));
    }
    name_of(&rects)
}

/// Order doesn't matter: the same screens always give the same name.
fn name_of(rects: &[RECT]) -> String {
    let mut parts: Vec<(i32, i32, i32, i32)> =
        rects.iter().map(|r| (r.left, r.top, r.right - r.left, r.bottom - r.top)).collect();
    parts.sort();
    parts.dedup();
    parts.iter().map(|(x, y, w, h)| format!("{x},{y},{w},{h}")).collect::<Vec<_>>().join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: i32, t: i32, w: i32, h: i32) -> RECT {
        RECT { left: l, top: t, right: l + w, bottom: t + h }
    }

    #[test]
    fn same_screens_same_name() {
        let laptop = r(0, 0, 1920, 1080);
        let monitor = r(-1920, -598, 1920, 1080);
        assert_eq!(name_of(&[laptop]), "0,0,1920,1080");
        assert_eq!(name_of(&[laptop, monitor]), name_of(&[monitor, laptop]));
        assert_ne!(name_of(&[laptop]), name_of(&[laptop, monitor]));
    }
}
