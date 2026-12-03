// Isolated-world bridge forwarding native commands from background.js to page_hook.js in MAIN world,
// and fetching matching user plugins for the current URL at document_start.
browser.runtime.onMessage.addListener((msg) => {
  if (!msg || typeof msg !== "object") return;
  try {
    window.postMessage({ __idlenavBridge: true, payload: msg }, "*");
  } catch (_) {}
});

function executeIsolatedPlugin(pl) {
  window.__idlenavIsoRan = window.__idlenavIsoRan || {};
  if (window.__idlenavIsoRan[pl.id]) return;
  window.__idlenavIsoRan[pl.id] = true;
  try {
    (0, eval)(pl.code);
  } catch (_) {}
}

try {
  browser.runtime
    .sendMessage({ __idlenavGetPlugins: true, url: location.href })
    .then((res) => {
      if (!res || !Array.isArray(res.plugins) || res.plugins.length === 0) return;
      const mainPlugins = [];
      for (const pl of res.plugins) {
        if (pl.world === "ISOLATED") {
          executeIsolatedPlugin(pl);
        } else {
          mainPlugins.push(pl);
        }
      }
      if (mainPlugins.length > 0) {
        window.postMessage(
          {
            __idlenavBridge: true,
            payload: { cmd: "run_plugins", plugins: mainPlugins }
          },
          "*"
        );
      }
    })
    .catch(() => {});
} catch (_) {}
