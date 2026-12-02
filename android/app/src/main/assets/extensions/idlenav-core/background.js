const port = browser.runtime.connectNative("idlenav_core");

port.onMessage.addListener((msg) => {
  if (!msg || typeof msg !== "object") return;
  browser.tabs.query({}).then((tabs) => {
    for (const tab of tabs) {
      if (tab && typeof tab.id === "number") {
        browser.tabs.sendMessage(tab.id, msg).catch(() => {});
      }
    }
  }).catch(() => {});
});
