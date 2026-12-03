let activePlugins = [];
let registeredHandles = [];
let staging = null;

function matchesUrl(url, pattern) {
  if (!url || !pattern) return false;
  if (pattern === "<all_urls>") {
    return /^(https?|file|ftp|wss?):\/\//i.test(url);
  }
  const m = pattern.match(/^(\*|https?|wss?):\/\/([^/]+)(\/.*)$/i);
  if (!m) return false;

  let parsed;
  try {
    parsed = new URL(url);
  } catch (_) {
    return false;
  }

  const patScheme = m[1].toLowerCase();
  const patHost = m[2].toLowerCase();
  const patPath = m[3];

  const scheme = parsed.protocol.replace(/:$/, "").toLowerCase();
  if (patScheme === "*") {
    if (scheme !== "http" && scheme !== "https") return false;
  } else if (scheme !== patScheme) {
    return false;
  }

  const host = parsed.hostname.toLowerCase();
  if (patHost !== "*") {
    if (patHost.startsWith("*.")) {
      const bare = patHost.slice(2);
      if (host !== bare && !host.endsWith("." + bare)) return false;
    } else if (host !== patHost) {
      return false;
    }
  }

  const fullPath = parsed.pathname + parsed.search;
  const escaped = patPath.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*");
  return new RegExp("^" + escaped + "$").test(fullPath);
}

function getMatchingPlugins(url) {
  return activePlugins.filter((pl) => {
    if (!Array.isArray(pl.matches) || !pl.code) return false;
    return pl.matches.some((pat) => matchesUrl(url, pat));
  });
}

function buildIsolatedWorldInjector(plugin) {
  const safeId = JSON.stringify(String(plugin.id));
  const safeCode = JSON.stringify(String(plugin.code));
  const world = plugin.world === "ISOLATED" ? "ISOLATED" : "MAIN";
  if (world === "ISOLATED") {
    return `(() => {
      window.__idlenavIsoRan = window.__idlenavIsoRan || {};
      if (window.__idlenavIsoRan[${safeId}]) return;
      window.__idlenavIsoRan[${safeId}] = true;
      ${plugin.code}
    })();`;
  }
  return `(() => {
    const markerAttr = "data-idlenav-plugin-" + ${safeId}.replace(/[^a-zA-Z0-9_-]/g, "_");
    const root = document.documentElement || document.head || document;
    if (root && root.getAttribute && root.getAttribute(markerAttr) === "1") return;
    if (root && root.setAttribute) root.setAttribute(markerAttr, "1");
    try {
      const parent = document.head || document.documentElement;
      if (!parent) return;
      const st = document.createElement("script");
      st.textContent = "(() => { window.__idlenavRanPlugins = window.__idlenavRanPlugins || {}; if (window.__idlenavRanPlugins[" + ${safeId} + "]) return; window.__idlenavRanPlugins[" + ${safeId} + "] = true; " + ${safeCode} + " })();";
      parent.appendChild(st);
      st.remove();
    } catch (_) {}
  })();`;
}

async function rebuildRegisteredContentScripts() {
  for (const h of registeredHandles) {
    try {
      if (h && typeof h.unregister === "function") {
        await h.unregister();
      }
    } catch (_) {}
  }
  registeredHandles = [];

  if (!browser.contentScripts || typeof browser.contentScripts.register !== "function") {
    return;
  }

  for (const pl of activePlugins) {
    try {
      const handle = await browser.contentScripts.register({
        matches: pl.matches,
        runAt: pl.runAt || "document_start",
        js: [{ code: buildIsolatedWorldInjector(pl) }]
      });
      if (handle) registeredHandles.push(handle);
    } catch (_) {}
  }
}

function broadcastToAllTabs(msg) {
  browser.tabs.query({}).then((tabs) => {
    for (const tab of tabs) {
      if (tab && typeof tab.id === "number") {
        browser.tabs.sendMessage(tab.id, msg).catch(() => {});
      }
    }
  }).catch(() => {});
}

browser.runtime.onMessage.addListener((msg) => {
  if (msg && msg.__idlenavGetPlugins === true) {
    const matched = getMatchingPlugins(msg.url).map((pl) => ({
      id: pl.id,
      world: pl.world || "MAIN",
      code: pl.code
    }));
    return Promise.resolve({ plugins: matched });
  }
  return undefined;
});

const port = browser.runtime.connectNative("idlenav_core");

port.onMessage.addListener((msg) => {
  if (!msg || typeof msg !== "object") return;

  if (msg.cmd === "plugins_begin") {
    staging = {
      revision: msg.revision || 0,
      map: new Map()
    };
    return;
  }

  if (msg.cmd === "plugin_chunk") {
    if (!staging || !msg.id) return;
    let entry = staging.map.get(msg.id);
    if (!entry) {
      entry = {
        id: msg.id,
        matches: Array.isArray(msg.matches) ? msg.matches : [],
        runAt: msg.runAt || "document_start",
        world: msg.world || "MAIN",
        chunks: []
      };
      staging.map.set(msg.id, entry);
    }
    entry.chunks[msg.chunkIndex || 0] = msg.data || "";
    return;
  }

  if (msg.cmd === "plugins_commit") {
    if (staging) {
      activePlugins = Array.from(staging.map.values()).map((entry) => ({
        id: entry.id,
        matches: entry.matches,
        runAt: entry.runAt,
        world: entry.world,
        code: entry.chunks.join("")
      }));
      staging = null;
    } else {
      activePlugins = [];
    }
    rebuildRegisteredContentScripts();
    return;
  }

  broadcastToAllTabs(msg);
});
