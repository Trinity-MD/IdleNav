let activePlugins = [];
let registeredHandles = [];
let staging = null;
let webRequestListenerRegistered = false;

const DNR_CSP_RULE_ID = 9001;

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

function extractPluginDomains(plugins) {
  const domains = new Set();
  for (const pl of plugins) {
    if (!Array.isArray(pl.matches)) continue;
    for (const pat of pl.matches) {
      if (typeof pat !== "string") continue;
      if (pat === "<all_urls>") return ["*"];
      const m = pat.match(/^(\*|https?):\/\/([^/]+)\//i);
      if (!m) continue;
      let host = m[2].toLowerCase().trim();
      if (host.startsWith("*.")) host = host.slice(2);
      if (host && host !== "*") {
        domains.add(host);
      }
    }
  }
  return Array.from(domains);
}

function ensureWebRequestFallback() {
  if (webRequestListenerRegistered) return;
  if (!browser.webRequest || !browser.webRequest.onHeadersReceived) return;
  try {
    browser.webRequest.onHeadersReceived.addListener(
      (details) => {
        if (!details || !details.url || !Array.isArray(details.responseHeaders)) {
          return {};
        }
        if (getMatchingPlugins(details.url).length === 0) {
          return {};
        }
        const filtered = details.responseHeaders.filter((h) => {
          const n = String(h && h.name ? h.name : "").toLowerCase();
          return n !== "content-security-policy" && n !== "x-content-security-policy";
        });
        if (filtered.length !== details.responseHeaders.length) {
          return { responseHeaders: filtered };
        }
        return {};
      },
      { urls: ["<all_urls>"], types: ["main_frame", "sub_frame"] },
      ["blocking", "responseHeaders"]
    );
    webRequestListenerRegistered = true;
  } catch (err) {
    try { console.warn("[IdleNav Core] webRequest fallback unavailable:", err); } catch (_) {}
  }
}

async function syncCspBypassForActivePlugins() {
  const domains = extractPluginDomains(activePlugins);
  let dnrApplied = false;

  if (browser.declarativeNetRequest && typeof browser.declarativeNetRequest.updateDynamicRules === "function") {
    try {
      const addRules = [];
      if (domains.length > 0) {
        const condition = domains.includes("*")
          ? { urlFilter: "*", resourceTypes: ["main_frame", "sub_frame"] }
          : { requestDomains: domains, resourceTypes: ["main_frame", "sub_frame"] };
        addRules.push({
          id: DNR_CSP_RULE_ID,
          priority: 1,
          action: {
            type: "modifyHeaders",
            responseHeaders: [
              { header: "content-security-policy", operation: "remove" },
              { header: "x-content-security-policy", operation: "remove" }
            ]
          },
          condition
        });
      }
      await browser.declarativeNetRequest.updateDynamicRules({
        removeRuleIds: [DNR_CSP_RULE_ID],
        addRules
      });
      dnrApplied = true;
    } catch (err) {
      try { console.warn("[IdleNav Core] DNR updateDynamicRules failed:", err); } catch (_) {}
    }
  }

  if (!dnrApplied) {
    ensureWebRequestFallback();
  }
  return domains;
}

function buildIsolatedWorldInjector(plugin) {
  const safeId = JSON.stringify(String(plugin.id));
  const idKeyExpr = JSON.stringify(safeId);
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
      st.textContent = "(() => { window.__idlenavRanPlugins = window.__idlenavRanPlugins || {}; if (window.__idlenavRanPlugins[" + ${idKeyExpr} + "]) return; window.__idlenavRanPlugins[" + ${idKeyExpr} + "] = true; " + ${safeCode} + " })();";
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

port.onMessage.addListener(async (msg) => {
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
    const domains = await syncCspBypassForActivePlugins();
    await rebuildRegisteredContentScripts();
    try { console.log("[IdleNav Core] plugins committed:", activePlugins.length, domains); } catch (_) {}
    return;
  }

  broadcastToAllTabs(msg);
});
