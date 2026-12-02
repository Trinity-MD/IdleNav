// Isolated-world bridge forwarding native commands from background.js to page_hook.js in MAIN world.
browser.runtime.onMessage.addListener((msg) => {
  if (!msg || typeof msg !== "object") return;
  try {
    window.postMessage({ __idlenavBridge: true, payload: msg }, "*");
  } catch (_) {}
});
