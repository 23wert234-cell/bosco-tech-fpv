"use strict";
// The browser half of src/platform.rs and src/capture_web.rs, and the page
// around the game. build.sh joins gl.js, audio.js and this file into one
// classic script, in that order: a function defined again here replaces the
// one in gl.js.

const $ = id => document.getElementById(id);
const page = new URLSearchParams(location.search);
const DEBUG = page.has("debug");

// ---- loading screen ----

function fail(title, text) {
    $("load").hidden = false;
    $("load").classList.add("failed");
    $("status").textContent = title;
    $("detail").textContent = text;
    $("bar").hidden = true;
    $("retry").hidden = false;
}
let game_dead = false;
function crashed(title, e) {
    if (game_dead) return;
    game_dead = true;
    console.error(e);
    fail(title, String((e && e.message) || e));
}
$("retry").onclick = () => location.reload();

// ---- files ----
// assets.json: {boot: address, files: {path: [address, size]}}. The boot pack
// holds everything needed up to the menu; other files come with their world.

const files = new Map(); // path -> Uint8Array
const fetching = new Map(); // path -> progress 0..1
let assets = { files: {} };
let result = new Uint8Array(0); // bytes waiting for plat_take

const heap = (p, n) => new Uint8Array(wasm_memory.buffer, p, n);
const text = (p, n) => new TextDecoder().decode(heap(p, n));
function give(bytes) {
    if (bytes == null) return -1;
    result = typeof bytes === "string" ? new TextEncoder().encode(bytes) : bytes;
    return result.length;
}

/** Download with progress; `size` is the length after decompression. */
async function download(url, size, progress) {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    const out = new Uint8Array(size), from = r.body.getReader();
    let at = 0;
    for (; ;) {
        const { done, value } = await from.read();
        if (done) break;
        out.set(value, at);
        at += value.length;
        progress(at / size);
    }
    if (at !== size) throw new Error(`${url}: incomplete download`);
    return out;
}

function get_file(path) {
    const f = files.get(path);
    if (f || !assets.files[path]) return f;
    // The game asked for a file nobody fetched before. Blocks the page, so
    // it should not happen; fetch_world() is where such files belong.
    console.info("late file:", path);
    const x = new XMLHttpRequest();
    x.open("GET", assets.files[path][0], false);
    x.overrideMimeType("text/plain; charset=x-user-defined");
    try { x.send(); } catch (e) { return undefined; }
    if (x.status !== 200) return undefined;
    const got = Uint8Array.from(x.responseText, c => c.charCodeAt(0) & 255);
    files.set(path, got);
    return got;
}

// sounds are decoded by the browser: the game only passes on where they are
function sound_stub(path) {
    const f = path.endsWith(".wav") && assets.files[path];
    return f ? new TextEncoder().encode("@url " + f[0]) : undefined;
}

// ---- saved files ----

const SAVE = "bosco:";
let store = null; // localStorage, or a Map when the browser forbids it
try {
    localStorage.setItem(SAVE + "?", "");
    localStorage.removeItem(SAVE + "?");
    store = localStorage;
} catch (e) {
    const m = new Map();
    store = { getItem: k => m.get(k) ?? null, setItem: (k, v) => m.set(k, v), removeItem: k => m.delete(k), key: i => [...m.keys()][i], get length() { return m.size; } };
}

// ---- maps from outside ----

const MAX_MAP = 1.5e6; // like MAX_FILE in src/editor/pack.rs
const came = []; // name and bytes
/** The pointers of src/pointer.rs: none, an arrow, the same over a button.
 * Light with a dark edge, to be seen on grass, sky and panels. */
const POINTERS = ["none", ...[["#fff", "default"], ["#73ff99", "pointer"]].map(([c, or]) => `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="24" height="32" viewBox="0 0 24 32"><path d="M3 3v21.2l5-4.5 3.5 7.8 3.5-1.5-3.4-7.6 6.6-.4z" fill="${c}" stroke="#05080d" stroke-width="2.6" stroke-linejoin="round" paint-order="stroke"/></svg>`)}") 3 3, ${or}`)];
let picker = null;

async function take_file(f) {
    if (!f || came.length > 3) return;
    came.push([f.name.slice(0, 200), f.size > MAX_MAP ? new Uint8Array(0) : new Uint8Array(await f.arrayBuffer())]);
}
// before the handler of gl.js, which would copy a file of any size
window.addEventListener("dragover", e => e.preventDefault(), true);
window.addEventListener("drop", e => {
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.dataTransfer) take_file(e.dataTransfer.files[0]);
}, true);

