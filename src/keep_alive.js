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

    // Smart requestAnimationFrame pacing + VSync-loss fallback:
    // - targetFps == 0: native 60 FPS VSync with automatic ~20 FPS fallback if DWM pauses VSync
    // - targetFps > 0: event-driven timer pacing at targetFps (no busy polling, works in tray/focus/grid)
    const nativeRAF = window.requestAnimationFrame.bind(window);
    const nativeCancelRAF = window.cancelAnimationFrame.bind(window);
    const pendingCallbacks = new Map();
    let nextHandle = 1;
    let targetFps = typeof window.__idlenavInitialFps === "number" ? window.__idlenavInitialFps : 20;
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
