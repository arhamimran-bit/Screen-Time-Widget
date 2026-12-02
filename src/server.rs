//! A tiny HTTP listener on 127.0.0.1 (only reachable from this laptop).
//! The Chrome extension POSTs `{"id", "url", "playing", "focused"}` here whenever the active tab
//! changes or a video starts/stops. The tracker reads the latest value each second.
//!
//! Each Chrome profile (work, fun, ...) runs its own copy of the extension with its own `id`.
//! Only the profile whose window is actually focused matters, so we keep one entry per profile
//! and pick the focused one.

use serde::Deserialize;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use crate::icons;
use std::thread;
use std::time::{Duration, Instant};

pub const PORT: u16 = 47613;

#[derive(Deserialize, Clone, Default)]
pub struct BrowserState {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub playing: bool,
    #[serde(default = "yes")]
    pub focused: bool,
    /// URL of a tab (in any window) that's using the microphone: a Meet/Zoom-web call.
    #[serde(default)]
    pub call_url: String,
    /// URL of a tab (in any window) that's playing a video/audio right now.
    #[serde(default)]
    pub media_url: String,
    /// The Google account this Chrome profile is signed in with ("" = not signed in).
    /// None = an older extension that doesn't send it.
    #[serde(default)]
    pub account: Option<String>,
}

fn yes() -> bool {
    true
}

/// One entry per Chrome profile: (state, when it was reported).
static PROFILES: Mutex<Vec<(BrowserState, Instant)>> = Mutex::new(Vec::new());
/// When each Chrome profile (by id) last said its window was focused.
static LAST_FOCUSED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

/// State of the Chrome profile whose window is focused. Right after you click from the desktop
/// into Chrome, no profile may have said so yet: then the one that was focused most recently
/// (not just any profile's latest 30-second check-in, which could be another profile's new tab).
pub fn browser() -> Option<BrowserState> {
    let list = PROFILES.lock().ok()?;
    let focused_at = |id: &str| LAST_FOCUSED.lock().ok()?.iter().find(|(i, _)| i == id).map(|(_, t)| *t);
    list.iter()
        .filter(|(s, _)| s.focused)
        .max_by_key(|(_, at)| *at)
        .or_else(|| list.iter().filter(|(s, _)| focused_at(&s.id).is_some()).max_by_key(|(s, _)| focused_at(&s.id)))
        .or_else(|| list.iter().max_by_key(|(_, at)| *at))
        .map(|(s, _)| s.clone())
}

/// The tab that's in a call (a live mic, or a connected call receiving audio: see mic.js), from
/// whichever Chrome profile reported one most recently, with that profile's account.
pub fn call_url() -> Option<(String, Option<String>)> {
    let list = PROFILES.lock().ok()?;
    list.iter()
        // Fresh only: the extension reports at least every 30s, so older means Chrome closed.
        .filter(|(s, at)| !s.call_url.is_empty() && at.elapsed() < Duration::from_secs(70))
        .max_by_key(|(_, at)| *at)
        .map(|(s, _)| (s.call_url.clone(), s.account.clone()))
}

/// The tab playing a video, from the latest Chrome report, with that profile's account. Only
/// trusted if it's fresh: the extension reports at least every 30s, so older means Chrome closed.
pub fn media_url() -> Option<(String, Option<String>)> {
    let list = PROFILES.lock().ok()?;
    list.iter()
        .filter(|(s, at)| !s.media_url.is_empty() && at.elapsed() < Duration::from_secs(70))
        .max_by_key(|(_, at)| *at)
        .map(|(s, _)| (s.media_url.clone(), s.account.clone()))
}

/// While you're over the fun limit and on it: the site whose videos must be paused, and the
/// Chrome account it's open in (None = any profile). Set every second by the widget.
static PAUSE: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);

pub fn set_pause(target: Option<(String, Option<String>)>) {
    if let Ok(mut p) = PAUSE.lock() {
        *p = target;
    }
}

/// "pause:youtube.com" if this profile has the site we want paused.
fn pause_word(account: Option<&str>) -> Option<String> {
    let p = PAUSE.lock().ok()?;
    let (host, want) = p.as_ref()?;
    let ok = match (want, account) {
        (Some(w), Some(a)) => w.eq_ignore_ascii_case(a),
        (Some(_), None) => false,
        (None, _) => true,
    };
    ok.then(|| format!("pause:{host}"))
}