// ---- controllers ----

let pads = [];
const PAD_AXES = 8;

const all_pads = () => navigator.getGamepads ? [...navigator.getGamepads()] : [];

// ---- WebSocket ----

const sockets = new Map();
let next_socket = 1;
const WS_BACKLOG = 1 << 20;

// ---- screenshots and video ----

const shot = { canvas: document.createElement("canvas") };
// One small canvas and its stream feed every running recorder.
let feed = null;
let rec = null;
// SAVE CLIP: a MediaRecorder cannot forget its beginning, so two run half
// a period apart and the older one always holds at least the last `secs`.
const replay = { secs: 0, runs: [] };
const rec_notes = [];
const MAX_VIDEO_H = 1080;

/** Copy the frame drawn so far; only valid inside the frame. */
function copy_frame(to, h) {
    const k = Math.min(1, h / canvas.height), even = v => Math.max(2, Math.round(v * k) & ~1);
    const [w, hh] = h === Infinity ? [canvas.width, canvas.height] : [even(canvas.width), even(canvas.height)];
    if (to.width !== w || to.height !== hh) { to.width = w; to.height = hh; }
    to.getContext("2d", { alpha: false }).drawImage(canvas, 0, 0, w, hh);
}

function save_blob(blob, name) {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

function open_feed() {
    if (feed) return feed;
    const mime = ["video/mp4;codecs=avc1.640028,mp4a.40.2", "video/webm;codecs=vp9,opus", "video/webm;codecs=vp8,opus", "video/webm", "video/mp4"]
        .find(t => window.MediaRecorder && MediaRecorder.isTypeSupported(t));
    const c = document.createElement("canvas");
    if (!mime || !c.captureStream) return null;
    copy_frame(c, MAX_VIDEO_H);
    const stream = c.captureStream(60);
    let ear = null;
    if (audio_context) {
        ear = audio_context.createMediaStreamDestination();
        audio_out.connect(ear);
        ear.stream.getAudioTracks().forEach(t => stream.addTrack(t));
    }
    return feed = { c, stream, ear, mime, from: [canvas.width, canvas.height] };
}

function close_feed() {
    if (!feed || rec || replay.runs.length) return;
    if (feed.ear) audio_out.disconnect(feed.ear);
    feed.stream.getTracks().forEach(t => t.stop());
    feed = null;
}

function feed_frame() {
    const { c, from } = feed, same = from[0] === canvas.width && from[1] === canvas.height;
    if (same) return copy_frame(c, MAX_VIDEO_H);
    // the window changed: the video keeps its size
    const k = Math.min(c.width / canvas.width, c.height / canvas.height), w = canvas.width * k, h = canvas.height * k;
    const g = c.getContext("2d");
    g.fillRect(0, 0, c.width, c.height);
    g.drawImage(canvas, (c.width - w) / 2, (c.height - h) / 2, w, h);
}

function start_run(bits) {
    const f = open_feed();
    if (!f) return null;
    let r;
    try {
        r = new MediaRecorder(f.stream, { mimeType: f.mime, videoBitsPerSecond: bits });
        const run = { r, parts: [], t0: performance.now(), mime: f.mime };
        r.ondataavailable = e => e.data.size && run.parts.push(e.data);
        r.onerror = e => rec_notes.push("RECORDING FAILED: " + (e.error ? e.error.name : ""));
        r.start(1000);
        return run;
    } catch (e) {
        close_feed();
        return null;
    }
}

/** Stop it; with a name, save what it holds. */
function end_run(run, name) {
    run.r.onstop = () => {
        close_feed();
        if (!name || !run.parts.length) return;
        const file = name + (run.mime.startsWith("video/mp4") ? ".mp4" : ".webm");
        save_blob(new Blob(run.parts, { type: run.mime }), file);
        rec_notes.push("SAVED TO DOWNLOADS: " + file);
    };
    if (run.r.state !== "inactive") run.r.stop();
    else run.r.onstop();
}

function end_replay() {
    replay.runs.splice(0).forEach(r => end_run(r));
}

function replay_frame() {
    const now = performance.now(), age = r => (now - r.t0) / 1000, { runs, secs } = replay;
    if (!secs) return;
    if (feed && !rec && (feed.from[0] !== canvas.width || feed.from[1] !== canvas.height)) {
        // start over at the new size
        end_replay();
        close_feed();
    }
    if (runs.length === 2 && age(runs[1]) >= secs) end_run(runs.shift());
    if (!runs.length || runs.length === 1 && age(runs[0]) >= secs) {
        const r = start_run(8e6);
        if (r) runs.push(r);
        else { replay.secs = 0; rec_notes.push("THIS BROWSER CANNOT RECORD VIDEO"); }
    }
}

// ---- functions the game imports ----

let next_frame_at = 0;
let was_hidden = false;
document.addEventListener("visibilitychange", () => { if (document.hidden) was_hidden = true; });

// A hidden page gets no animation frames and its own timers are slowed down.
// On a server the flight goes on, so a worker keeps the time then.
let goes_on = false, ticker = null;
function tick_hidden() {
    const on = goes_on && document.hidden;
    if (on && !ticker) {
        try { ticker = new Worker("@ticker@"); } catch (e) { return; }
        let last = 0;
        ticker.onmessage = () => {
            // (what has piled up behind a slow frame is not made up for)
            if (!document.hidden || game_dead || !wasm_exports || performance.now() - last < 8) return;
            one_frame(performance.now());
            last = performance.now();
        };
    }
    ticker?.postMessage(on ? 25 : 0);
}
document.addEventListener("visibilitychange", tick_hidden);

const run_loop = importObject.env.run_animation_loop;
const seconds = () => performance.now() / 1000;

Object.assign(importObject.env, {
    now: () => (performance.timeOrigin + performance.now()) / 1000,
    plat_log(p, n) { if (DEBUG) console.log(text(p, n)); },
    plat_now: seconds,
    plat_unix_time: () => Date.now() / 1000,
    plat_host: () => give(location.host),
    plat_https: () => location.protocol === "https:" ? 1 : 0,
    plat_random(p, n) { crypto.getRandomValues(heap(p, n)); },
    plat_sleep(s) { next_frame_at = performance.now() + s * 1000; },
    plat_take(dst) { heap(dst, result.length).set(result); result = new Uint8Array(0); },
    plat_env: (p, n) => give(page.get(text(p, n))),
    plat_read(p, n) {
        const path = text(p, n);
        return give(store.getItem(SAVE + path) ?? sound_stub(path) ?? get_file(path));
    },
    plat_store(p, n, data, len) {
        try {
            store.setItem(SAVE + text(p, n), text(data, len));
            return true;
        } catch (e) {
            return false;
        }
    },
    plat_list() {
        const all = [];
        for (let i = 0; i < store.length; i++) all.push(store.key(i));
        return give(all.filter(k => k.startsWith(SAVE)).map(k => k.slice(SAVE.length)).join("\n"));
    },
    plat_remove(p, n) { store.removeItem(SAVE + text(p, n)); },
    plat_save_file(p, n, data, len) { save_blob(new Blob([heap(data, len).slice()], { type: "application/octet-stream" }), text(p, n)); },
    /** The editor has buttons of its own at the top. */
    plat_building(on) { document.documentElement.classList.toggle("building", !!on); },
    plat_pointer(kind) {
        if (canvas.dataset.pointer === String(kind)) return;
        canvas.dataset.pointer = kind;
        canvas.style.cursor = POINTERS[kind];
    },
    plat_pick_file() {
        if (!picker) {
            picker = document.createElement("input");
            picker.type = "file";
            picker.accept = ".bosco";
            picker.onchange = () => { take_file(picker.files[0]); picker.value = ""; };
        }
        picker.click();
    },
    plat_file_name: () => give(came.length ? came[0][0] : null),
    plat_file_came: () => give((came.shift() || [])[1]),
    plat_fetch(p, n) {
        const path = text(p, n), f = assets.files[path];
        if (!f || files.has(path)) return 1;
        if (!fetching.has(path)) {
            fetching.set(path, 0);
            // a line that is gone for a minute is no reason to do without
            const get = left => download(f[0], f[1], k => fetching.set(path, Math.min(k, 0.99)))
                .then(b => files.set(path, b))
                .catch(e => {
                    console.warn(e);
                    if (left) setTimeout(get, 1500, left - 1); else fetching.set(path, 1);
                });
            get(40);
        }
        return fetching.get(path);
    },
    plat_ready() {
        $("load").hidden = true;
        $("tools").hidden = false;
        game_up();
        canvas.focus();
        document.documentElement.dataset.game = "ready";
        show_layers();
    },
    plat_goes_on(on) { if (goes_on !== !!on) { goes_on = !!on; tick_hidden(); } },
    plat_was_hidden() { const h = was_hidden; was_hidden = false; return h; },
    plat_slow_gpu() {
        const e = gl.getExtension("WEBGL_debug_renderer_info");
        const name = String(gl.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
        return /swiftshader|llvmpipe|software|basic render|mali|adreno|powervr/i.test(name) || matchMedia("(pointer: coarse)").matches;
    },
    plat_pad(i, axes, buttons) {
        if (i === 0) pads = all_pads();
        const g = pads[i];
        if (!g || !g.connected) return -1;
        const n = Math.min(g.axes.length, PAD_AXES);
        getArray(axes, Float32Array, PAD_AXES).set(g.axes.slice(0, n));
        let b = 0;
        g.buttons.slice(0, 32).forEach((x, k) => { if (x.pressed) b |= 1 << k; });
        getArray(buttons, Uint32Array, 1)[0] = b;
        return n;
    },
    plat_pad_name(i) {
        const g = all_pads()[i];
        return give(g ? g.id.replace(/\s*\(.*$/, "").toUpperCase() || "CONTROLLER" : null);
    },

    /** "+" for the standard layout, then the whole name. */
    plat_pad_id(i) {
        const g = all_pads()[i];
        return give(g ? (g.mapping === "standard" ? "+" : "-") + g.id : null);
    },

    plat_ws_open(p, n) {
        const id = next_socket++, s = { ws: null, inbox: [] };
        sockets.set(id, s);
        try {
            const u = new URL(text(p, n), location.href);
            u.protocol = u.protocol.replace("http", "ws");
            // browsers block an insecure connection from a secure page
            if (location.protocol === "https:") u.protocol = "wss:";
            s.ws = new WebSocket(u);
            s.ws.binaryType = "arraybuffer";
            s.ws.onmessage = e => { if (typeof e.data !== "string") s.inbox.push([importObject.env.now(), new Uint8Array(e.data)]); };
        } catch (e) {
            console.warn("WebSocket:", e.message);
        }
        return id;
    },
    plat_ws_state(id) {
        const s = sockets.get(id);
        return s && s.ws ? s.ws.readyState : 3;
    },
    plat_ws_send(id, p, n) {
        const s = sockets.get(id);
        if (!s || !s.ws || s.ws.readyState !== 1 || s.ws.bufferedAmount > WS_BACKLOG) return false;
        s.ws.send(heap(p, n)); // copies
        return true;
    },
    plat_ws_poll(id, at) {
        const s = sockets.get(id), m = s && s.inbox.shift();
        if (!m) return -1;
        getArray(at, Float64Array, 1)[0] = m[0];
        return give(m[1]);
    },
    plat_ws_close(id) {
        const s = sockets.get(id);
        if (s && s.ws) { s.ws.onmessage = null; s.ws.close(); }
        sockets.delete(id);
    },

    plat_shot(p, n) {
        const name = text(p, n);
        copy_frame(shot.canvas, Infinity);
        shot.canvas.toBlob(b => b && save_blob(b, name), "image/png");
    },
    plat_rec_start: () => !!(rec = start_run(16e6)),
    plat_rec_frame() { replay_frame(); if (feed) feed_frame(); },
    plat_rec_stop(p, n) { const r = rec; rec = null; if (r) end_run(r, text(p, n)); },
    plat_replay_set(secs) { end_replay(); close_feed(); replay.secs = secs; },
    /** Seconds in the saved clip, 0 when there is none yet. */
    plat_replay_save(p, n) {
        const r = replay.runs.shift();
        if (!r) return 0;
        end_run(r, text(p, n));
        return Math.ceil((performance.now() - r.t0) / 1000);
    },
    plat_rec_note: () => give(rec_notes.shift()),

    // assets come from the boot pack instead of one request each
    fs_load_file(p, n) {
        const path = text(p, n), id = FS.unique_id++;
        FS.loaded_files[id] = sound_stub(path) || get_file(path) || undefined;
        if (!FS.loaded_files[id]) setTimeout(() => wasm_exports.file_loaded(id));
        return id;
    },
    fs_take_buffer(id, p) {
        heap(p, FS.loaded_files[id].length).set(FS.loaded_files[id]);
        delete FS.loaded_files[id];
    },
    // the real clipboard, not only the copy event
    sapp_set_clipboard(p, n) {
        clipboard = text(p, n);
        if (navigator.clipboard) navigator.clipboard.writeText(clipboard).catch(() => { });
    },
    sapp_set_fullscreen: on => toggle_fullscreen(on),
    sapp_is_fullscreen: () => !!document.fullscreenElement,
    run_animation_loop(blocking) {
        run_loop(blocking);
        // gl.js prevents no default for these: F11/F12 belong to the game
        // while it has the keyboard, and so do Ctrl/Alt combinations of keys
        // that fly the drone
        canvas.addEventListener("keydown", e => {
            if (/^F1[12]$|^Alt/.test(e.code) || (e.ctrlKey && /^Key[ASDEQF]$/.test(e.code))) e.preventDefault();
        });
        canvas.addEventListener("contextmenu", e => e.preventDefault());
        // a button let go outside the canvas
        window.addEventListener("mouseup", e => { if (e.target !== canvas) canvas.onmouseup(e); });
    },
});

// ---- WebGL ----

GL.recordError = () => { }; // gl.js calls it but never had it

function init_webgl() {
    // drawn like the native window: opaque, no multisampling
    gl = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: true, stencil: true, powerPreference: "high-performance" });
    if (!gl) throw new Error("WebGL2 is not available");
    for (const e of ["EXT_texture_filter_anisotropic", "EXT_color_buffer_float", "OES_texture_float_linear"]) gl.getExtension(e);
    canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); lost_context(); });
    fast_gl();
}

