// Runs inside every web page. Its only jobs: notice when a <video>/<audio> starts or stops
// playing, and relay mic on/off from mic.js, and tell background.js.
// It never reads or sends page content.
(() => {
  let last = null;

  const isPlaying = () =>
    [...document.querySelectorAll('video, audio')].some((m) => !m.paused && !m.ended);

  const send = (msg) => {
    try {
      chrome.runtime.sendMessage(msg).catch(() => {});
    } catch (_) {
      // Extension was reloaded; this old script can't talk to it anymore.
    }
  };

  // While something plays, check in every 3s. Without this, a video that just keeps playing
  // never makes Chrome talk to the widget, so a "pause" for the fun limit could never arrive.
  let ping = null;
  const check = () => {
    const playing = isPlaying();
    if (playing !== last) {
      last = playing;
      send({ type: 'media', playing });
    }
    if (playing && !ping) {
      ping = setInterval(() => {
        if (isPlaying()) {
          send({ type: 'media', playing: true });
        } else {
          clearInterval(ping);
          ping = null;
          check();
        }
      }, 3000);
    }
  };

  // Media events don't bubble, but listening in the capture phase on document catches them all.
  for (const ev of ['play', 'playing', 'pause', 'ended', 'emptied']) {
    document.addEventListener(ev, check, true);
  }

  // Microphone on/off, from mic.js running in the page.
  let micOn = false;
  window.addEventListener('message', (e) => {
    if (e.source === window && e.data?.__stw === 'mic') {
      micOn = !!e.data.on;
      send({ type: 'mic', on: micOn });
    }
  });

  // From background.js when you're over your fun limit: pause every video/audio on this page.
  chrome.runtime.onMessage.addListener((msg) => {
    if (msg?.type === 'pause') {
      for (const m of document.querySelectorAll('video, audio')) m.pause();
    }
  });

  addEventListener('pagehide', () => {
    clearInterval(ping);
    ping = null;
    if (last) {
      last = false;
      send({ type: 'media', playing: false });
    }
    if (micOn) {
      micOn = false;
      send({ type: 'mic', on: false });
    }
  });
})();
