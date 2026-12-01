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
    // 0. Docked Game Panel visibility bridge for extensions (0 IPC when closed)
    // -------------------------------------------------------------------------
    window.__idlenavPanelOpen = window.__idlenavInitialPanelOpen === true;
    window.__idlenavSetPanelOpen = function (open) {
        const next = !!open;
        if (window.__idlenavPanelOpen === next) {
            return;
        }
        window.__idlenavPanelOpen = next;
        try {
            window.dispatchEvent(new CustomEvent("__idlenav_panel_open", { detail: next }));
        } catch (_) {}
    };

    // -------------------------------------------------------------------------
    // 1. WebGL Quality (144p..1080p / Native), No-MSAA, Static Frame & Renderer Hook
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
    let activeThreeRenderer = null;

    function getBaseDpr() {
        return nativeDprDesc && typeof nativeDprDesc.get === "function"
            ? nativeDprDesc.get.call(window)
            : nativeDpr;
    }

    function computeTargetDpr() {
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
    }

    try {
        Object.defineProperty(window, "devicePixelRatio", {
            get: computeTargetDpr,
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

    function applyRenderQualityToThreeRenderer(r) {
        if (!r || typeof r.setPixelRatio !== "function") {
            return;
        }
        try {
            const target = computeTargetDpr();
            r.setPixelRatio(target);
            if (typeof r.setSize === "function" && window.innerWidth > 0 && window.innerHeight > 0) {
                r.setSize(window.innerWidth, window.innerHeight, false);
            }
        } catch (_) {}
    }

    function patchThreeRenderer(r) {
        if (!r || typeof r !== "object" || r.__idlenavPatched) {
            return;
        }
        r.__idlenavPatched = true;
        activeThreeRenderer = r;

        // Defeat game-side GRAF_LEVE hardcoding `setPixelRatio(1)` in small Grid tiles.
        if (typeof r.setPixelRatio === "function") {
            const origSetPixelRatio = r.setPixelRatio.bind(r);
            r.setPixelRatio = function (val) {
                const eff = qualityHeight > 0
                    ? Math.min(Number(val) || 1, computeTargetDpr())
                    : val;
                return origSetPixelRatio(eff);
            };
        }

        // Skip full Three.js scene traversal/matrix updates on frozen Static Frame ticks.
        if (typeof r.render === "function") {
            const origRender = r.render.bind(r);
            r.render = function () {
                if (staticIntervalMs > 0 && !allowWebGlDraw) {
                    return;
                }
                return origRender.apply(this, arguments);
            };
        }

        applyRenderQualityToThreeRenderer(r);
    }

    try {
        let backingRenderer = window.__renderizador;
        if (backingRenderer) {
            patchThreeRenderer(backingRenderer);
        }
        Object.defineProperty(window, "__renderizador", {
            get: () => backingRenderer,
            set: (val) => {
                backingRenderer = val;
                patchThreeRenderer(val);
            },
            configurable: true,
        });
    } catch (_) {}

    function refreshAllTrackedCanvases() {
        for (let i = trackedCanvases.length - 1; i >= 0; i--) {
            const c = trackedCanvases[i].deref ? trackedCanvases[i].deref() : null;
            if (!c) {
                trackedCanvases.splice(i, 1);
            } else {
                applyCanvasStyle(c);
            }
        }
        if (activeThreeRenderer) {
            applyRenderQualityToThreeRenderer(activeThreeRenderer);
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
                    merged.antialias = false;
                }
                const gl = origGetContext.call(this, type, merged);
                if (gl && !gl.__idlenavWrapped) {
                    gl.__idlenavWrapped = true;
                    if (typeof WeakRef === "function") {
                        trackedCanvases.push(new WeakRef(this));
                    }
                    applyCanvasStyle(this);

                    if (typeof gl.renderbufferStorageMultisample === "function") {
                        const origMs = gl.renderbufferStorageMultisample;
                        gl.renderbufferStorageMultisample = function () {
                            if (ecoWebGl && arguments.length >= 2 && Number(arguments[1]) > 0) {
                                const args = Array.prototype.slice.call(arguments);
                                args[1] = 0;
                                return origMs.apply(this, args);
                            }
                            return origMs.apply(this, arguments);
                        };
                    }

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
    // 2. VSync-aligned requestAnimationFrame Pacing + Tray Fallback Watchdog
    // -------------------------------------------------------------------------
    const nativeRAF = window.requestAnimationFrame.bind(window);
    const nativeCancelRAF = window.cancelAnimationFrame.bind(window);
    const pendingCallbacks = new Map();
    let nextHandle = 1;
    let targetFps = typeof window.__idlenavInitialFps === "number" ? window.__idlenavInitialFps : 10;
    let lastPacedFlush = 0;
    let masterNativeRafId = 0;
    let watchdogTimerId = 0;
    let lastMasterRafTs = performance.now();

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
            try {
                entry.callback(timestamp);
            } catch (_) {}
        }

        if (staticIntervalMs > 0) {
            allowWebGlDraw = false;
        }
    }

    function onPacedTick(timestamp, fromWatchdog) {
        if (pendingCallbacks.size === 0) {
            return;
        }
        if (targetFps <= 0) {
            lastPacedFlush = timestamp;
            flushPending(timestamp);
            return;
        }
        const minInterval = Math.max(16, 1000 / targetFps);
        if (lastPacedFlush === 0 || timestamp - lastPacedFlush >= minInterval - 2) {
            lastPacedFlush = timestamp;
            flushPending(timestamp);
        } else if (!fromWatchdog) {
            ensureMasterPump();
        }
    }

    function ensureMasterPump() {
        if (pendingCallbacks.size === 0) {
            return;
        }
        if (!masterNativeRafId) {
            masterNativeRafId = nativeRAF((timestamp) => {
                masterNativeRafId = 0;
                lastMasterRafTs = performance.now();
                onPacedTick(timestamp, false);
            });
        }
        if (!watchdogTimerId) {
            watchdogTimerId = setInterval(() => {
                if (pendingCallbacks.size === 0) {
                    clearInterval(watchdogTimerId);
                    watchdogTimerId = 0;
                    return;
                }
                const now = performance.now();
                const minInterval = targetFps > 0 ? Math.max(16, 1000 / targetFps) : 16;
                const staleMs = Math.max(350, minInterval * 2.5);
                if (now - lastMasterRafTs > staleMs) {
                    onPacedTick(now, true);
                }
            }, 250);
        }
    }

    window.__idlenavSetTargetFps = function (fps) {
        const parsed = Number(fps);
        const nextFps = Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed) : 0;
        if (nextFps === targetFps) {
            return;
        }
        targetFps = nextFps;
        if (pendingCallbacks.size > 0) {
            ensureMasterPump();
        }
    };

    window.requestAnimationFrame = function (callback) {
        if (typeof callback !== "function") {
            return nativeRAF(callback);
        }
        const handle = nextHandle++;
        pendingCallbacks.set(handle, { callback });
        ensureMasterPump();
        return handle;
    };

    window.cancelAnimationFrame = function (handle) {
        pendingCallbacks.delete(handle);
        if (pendingCallbacks.size === 0) {
            if (masterNativeRafId) {
                nativeCancelRAF(masterNativeRafId);
                masterNativeRafId = 0;
            }
            if (watchdogTimerId) {
                clearInterval(watchdogTimerId);
                watchdogTimerId = 0;
            }
        }
    };
})();