/** Everything on the graphics card is gone. Phones do this to pages in the
 * background; then nobody is flying, and the page may simply start again. */
function lost_context() {
    const again = () => location.reload();
    if (document.hidden) document.addEventListener("visibilitychange", again, { once: true });
    if (is_device()) crashed("The phone took back the graphics memory", "Reload to go on. Settings and records are saved.");
    else crashed("The graphics driver stopped", "WebGL context lost. Reload to continue.");
}

// One view on the wasm memory instead of a new one per call: these run
// thousands of times per frame.
let F32 = new Float32Array(0), I32, U8;
function views() {
    if (F32.buffer !== wasm_memory.buffer) {
        F32 = new Float32Array(wasm_memory.buffer);
        I32 = new Int32Array(wasm_memory.buffer);
        U8 = new Uint8Array(wasm_memory.buffer);
    }
}
function fast_gl() {
    const env = gl_calls, U = GL.uniforms;
    env.glUniform1fv = (l, n, p) => { views(); gl.uniform1fv(U[l], F32, p >> 2, n); };
    env.glUniform2fv = (l, n, p) => { views(); gl.uniform2fv(U[l], F32, p >> 2, 2 * n); };
    env.glUniform3fv = (l, n, p) => { views(); gl.uniform3fv(U[l], F32, p >> 2, 3 * n); };
    env.glUniform4fv = (l, n, p) => { views(); gl.uniform4fv(U[l], F32, p >> 2, 4 * n); };
    env.glUniformMatrix4fv = (l, n, t, p) => { views(); gl.uniformMatrix4fv(U[l], !!t, F32, p >> 2, 16 * n); };
    env.glBufferData = (target, size, p, usage) => {
        views();
        if (p) gl.bufferData(target, U8, usage, p, size); else gl.bufferData(target, size, usage);
    };
    env.glBufferSubData = (target, at, size, p) => { views(); if (size) gl.bufferSubData(target, at, U8, p, size); };
}

