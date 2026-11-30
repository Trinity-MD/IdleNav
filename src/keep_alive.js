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

    // -------------------------------------------------------------------------
    // 1. WebGL Quality (144p..1080p / Native), Low-Power, & Static Frame Freeze
    // -------------------------------------------------------------------------
    const nativeDprDesc = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
    const nativeDpr =
        typeof window.devicePixelRatio === "number" && window.devicePixelRatio > 0
            ? window.devicePixelRatio
            : 1;

    let qualityHeight =
        typeof window.__idlenavInitialQualityHeight === "number"
            ? window.__idlenavInitialQualityHeight
            : 360;
    let ecoWebGl = window.__idlenavInitialEco !== false;
    let staticIntervalMs =
        typeof window.__idlenavInitialStaticMs === "number"
            ? window.__idlenavInitialStaticMs
            : 0;
    let preserveBuffer = window.__idlenavPreserveBuffer === true || staticIntervalMs > 0;
    let mutedState = window.__idlenavInitialMuted === true;

    let allowWebGlDraw = true;
    let lastStaticDrawTs = -1e9;
    let forceNextStaticFrame = true;
    const trackedCanvases = [];
    const trackedAudioContexts = [];

    function getBaseDpr() {
        return nativeDprDesc && typeof nativeDprDesc.get === "function"
            ? nativeDprDesc.get.call(window)
            : nativeDpr;
    }

    try {
        Object.defineProperty(window, "devicePixelRatio", {
            get: () => {
                const base = getBaseDpr();
                if (qualityHeight > 0) {
                    const vh = Math.max(
                        1,
                        window.innerHeight ||
                            (document.documentElement && document.documentElement.clientHeight) ||
                            720
                    );
                    return Math.max(0.15, Math.min(base, qualityHeight / vh));
                }
                return base;
            },
            configurable: true,
        });
    } catch (_) {}

    function applyCanvasStyle(canvas) {
        if (!canvas || !canvas.style) {
            return;
        }
        canvas.style.imageRendering =
            qualityHeight > 0 && qualityHeight <= 480 ? "pixelated" : "";
    }

    function refreshAllTrackedCanvases() {
        for (let i = trackedCanvases.length - 1; i >= 0; i--) {
            const c = trackedCanvases[i].deref ? trackedCanvases[i].deref() : null;
            if (!c) {
                trackedCanvases.splice(i, 1);
            } else {
                applyCanvasStyle(c);
            }
        }
    }

    try {
        const origGetContext = HTMLCanvasElement.prototype.getContext;
        HTMLCanvasElement.prototype.getContext = function (type, attrs) {
            if (type === "webgl" || type === "webgl2" || type === "experimental-webgl") {
                const merged = Object.assign({}, attrs || {});
                if (preserveBuffer || staticIntervalMs > 0) {
                    merged.preserveDrawingBuffer = true;
                }
                if (ecoWebGl) {
                    merged.powerPreference = "low-power";
                    if (qualityHeight > 0) {
                        merged.antialias = false;
                    }
                }
                const gl = origGetContext.call(this, type, merged);
                if (gl && !gl.__idlenavWrapped) {
                    gl.__idlenavWrapped = true;
                    if (typeof WeakRef === "function") {
                        trackedCanvases.push(new WeakRef(this));
                    }
                    applyCanvasStyle(this);
                    for (const m of [
                        "clear",
                        "drawArrays",
                        "drawElements",
                        "drawArraysInstanced",
                        "drawElementsInstanced",
                        "drawRangeElements",
                    ]) {
                        if (typeof gl[m] === "function") {
                            const origFn = gl[m];
                            gl[m] = function () {
                                if (staticIntervalMs > 0 && !allowWebGlDraw) {
                                    return;
                                }
                                return origFn.apply(this, arguments);
                            };
                        }
                    }
                }
                return gl;
            }
            return origGetContext.call(this, type, attrs);
        };
    } catch (_) {}

    // Track WebAudio contexts so Mute also suspends WebAudio synthesis cleanly.
    for (const key of ["AudioContext", "webkitAudioContext"]) {
        try {
            const OrigCtx = window[key];
            if (typeof OrigCtx === "function") {
                window[key] = function () {
                    const ctx = new OrigCtx(...arguments);
                    if (typeof WeakRef === "function") {
                        trackedAudioContexts.push(new WeakRef(ctx));
                    }
                    if (mutedState && typeof ctx.suspend === "function") {
                        try {
                            ctx.suspend().catch(() => {});
                        } catch (_) {}
                    }
                    return ctx;
                };
                window[key].prototype = OrigCtx.prototype;
            }
        } catch (_) {}
    }

    window.__idlenavSetRenderQuality = function (heightPx, eco) {
        const parsed = Number(heightPx);
        const nextH =
            Number.isFinite(parsed) && parsed > 0 ? Math.max(144, Math.min(2160, Math.round(parsed))) : 0;
        const nextEco = eco !== false;
        if (nextH === qualityHeight && nextEco === ecoWebGl) {
            return;
        }
        qualityHeight = nextH;
        ecoWebGl = nextEco;
        refreshAllTrackedCanvases();
        try {
            window.dispatchEvent(new Event("resize"));
        } catch (_) {}
    };

    window.__idlenavSetStaticInterval = function (ms) {
        const parsed = Number(ms);
        const nextMs = Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed) : 0;
        if (nextMs === staticIntervalMs) {
            return;
        }
        const wasFrozen = staticIntervalMs > 0;
        staticIntervalMs = nextMs;
        if (nextMs > 0) {
            preserveBuffer = true;
        }
        if (staticIntervalMs === 0) {
            allowWebGlDraw = true;
            forceNextStaticFrame = true;
        } else if (!wasFrozen) {
            forceNextStaticFrame = true;
        }
    };

    window.__idlenavSetMuted = function (muted) {
        mutedState = !!muted;
        for (let i = trackedAudioContexts.length - 1; i >= 0; i--) {
            const ctx = trackedAudioContexts[i].deref ? trackedAudioContexts[i].deref() : null;
            if (!ctx) {
                trackedAudioContexts.splice(i, 1);
                continue;
            }
            try {
                if (mutedState && ctx.state === "running" && typeof ctx.suspend === "function") {
                    ctx.suspend().catch(() => {});
                } else if (!mutedState && ctx.state === "suspended" && typeof ctx.resume === "function") {
                    ctx.resume().catch(() => {});
                }
            } catch (_) {}
        }
        try {
            document.querySelectorAll("audio, video").forEach((el) => {
                el.muted = mutedState;
            });
        } catch (_) {}
    };

    for (const evt of ["pointerdown", "keydown"]) {
        window.addEventListener(
            evt,
            () => {
                if (staticIntervalMs > 0) {
                    forceNextStaticFrame = true;
                }
            },
            { capture: true, passive: true }
        );
    }

    // -------------------------------------------------------------------------
    // 2. Smart requestAnimationFrame pacing + Static Snapshot Gate + Fallback
    // -------------------------------------------------------------------------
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
        if (staticIntervalMs > 0) {
            if (forceNextStaticFrame || timestamp - lastStaticDrawTs >= staticIntervalMs) {
                allowWebGlDraw = true;
                lastStaticDrawTs = timestamp;
                forceNextStaticFrame = false;
            } else {
                allowWebGlDraw = false;
            }
        } else {
            allowWebGlDraw = true;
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

        if (staticIntervalMs > 0) {
            allowWebGlDraw = false;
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
