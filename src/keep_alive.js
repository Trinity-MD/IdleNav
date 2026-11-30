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

    // Fallback requestAnimationFrame watchdog when DWM pauses VSync (tray / minimized / occluded).
    const nativeRAF = window.requestAnimationFrame.bind(window);
    const nativeCancelRAF = window.cancelAnimationFrame.bind(window);
    const pendingCallbacks = new Map();
    let nextHandle = 1;
    let lastNativeTick = performance.now();

    window.requestAnimationFrame = function (callback) {
        if (typeof callback !== "function") {
            return nativeRAF(callback);
        }
        const handle = nextHandle++;
        const entry = { callback, nativeId: 0 };
        pendingCallbacks.set(handle, entry);

        entry.nativeId = nativeRAF((timestamp) => {
            lastNativeTick = performance.now();
            if (!pendingCallbacks.delete(handle)) {
                return;
            }
            callback(timestamp);
        });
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

    setInterval(() => {
        const now = performance.now();
        if (pendingCallbacks.size > 0 && now - lastNativeTick > 120) {
            const batch = Array.from(pendingCallbacks.entries());
            pendingCallbacks.clear();
            for (const [, entry] of batch) {
                if (entry.nativeId) {
                    nativeCancelRAF(entry.nativeId);
                }
                try {
                    entry.callback(now);
                } catch (_) {}
            }
        }
    }, 50);
})();