// the wasm imports are bound before the context exists, so go through this
const gl_calls = {};
for (const f of ["glUniform1fv", "glUniform2fv", "glUniform3fv", "glUniform4fv", "glUniformMatrix4fv", "glBufferData", "glBufferSubData"]) {
    importObject.env[f] = (a, b, c, d) => gl_calls[f](a, b, c, d);
}

Object.assign(importObject.env, {
    init_webgl,
    // no location (-1) is fine too: the compiler dropped an unused uniform
    glUniform1f(l, x) { gl.uniform1f(GL.uniforms[l], x); },
    glUniform1i(l, x) { gl.uniform1i(GL.uniforms[l], x); },
    glUniform4f(l, x, y, z, w) { gl.uniform4f(GL.uniforms[l], x, y, z, w); },
    glTexParameterf(target, name, v) { gl.texParameterf(target, name, v); },
    // like OpenGL: binding a deleted texture is no error (macroquad does it
    // once when its font atlas grows)
    glBindTexture(target, id) { gl.bindTexture(target, GL.textures[id] || null); },
    glDepthMask(on) { gl.depthMask(!!on); },
    glGetError: () => gl.getError(),
    // Empty depth textures: WebGL2 wants a sized format, and gets the 24 bits
    // desktop drivers pick for the unsized one.
    glTexImage2D(target, level, inner, w, h, border, format, type, p) {
        if (inner === gl.DEPTH_COMPONENT) {
            [inner, type] = [gl.DEPTH_COMPONENT24, gl.UNSIGNED_INT];
        }
        views();
        if (p) gl.texImage2D(target, level, inner, w, h, border, format, type, U8, p);
        else gl.texImage2D(target, level, inner, w, h, border, format, type, null);
    },
    glTexSubImage2D(target, level, x, y, w, h, format, type, p) {
        views();
        gl.texSubImage2D(target, level, x, y, w, h, format, type, U8, p);
    },
});