fn store(state: BrowserState) {
    let Ok(mut list) = PROFILES.lock() else { return };
    let now = Instant::now();
    if state.focused {
        if let Ok(mut f) = LAST_FOCUSED.lock() {
            f.retain(|(id, _)| *id != state.id);
            f.push((state.id.clone(), now));
        }
    }
    // Forget profiles that haven't reported for 10 minutes (Chrome window closed).
    list.retain(|(s, at)| s.id != state.id && now.duration_since(*at) < Duration::from_secs(600));
    list.push((state, now));
}

pub fn start() {
    thread::spawn(|| {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else { return };
        for stream in listener.incoming().flatten() {
            let _ = handle(stream);
        }
    });
}

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let (head, body_start) = loop {
        let n = s.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break (String::from_utf8_lossy(&buf[..i]).to_string(), i + 4);
        }
        if buf.len() > 16 * 1024 {
            return Ok(());
        }
    };

    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut content_length = 0usize;
    let mut from_extension = false;
    let mut domain = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            if k == "content-length" {
                content_length = v.trim().parse().unwrap_or(0).min(256 * 1024);
            } else if k == "x-stw" {
                from_extension = true;
            } else if k == "x-domain" {
                domain = v.trim().to_ascii_lowercase();
            }
        }
    }

    if request_line.starts_with("GET / ") {
        // Open http://127.0.0.1:47613/ in a browser to check the widget is running.
        return respond(&mut s, "200 OK", "Screen Time Widget is running.");
    }
    // The custom X-STW header means ordinary web pages can't send this without CORS permission.
    let is_state = request_line.starts_with("POST /state ");
    let is_icon = request_line.starts_with("POST /icon ");
    if !(is_state || is_icon) || !from_extension {
        return respond(&mut s, "404 Not Found", "");
    }

    while buf.len() < body_start + content_length {
        let n = s.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let end = (body_start + content_length).min(buf.len());
    let body = &buf[body_start..end];

    if is_icon {
        // A site's favicon (PNG bytes) from Chrome's cache.
        if !icons::valid_domain(&domain) || body.len() < 8 || &body[1..4] != b"PNG" {
            return respond(&mut s, "400 Bad Request", "");
        }
        if !crate::util::write_atomic(&icons::site_icon_path(&domain), body) {
            return respond(&mut s, "500 Internal Server Error", "");
        }
        icons::CHANGED.store(true, Ordering::Relaxed);
    } else if let Ok(state) = serde_json::from_slice::<BrowserState>(body) {
        // Ask the extension for this site's logo whenever we don't have it yet, so a missing
        // or failed logo fixes itself on the next visit.
        let need_icon = crate::util::host_of(&state.url)
            .is_some_and(|h| icons::valid_domain(&h) && !icons::site_icon_path(&h).exists());
        // The reply is a list of words: "need_icon" (send me this site's logo) and/or
        // "pause:youtube.com" (you're over the fun limit: pause that site's videos).
        let mut words: Vec<String> = Vec::new();
        if need_icon {
            words.push("need_icon".into());
        }
        words.extend(pause_word(state.account.as_deref()));
        store(state);
        if !words.is_empty() {
            return respond(&mut s, "200 OK", &words.join(" "));
        }
    }
    respond(&mut s, "200 OK", "ok")
}

fn respond(s: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_only_reaches_the_right_profile() {
        set_pause(Some(("youtube.com".into(), Some("fun@x.com".into()))));
        assert_eq!(pause_word(Some("Fun@x.com")).as_deref(), Some("pause:youtube.com"));
        assert_eq!(pause_word(Some("main@x.com")), None);
        assert_eq!(pause_word(None), None); // old extension: can't tell, don't pause
        set_pause(Some(("diep.io".into(), None))); // a site with no account rule: any profile
        assert_eq!(pause_word(Some("main@x.com")).as_deref(), Some("pause:diep.io"));
        set_pause(None);
        assert_eq!(pause_word(Some("fun@x.com")), None);
    }

    #[test]
    fn back_to_chrome_uses_the_last_focused_profile() {
        let st = |id: &str, url: &str, focused: bool| BrowserState {
            id: id.into(),
            url: url.into(),
            focused,
            ..Default::default()
        };
        store(st("main", "https://meet.google.com/abc", true)); // in the Meet window
        store(st("main", "https://meet.google.com/abc", false)); // clicked the desktop
        store(st("fun", "chrome://newtab/", false)); // another profile's 30s check-in
        // Clicked Chrome's title bar; its "I'm focused" report hasn't arrived yet.
        assert_eq!(browser().unwrap().url, "https://meet.google.com/abc");
        store(st("fun", "https://youtube.com/", true)); // now the fun window is in front
        assert_eq!(browser().unwrap().url, "https://youtube.com/");
    }
}
