// Runs inside the page itself ("MAIN world") so it can tell when the page is in a call:
// Google Meet, Zoom web, Teams web... It reports only "in a call: yes/no" (to content.js);
// it never reads or records any audio.
//
// In a call = the page holds a live microphone, OR it has a connected WebRTC link that's
// receiving someone's audio. The second part matters: muted, mic off, or just listening to a
// class is still a call, and Meet can let go of the microphone while you're muted.
(() => {
  const tracks = new Set();
  const links = new Set();
  let last = false;

  const inCall = () => {
    for (const t of tracks) if (t.readyState !== 'live') tracks.delete(t);
    for (const pc of links) if (pc.connectionState === 'closed') links.delete(pc);
    if (tracks.size > 0) return true;
    for (const pc of links) {
      try {
        if (
          pc.connectionState === 'connected' &&
          pc.getReceivers().some((r) => r.track?.kind === 'audio' && r.track.readyState === 'live')
        ) {
          return true;
        }
      } catch (_) {}
    }
    return false;
  };

  const post = () => {
    const on = inCall();
    if (on !== last) {
      last = on;
      window.postMessage({ __stw: 'mic', on }, '*');
    }
  };

  // Microphone: wrap getUserMedia to see the audio tracks the page gets.
  const md = navigator.mediaDevices;
  if (md?.getUserMedia) {
    const original = md.getUserMedia.bind(md);
    md.getUserMedia = async (constraints) => {
      const stream = await original(constraints);
      for (const t of stream.getAudioTracks()) {
        tracks.add(t);
        t.addEventListener('ended', post);
      }
      post();
      return stream;
    };
  }

  // WebRTC links: every call sets the other side's description on its connection, so note the
  // connection there. (The connection itself is left exactly as the page made it.)
  const P = window.RTCPeerConnection?.prototype;
  if (P?.setRemoteDescription) {
    const setRemote = P.setRemoteDescription;
    P.setRemoteDescription = function (...args) {
      if (!links.has(this)) {
        links.add(this);
        try {
          this.addEventListener('connectionstatechange', post);
          this.addEventListener('track', post);
        } catch (_) {}
      }
      return setRemote.apply(this, args);
    };
  }

  // A page stopping the mic itself (track.stop()) fires no event, so re-check now and then.
  setInterval(post, 5000);
})();