// ---- window ----

// The menus are laid out in pixels and need about this much room; a smaller
// window or phone shows them shrunk instead of cut off.
const MIN_W = 1120, MIN_H = 630;

/** Canvas pixels per CSS pixel: sharp on high-DPI screens, but no more than
 * 2x, phones claim up to 4; there it can be set. */
function pixel_ratio() {
    return sharpness(window.devicePixelRatio, is_device() ? touch_opts.sharp : 2);
}

/** Canvas pixels per unit of the game's screen_width(). */
function dpi_scale() {
    return Math.min(pixel_ratio(), canvas.width / MIN_W, canvas.height / MIN_H);
}

function mouse_relative_position(x, y) {
    const r = canvas.getBoundingClientRect(), k = pixel_ratio();
    return { x: (x - r.left) * k, y: (y - r.top) * k };
}

function resize(c, on_resize) {
    const k = pixel_ratio(), w = Math.max(1, Math.round(c.clientWidth * k)), h = Math.max(1, Math.round(c.clientHeight * k));
    if (c.width === w && c.height === h) return;
    c.width = w;
    c.height = h;
    if (on_resize) on_resize(w, h);
}

function animation(now) {
    if (game_dead) return;
    window.requestAnimationFrame(animation);
    // the FPS CAP option; half a frame of slack so 60 does not become 30
    if (now + 2 < next_frame_at) return;
    one_frame(now);
}

