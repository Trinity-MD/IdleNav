(() => {
    if (window.__idlenavKeepAliveInstalled) {
        return;
    }
    window.__idlenavKeepAliveInstalled = true;

    try {
        const docProto = Document.prototype;
        Object.defineProperty(docProto, "hidden", {
            get: () => false,
            configurable: true,
        });
        Object.defineProperty(docProto, "visibilityState", {
            get: () => "visible",
            configurable: true,
        });
        Object.defineProperty(docProto, "webkitHidden", {
            get: () => false,
            configurable: true,
        });
        Object.defineProperty(docProto, "webkitVisibilityState", {
            get: () => "visible",
            configurable: true,
        });
        docProto.hasFocus = function () {
            return true;
        };
    } catch (_) {}

    const blockWindowAndDocEvent = (e) => {
        if (e.target === window || e.target === document) {
            e.stopImmediatePropagation();
        }
    };

    for (const evt of ["visibilitychange", "webkitvisibilitychange", "pagehide", "freeze"]) {
        window.addEventListener(evt, (e) => e.stopImmediatePropagation(), true);
        document.addEventListener(evt, (e) => e.stopImmediatePropagation(), true);
    }

    // Only block blur when targeting window/document so inputs and chat boxes still blur normally.
    window.addEventListener("blur", blockWindowAndDocEvent, true);
    document.addEventListener("blur", blockWindowAndDocEvent, true);

    // WebGL Render Scale & Low-Power / No-MSAA optimization (cuts GPU 3D load significantly)
    const nativeDprDesc = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
    const nativeDpr = typeof window.devicePixelRatio === "number" && window.devicePixelRatio > 0
        ? window.devicePixelRatio
        : 1;
    let renderScalePct = typeof window.__idlenavInitialScale === "number" ? window.__idlenavInitialScale : 65;
    let ecoWebGl = window.__idlenavInitialEco !== false;

    try {
        Object.defineProperty(window, "devicePixelRatio", {
            get: () => {
                if (renderScalePct < 100) {
                    return Math.max(0.5, Math.min(2.0, renderScalePct / 100));
                }
                return nativeDprDesc && typeof nativeDprDesc.get === "function"
                    ? nativeDprDesc.get.call(window)
                    : nativeDpr;
            },
            configurable: true,
        });
    } catch (_) {}

    try {
        const origGetContext = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function (type, attrs) {
            if (
                ecoWebGl &&
                (type === "webgl" || type === "webgl2" || type === "experimental-webgl")
            ) {
                const merged = Object.assign({}, attrs || {}, {
                    powerPreference: "low-power",
                });
                if (renderScalePct < 100) {
                    merged.antialias = false;
                }
                return origGetContext.call(this, type, merged);
            }
            return origGetContext.call(this, type, attrs);
        };
    } catch (_) {}

    window.__idlenavSetRenderScale = function (pct, eco) {
        const parsed = Number(pct);
        const nextPct = Number.isFinite(parsed) ? Math.max(50, Math.min(100, Math.round(parsed))) : 65;
        const nextEco = eco !== false;
        if (nextPct === renderScalePct && nextEco === ecoWebGl) {
            return;
        }
        renderScalePct = nextPct;
        ecoWebGl = nextEco;
        try {
            window.dispatchEvent(new Event("resize"));
        } catch (_) {}
    };

    // Smart requestAnimationFrame pacing + VSync-loss fallback:
    // - targetFps == 0: native 60 FPS VSync with automatic ~20 FPS fallback if DWM pauses VSync
    // - targetFps > 0: event-driven timer pacing at targetFps (no busy polling, works in tray/focus/grid)
    const nativeRAF = window.requestAnimationFrame.bind(window);
    const nativeCancelRAF = window.cancelAnimationFrame.bind(window);
    const pendingCallbacks = new Map();
    let nextHandle = 1;
    let targetFps = typeof window.__idlenavInitialFps === "number" ? window.__idlenavInitialFps : 10;
    let lastNativeTick = performance.now();
    let lastPacedFlush = 0;
    let pacedTimerId = 0;
    let nativeWatchdogId = 0;

    function flushPending(timestamp) {
        if (pendingCallbacks.size === 0) {
            return;
        }
        const batch = Array.from(pendingCallbacks.entries());
        pendingCallbacks.clear();
        for (const [, entry] of batch) {
            if (entry.nativeId) {
                nativeCancelRAF(entry.nativeId);
            }
            try {
                entry.callback(timestamp);
            } catch (_) {}
        }
    }

    function ensureNativeWatchdog() {
        if (nativeWatchdogId || targetFps > 0) {
            return;
        }
        nativeWatchdogId = setInterval(() => {
            if (targetFps > 0 || pendingCallbacks.size === 0) {
                clearInterval(nativeWatchdogId);
                nativeWatchdogId = 0;
                return;
            }
            const now = performance.now();
            if (now - lastNativeTick > 120) {
                flushPending(now);
            }
        }, 50);
    }

    function schedulePacedFlush() {
        if (pacedTimerId || pendingCallbacks.size === 0 || targetFps <= 0) {
            return;
        }
        const minInterval = Math.max(16, Math.round(1000 / targetFps));
        const now = performance.now();
        const delay = Math.max(0, minInterval - (now - lastPacedFlush));
        pacedTimerId = setTimeout(() => {
            pacedTimerId = 0;
            if (targetFps <= 0 || pendingCallbacks.size === 0) {
                return;
            }
            const ts = performance.now();
            lastPacedFlush = ts;
            flushPending(ts);
        }, delay);
    }

    window.__idlenavSetTargetFps = function (fps) {
        const parsed = Number(fps);
        const nextFps = Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed) : 0;
        if (nextFps === targetFps) {
            return;
        }
        targetFps = nextFps;
        if (pacedTimerId) {
            clearTimeout(pacedTimerId);
            pacedTimerId = 0;
        }
        if (nativeWatchdogId && targetFps > 0) {
            clearInterval(nativeWatchdogId);
            nativeWatchdogId = 0;
        }
        if (pendingCallbacks.size > 0) {
            if (targetFps > 0) {
                schedulePacedFlush();
            } else {
                const now = performance.now();
                lastNativeTick = now;
                flushPending(now);
                ensureNativeWatchdog();
            }
        }
    };

    window.requestAnimationFrame = function (callback) {
        if (typeof callback !== "function") {
            return nativeRAF(callback);
        }
        const handle = nextHandle++;
        const entry = { callback, nativeId: 0 };
        pendingCallbacks.set(handle, entry);

        if (targetFps > 0) {
            schedulePacedFlush();
        } else {
            entry.nativeId = nativeRAF((timestamp) => {
                lastNativeTick = performance.now();
                if (!pendingCallbacks.delete(handle)) {
                    return;
                }
                callback(timestamp);
            });
            ensureNativeWatchdog();
        }
        return handle;
    };

    window.cancelAnimationFrame = function (handle) {
        const entry = pendingCallbacks.get(handle);
        if (entry) {
            pendingCallbacks.delete(handle);
            if (entry.nativeId) {
                nativeCancelRAF(entry.nativeId);
            }
            return;
        }
        nativeCancelRAF(handle);
    };
})();
