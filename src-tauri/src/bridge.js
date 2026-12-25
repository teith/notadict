// Carries commands from the interface to the app on Android, in place of Tauri's
// own script, which WebView before 60 cannot read. The system runs it in every
// frame, but articles come from strangers and must not learn the key.
(function () {
  // Calls between browsers are the one way to the network that a page cannot forbid.
  // Articles have to lose it here: a script can hide from their own code in a new frame.
  if (self !== top) ['RTCPeerConnection', 'webkitRTCPeerConnection'].forEach(function (name) {
    if (name in window) Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false });
  });
  if (self !== top) return;
  const key = __INVOKE_KEY__;
  Object.defineProperty(window.__TAURI_INTERNALS__, 'postMessage', {
    value: function (m) {
      window.ipc.postMessage(JSON.stringify({
        cmd: m.cmd,
        callback: m.callback,
        error: m.error,
        payload: m.payload,
        // Answers come straight back instead of being fetched.
        options: { headers: (m.options && m.options.headers) || {}, customProtocolIpcBlocked: true },
        __TAURI_INVOKE_KEY__: key,
      }));
    },
  });
})();