function one_frame(now) {
    try {
        const t = performance.now();
        if (touch_on()) before_frame();
        wasm_exports.frame();
        if (DEBUG) frame_stats(performance.now() - t, now);
    } catch (e) {
        crashed("The game stopped", e);
    }
}

// ?debug: CPU time per frame and time between frames, for web/test
const stats = window.game_stats = { cpu: [], gap: [], last: 0 };
function frame_stats(ms, now) {
    stats.cpu.push(ms);
    if (stats.last) stats.gap.push(now - stats.last);
    stats.last = now;
    stats.memory = wasm_memory.buffer.byteLength;
    for (const a of [stats.cpu, stats.gap]) if (a.length > 600) a.shift();
}

function toggle_fullscreen(on) {
    const root = document.documentElement;
    if (!on) {
        if (document.fullscreenElement) document.exitFullscreen();
        return;
    }
    (root.requestFullscreen || root.webkitRequestFullscreen).call(root, { navigationUI: "hide" })?.catch?.(() => { });
}

document.addEventListener("fullscreenchange", () => {
    const on = !!document.fullscreenElement;
    // Chromium: ESC opens the game's menu, holding it leaves fullscreen
    if (on) lock_sideways();
    if (navigator.keyboard && navigator.keyboard.lock) on ? navigator.keyboard.lock().catch(() => { }) : navigator.keyboard.unlock();
    $("full").textContent = on ? "Exit fullscreen" : "Fullscreen";
    canvas.focus();
});
$("full").onclick = () => toggle_fullscreen(!document.fullscreenElement);
$("help").onclick = () => $("keys").showModal();
$("keys").addEventListener("close", () => canvas.focus());
window.addEventListener("focus", () => { if (!document.querySelector("dialog[open]")) canvas.focus(); });
canvas.addEventListener("pointerdown", () => canvas.focus());
// the page's own buttons take the keyboard: the canvas never hears a held key
// being let go then
canvas.addEventListener("blur", () => { if (!touch_on() && wasm_exports) wasm_exports.focus(false); });

