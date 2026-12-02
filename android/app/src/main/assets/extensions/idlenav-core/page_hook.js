(() => {
  if (window.__idlenavPageHook) return;
  window.__idlenavPageHook = true;
  window.__idlenavIdleTotal = false;
  window.__idlenavQuality = "native";
  window.__idlenavZoomPct = 100;
  window.__idlenavMuted = false;

  let curtainEl = null;
  const audioContexts = new Set();
  const nativeDpr = Math.max(window.devicePixelRatio || 1, 1);

  // 1b. Configurable page UI zoom (50% - 150%) using CSS zoom + resize event
  function applyPageZoom(pct) {
    const num = Math.max(50, Math.min(150, Math.round(Number(pct) || 100)));
    window.__idlenavZoomPct = num;
    const applyToRoot = () => {
      try {
        if (!document.documentElement) return;
        document.documentElement.style.zoom = num === 100 ? "" : (num / 100).toFixed(2);
        window.dispatchEvent(new Event("resize"));
      } catch (_) {}
    };
    if (document.documentElement) {
      applyToRoot();
    } else {
      window.addEventListener("DOMContentLoaded", applyToRoot, { once: true });
    }
  }

  // 1. Visibility spoof (safe MAIN world getters, no global addEventListener override)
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

  // 2. Render quality scale (native or fixed height 240..720)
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

  // 3. Mute AudioContext & media elements on demand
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

  // 4. WebGL Idle Total hook (zero overhead when Idle Total is OFF)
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

  window.addEventListener("message", (ev) => {
    if (ev.source !== window || !ev.data || !ev.data.__idlenavBridge) return;
    const p = ev.data.payload;
    if (!p || typeof p !== "object") return;
    if (p.cmd === "set_idle_total") applyIdleTotal(!!p.enabled);
    if (p.cmd === "set_render_quality") applyRenderQuality(p.quality);
    if (p.cmd === "set_zoom") applyPageZoom(p.zoomPct);
    if (p.cmd === "set_muted") applyMute(!!p.muted);
  });
})();
