// Runs in the background of Chrome. Whenever the active tab, its URL, or its video state changes,
// it sends {url, playing} to the widget at 127.0.0.1. When the widget answers "need_icon", it also
// sends that site's logo. Nothing leaves your laptop.

const BASE = 'http://127.0.0.1:47613';

// Per tab and frame: is media playing ('media') / is the mic in use ('mic').
// Kept in session storage because Chrome stops this background script when it's idle,
// which would otherwise wipe in-memory data.
async function getFlags(name) {
  const stored = await chrome.storage.session.get(name);
  return stored[name] || {};
}

// Each Chrome profile (work, fun...) runs its own copy of this extension. A random id per
// profile lets the widget tell them apart and use whichever one is actually focused.
async function profileId() {
  let { id } = await chrome.storage.local.get('id');
  if (!id) {
    id = crypto.randomUUID();
    await chrome.storage.local.set({ id });
  }
  return id;
}

// The Google account this Chrome profile is signed in with ("" if none). The widget uses it for
// rules like "YouTube is Entertainment only in my fun profile". It never leaves your laptop.
async function account() {
  try {
    const info = await chrome.identity.getProfileUserInfo({ accountStatus: 'ANY' });
    return info?.email || '';
  } catch (_) {
    return '';
  }
}

// Same rule as the widget: "https://www.YouTube.com/x" -> "youtube.com".
function hostOf(url) {
  try {
    const u = new URL(url);
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
    return u.hostname.toLowerCase().replace(/^www\./, '') || null;
  } catch (_) {
    return null;
  }
}

// Send the site's favicon to the widget. It comes from Chrome's own favicon cache
// (the "favicon" permission), so nothing is downloaded from the internet.
async function sendIcon(tab) {
  const host = hostOf(tab?.url || '');
  if (!host || !tab.favIconUrl) return; // page hasn't got its real icon yet; we'll be asked again
  try {
    const src = new URL(chrome.runtime.getURL('/_favicon/'));
    src.searchParams.set('pageUrl', tab.url);
    src.searchParams.set('size', '32');
    const png = await (await fetch(src)).blob();
    await fetch(`${BASE}/icon`, {
      method: 'POST',
      headers: { 'Content-Type': 'image/png', 'X-STW': '1', 'X-Domain': host },
      body: png,
    });
  } catch (_) {
    // Widget not running; it will ask again next time.
  }
}

// Pause videos in every tab of this site that's playing (asked by the widget).
async function pauseSite(site) {
  try {
    const media = await getFlags('media');
    for (const t of await chrome.tabs.query({})) {
      const host = hostOf(t.url || '');
      const onSite = host && (host === site || host.endsWith('.' + site));
      const playing = t.audible || Object.values(media[t.id] || {}).some(Boolean);
      if (onSite && playing) chrome.tabs.sendMessage(t.id, { type: 'pause' }).catch(() => {});
    }
  } catch (_) {}
}

async function report() {
  let url = '';
  let playing = false;
  let focused = false;
  let tab = null;
  try {
    const win = await chrome.windows.getLastFocused({ populate: true });
    focused = !!win?.focused;
    tab = win?.tabs?.find((t) => t.active);
    if (tab) {
      url = tab.url || tab.pendingUrl || '';
      const frames = (await getFlags('media'))[tab.id] || {};
      playing = Object.values(frames).some(Boolean) || !!tab.audible;
    }
  } catch (_) {}
  // A tab in any window that's in a call (Meet/Zoom web: a live mic, or a connected call
  // receiving audio, see mic.js). The call then gets the time on any screen, even muted.
  let call_url = '';
  try {
    const mic = await getFlags('mic');
    for (const [tabId, frames] of Object.entries(mic)) {
      if (Object.values(frames).some(Boolean)) {
        call_url = (await chrome.tabs.get(Number(tabId))).url || '';
        break;
      }
    }
  } catch (_) {}
  // A tab that's playing a video/audio, in any window. When you click the empty desktop, the
  // widget keeps counting this video instead of "Not tracking". Prefers the tab you were on;
  // otherwise the shown tab of another window with a video playing, or any tab making sound.
  let media_url = playing ? url : '';
  if (!media_url) {
    try {
      const media = await getFlags('media');
      const tabs = await chrome.tabs.query({});
      const t =
        tabs.find((t) => t.active && Object.values(media[t.id] || {}).some(Boolean)) ||
        tabs.find((t) => t.audible);
      media_url = t?.url || '';
    } catch (_) {}
  }
  try {
    const res = await fetch(`${BASE}/state`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-STW': '1' },
      body: JSON.stringify({ id: await profileId(), account: await account(), url, playing, focused, call_url, media_url }),
    });
    // The widget answers with words: "need_icon" = it's missing this site's logo,
    // "pause:youtube.com" = you're over your fun limit, so pause that site's videos.
    const words = (await res.text()).split(/\s+/);
    if (tab && words.includes('need_icon')) sendIcon(tab);
    const pause = words.find((w) => w.startsWith('pause:'));
    if (pause) pauseSite(pause.slice(6));
  } catch (_) {
    // Widget isn't running. That's fine.
  }
}

// From content.js: {type:'media', playing} (video/audio), {type:'mic', on} (call), or
// {type:'reset'} (a new page loaded in the tab: clear what its old page said).
chrome.runtime.onMessage.addListener((msg, sender) => {
  if (!sender.tab) return;
  if (msg?.type === 'reset') {
    (async () => {
      for (const name of ['media', 'mic']) {
        const flags = await getFlags(name);
        if (flags[sender.tab.id]) {
          delete flags[sender.tab.id];
          await chrome.storage.session.set({ [name]: flags });
        }
      }
    })();
    return;
  }
  if (msg?.type !== 'media' && msg?.type !== 'mic') return;
  (async () => {
    const name = msg.type;
    const flags = await getFlags(name);
    const frames = (flags[sender.tab.id] ||= {});
    frames[sender.frameId ?? 0] = name === 'mic' ? !!msg.on : !!msg.playing;
    await chrome.storage.session.set({ [name]: flags });
    report();
  })();
});

chrome.tabs.onActivated.addListener(report);
chrome.tabs.onUpdated.addListener((_id, info) => {
  if (
    info.url !== undefined ||
    info.audible !== undefined ||
    info.favIconUrl !== undefined ||
    info.status === 'complete'
  ) {
    report();
  }
});
chrome.tabs.onRemoved.addListener(async (id) => {
  for (const name of ['media', 'mic']) {
    const flags = await getFlags(name);
    delete flags[id];
    await chrome.storage.session.set({ [name]: flags });
  }
  report();
});
chrome.windows.onFocusChanged.addListener(report);
chrome.runtime.onStartup.addListener(report);
chrome.runtime.onInstalled.addListener(report);

// Heartbeat every 30s, so the widget catches up if it was restarted.
chrome.alarms.create('heartbeat', { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener(report);