// the buttons show only while the mouse moves near the top
let tools_timer = 0;
window.addEventListener("pointermove", e => {
    const near = e.clientY < 90 && e.pointerType !== "touch";
    $("tools").classList.toggle("on", near);
    clearTimeout(tools_timer);
    if (near) tools_timer = setTimeout(() => $("tools").classList.remove("on"), 2500);
});

// ---- start ----

let game_up;
const up = new Promise(r => game_up = r);
audio_may_load = () => up;

async function gunzip_pack(url, size, progress) {
    // unpacked here, not by HTTP: works the same on every static host
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    let at = 0;
    const count = new TransformStream({ transform(c, out) { at += c.length; progress(Math.min(1, at / size)); out.enqueue(c); } });
    return new Uint8Array(await new Response(r.body.pipeThrough(count).pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
}

/** u32 length of a JSON list [[path, size], ...], the list, the files. */
function unpack(b) {
    const n = new DataView(b.buffer).getUint32(0, true);
    let at = 4 + n;
    for (const [path, size] of JSON.parse(new TextDecoder().decode(b.subarray(4, at)))) {
        files.set(path, b.subarray(at, at + size));
        at += size;
    }
}

// the full aircraft: the one in use comes with the game, the others behind it
async function craft_file(path) {
    const f = assets.files[path];
    if (f && !files.has(path)) files.set(path, await download(f[0], f[1], () => { }));
}
function my_craft() {
    const [first, ...all] = assets.craft;
    try {
        return all[JSON.parse(store.getItem(SAVE + "options.json")).drone_class] || all[first];
    } catch (e) {
        return all[first];
    }
}
up.then(async () => {
    for (const path of assets.craft.slice(1)) await craft_file(path).catch(e => console.warn(e));
});

async function start() {
    if (!window.WebGL2RenderingContext || !document.createElement("canvas").getContext("webgl2")) {
        return fail("This browser cannot run the game", "WebGL2 is missing. Use a current Chrome, Edge, Firefox or Safari and make sure hardware acceleration is on.");
    }
    if (typeof WebAssembly !== "object" || typeof DecompressionStream !== "function") {
        return fail("This browser is too old", "Use a current Chrome, Edge, Firefox or Safari.");
    }
    try {
        assets = await (await fetch("assets.json", { cache: "no-cache" })).json();
        const part = [0, 0], total = assets.wasm[1] + assets.boot[1];
        const show = (i, k) => {
            part[i] = k * [assets.wasm[1], assets.boot[1]][i];
            const sum = part[0] + part[1];
            $("fill").style.width = `${100 * sum / total}%`;
            $("detail").textContent = `${(sum / 1e6).toFixed(1)} of ${(total / 1e6).toFixed(1)} MB`;
        };
        const code = (async () => {
            const r = await fetch(assets.wasm[0]);
            if (!r.ok) throw new Error(`${assets.wasm[0]}: HTTP ${r.status}`);
            // a second reader for the progress; the original response goes to
            // the compiler, so the browser can cache the compiled code
            const from = r.clone().body.getReader();
            (async () => {
                for (let at = 0; ;) {
                    const { done, value } = await from.read();
                    if (done) return show(0, 1);
                    at += value.length;
                    show(0, Math.min(1, at / assets.wasm[2]));
                }
            })().catch(() => { });
            return /wasm/.test(r.headers.get("content-type")) ? WebAssembly.compileStreaming(r) : WebAssembly.compile(await r.arrayBuffer());
        })();
        const pack = gunzip_pack(assets.boot[0], assets.boot[1], k => show(1, k)).then(unpack);
        // (without it the game asks for it itself)
        const craft = craft_file(my_craft()).catch(e => console.warn(e));
        const [module] = await Promise.all([code, pack, craft]);
        $("status").textContent = "Building the first world";
        $("detail").textContent = "";
        // let the page paint that before the game takes the thread
        await new Promise(r => setTimeout(r, 50));
        register_plugins(plugins);
        add_missing_functions_stabs(module);
        const game = await WebAssembly.instantiate(module, importObject);
        wasm_memory = game.exports.memory;
        wasm_exports = game.exports;
        if (wasm_exports.crate_version() !== version) throw new Error("gl.js and the game do not belong together");
        init_plugins(plugins);
        wasm_exports.main();
    } catch (e) {
        crashed("The game could not start", e);
    }
}
// (start() is at the end of touch.js)
