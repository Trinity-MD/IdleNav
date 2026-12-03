(() => {
  if (window.__idlenavPageHook) return;
  window.__idlenavPageHook = true;
  window.__idlenavIdleTotal = false;
  window.__idlenavQuality = "native";
  window.__idlenavZoomPct = 100;
  window.__idlenavDoubleTapZoom = false;
  window.__idlenavMuted = false;
  window.__idlenavRanPlugins = window.__idlenavRanPlugins || {};

  let curtainEl = null;
  let hudObserver = null;
  const audioContexts = new Set();
  const nativeDpr = Math.max(window.devicePixelRatio || 1, 1);

  function getBaseCssWidth() {
    try {
      const sw = Math.max(window.screen.width || 0, 240);
      const sh = Math.max(window.screen.height || 0, 240);
      const isLandscape = window.matchMedia && window.matchMedia("(orientation: landscape)").matches;
      return isLandscape ? Math.max(sw, sh) : Math.min(sw, sh);
    } catch (_) {
      return 360;
    }
  }

  // Compensate BlockIdle extension container so it keeps 100% crisp visual size regardless of page zoom
  function compensateExtensionHud(num) {
    try {
      const hud = document.getElementById("bi-hud-root");
      if (!hud) return;
      if (num === 100) {
        hud.style.zoom = "";
        hud.style.height = "100vh";
      } else {
        hud.style.zoom = (100 / num).toFixed(4);
        hud.style.height = num + "vh";
      }
    } catch (_) {}
  }

  function ensureHudObserver() {
    if (hudObserver || typeof MutationObserver === "undefined") return;
    try {
      const target = document.documentElement;
      if (!target) return;
      hudObserver = new MutationObserver(() => {
        if (document.getElementById("bi-hud-root")) {
          compensateExtensionHud(window.__idlenavZoomPct);
        }
      });
      hudObserver.observe(target, { childList: true, subtree: true });
    } catch (_) {}
  }

  // True viewport scaling (50% - 150%) so HUD shrinks while WebGL canvas fills 100% of screen
  function applyPageZoom(pct) {
    const num = Math.max(50, Math.min(150, Math.round(Number(pct) || 100)));
    window.__idlenavZoomPct = num;
    const applyMeta = () => {
      try {
        if (document.documentElement) {
          document.documentElement.style.zoom = "";
        }
        const head = document.head || document.documentElement;
        if (!head) return;
        let meta = document.querySelector('meta[name="viewport"]');
        if (!meta) {
          meta = document.createElement("meta");
          meta.setAttribute("name", "viewport");
          head.appendChild(meta);
        }
        if (num === 100) {
          meta.setAttribute(
            "content",
            "width=device-width, initial-scale=1.0, minimum-scale=0.5, maximum-scale=3.0, user-scalable=yes"
          );
        } else {
          const scale = num / 100;
          const baseWidth = getBaseCssWidth();
          const targetWidth = Math.max(240, Math.round(baseWidth / scale));
          meta.setAttribute(
            "content",
            `width=${targetWidth}, initial-scale=${scale.toFixed(3)}, minimum-scale=${Math.min(scale, 0.5).toFixed(3)}, maximum-scale=3.0, user-scalable=yes`
          );
        }
        compensateExtensionHud(num);
        ensureHudObserver();
        window.dispatchEvent(new Event("resize"));
        window.setTimeout(() => {
          try {
            compensateExtensionHud(window.__idlenavZoomPct);
            window.dispatchEvent(new Event("resize"));
          } catch (_) {}
        }, 120);
      } catch (_) {}
    };

    if (document.head || document.documentElement) {
      applyMeta();
    } else {
      window.addEventListener("DOMContentLoaded", applyMeta, { once: true });
    }
  }

  // Toggle accidental double-tap zoom without touching <canvas> interaction
  function applyDoubleTapZoom(enabled) {
    window.__idlenavDoubleTapZoom = !!enabled;
    const applyStyle = () => {
      try {
        const existing = document.getElementById("__idlenav_touch_style");
        if (enabled) {
          if (existing) existing.remove();
          return;
        }
        if (!existing && (document.head || document.documentElement)) {
          const st = document.createElement("style");
          st.id = "__idlenav_touch_style";
          st.textContent = "html, body { touch-action: manipulation !important; }";
          (document.head || document.documentElement).appendChild(st);
        }
      } catch (_) {}
    };
    if (document.head || document.documentElement) {
      applyStyle();
    } else {
      window.addEventListener("DOMContentLoaded", applyStyle, { once: true });
    }
  }

  window.addEventListener("orientationchange", () => {
    window.setTimeout(() => applyPageZoom(window.__idlenavZoomPct), 150);
  });

  // Visibility spoof
  try {
    Object.defineProperty(Document.prototype, "hidden", {
      configurable: true,
      get: () => false
    });
    Object.defineProperty(Document.prototype, "visibilityState", {
      configurable: true,
      get: () => "visible"
    });
    Document.prototype.hasFocus = () => true;
  } catch (_) {}

  // Render quality scale (native or fixed height 240..720)
  function applyRenderQuality(q) {
    window.__idlenavQuality = q || "native";
    const targetH = q === "240p" ? 240 : q === "360p" ? 360 : q === "480p" ? 480 : q === "720p" ? 720 : 0;
    try {
      if (targetH > 0 && window.innerHeight > 0) {
        const scaled = Math.min(nativeDpr, Math.max(0.25, targetH / window.innerHeight));
        Object.defineProperty(window, "devicePixelRatio", {
          configurable: true,
          get: () => scaled
        });
      } else {
        Object.defineProperty(window, "devicePixelRatio", {
          configurable: true,
          get: () => nativeDpr
        });
      }
      window.dispatchEvent(new Event("resize"));
    } catch (_) {}
  }

  // Mute AudioContext & media elements on demand
  try {
    const OrigAC = window.AudioContext || window.webkitAudioContext;
    if (typeof OrigAC === "function") {
      const WrappedAC = function (...args) {
        const ctx = new OrigAC(...args);
        audioContexts.add(ctx);
        if (window.__idlenavMuted && typeof ctx.suspend === "function") {
          ctx.suspend().catch(() => {});
        }
        return ctx;
      };
      WrappedAC.prototype = OrigAC.prototype;
      if (window.AudioContext) window.AudioContext = WrappedAC;
      if (window.webkitAudioContext) window.webkitAudioContext = WrappedAC;
    }
  } catch (_) {}

  function applyMute(muted) {
    window.__idlenavMuted = !!muted;
    for (const ctx of audioContexts) {
      try {
        if (muted && ctx.state === "running") ctx.suspend().catch(() => {});
        else if (!muted && ctx.state === "suspended") ctx.resume().catch(() => {});
      } catch (_) {}
    }
    try {
      document.querySelectorAll("audio, video").forEach((el) => {
        el.muted = !!muted;
      });
    } catch (_) {}
  }

  // WebGL Idle Total hook
  try {
    const origGetContext = HTMLCanvasElement.prototype.getContext;
    const hookedCtx = new WeakSet();

    HTMLCanvasElement.prototype.getContext = function (type, attrs) {
      const ctx = origGetContext.apply(this, arguments);
      if (ctx && !hookedCtx.has(ctx) && (type === "webgl" || type === "webgl2" || type === "experimental-webgl")) {
        hookedCtx.add(ctx);
        for (const fnName of ["clear", "drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced", "drawRangeElements"]) {
          const origFn = ctx[fnName];
          if (typeof origFn === "function") {
            ctx[fnName] = function () {
              if (window.__idlenavIdleTotal === true) return;
              return origFn.apply(this, arguments);
            };
          }
        }
      }
      return ctx;
    };

    const nativeRAF = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = function (cb) {
      if (window.__idlenavIdleTotal === true) {
        return window.setTimeout(() => {
          try { cb(performance.now()); } catch (_) {}
        }, 450);
      }
      return nativeRAF(cb);
    };
  } catch (_) {}

  function applyIdleTotal(enabled) {
    window.__idlenavIdleTotal = !!enabled;
    try {
      if (enabled) {
        if (!curtainEl && document.documentElement) {
          curtainEl = document.createElement("div");
          curtainEl.id = "__idlenav_idle_curtain";
          curtainEl.style.cssText = "position:fixed;inset:0;z-index:2147483647;background:#000000;pointer-events:none;opacity:1;";
          document.documentElement.appendChild(curtainEl);
        } else if (curtainEl) {
          curtainEl.style.display = "block";
        }
      } else if (curtainEl) {
        curtainEl.style.display = "none";
      }
    } catch (_) {}
  }

  function runPluginsInMainWorld(plugins) {
    if (!Array.isArray(plugins)) return;
    window.__idlenavRanPlugins = window.__idlenavRanPlugins || {};
    for (const pl of plugins) {
      if (!pl || !pl.id || !pl.code) continue;
      if (window.__idlenavRanPlugins[pl.id]) continue;

      let executed = false;
      try {
        const parent = document.head || document.documentElement;
        if (parent) {
          const safeId = JSON.stringify(String(pl.id));
          const st = document.createElement("script");
          st.textContent = `(() => {
            window.__idlenavRanPlugins = window.__idlenavRanPlugins || {};
            if (window.__idlenavRanPlugins[${safeId}]) return;
            window.__idlenavRanPlugins[${safeId}] = true;
            ${pl.code}
          })();`;
          parent.appendChild(st);
          st.remove();
          executed = !!window.__idlenavRanPlugins[pl.id];
        }
      } catch (_) {}

      if (!executed) {
        try {
          (0, eval)(pl.code);
          window.__idlenavRanPlugins[pl.id] = true;
          executed = true;
        } catch (err) {
          try { console.error("[IdleNav Core] plugin blocked/error:", pl.id, err); } catch (_) {}
        }
      }
      if (executed) {
        try { console.log("[IdleNav Core] running plugin:", pl.id); } catch (_) {}
      }
    }
    compensateExtensionHud(window.__idlenavZoomPct);
    ensureHudObserver();
  }

  window.addEventListener("message", (ev) => {
    if (ev.source !== window || !ev.data || !ev.data.__idlenavBridge) return;
    const p = ev.data.payload;
    if (!p || typeof p !== "object") return;
    if (p.cmd === "set_idle_total") applyIdleTotal(!!p.enabled);
    if (p.cmd === "set_render_quality") applyRenderQuality(p.quality);
    if (p.cmd === "set_zoom") applyPageZoom(p.zoomPct);
    if (p.cmd === "set_double_tap_zoom") applyDoubleTapZoom(!!p.enabled);
    if (p.cmd === "set_muted") applyMute(!!p.muted);
    if (p.cmd === "run_plugins") runPluginsInMainWorld(p.plugins);
  });

  // Apply default touch-action immediately on load to prevent accidental double-tap zoom
  applyDoubleTapZoom(false);
})();
