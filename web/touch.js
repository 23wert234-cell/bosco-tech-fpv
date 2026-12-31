// Phones and tablets: sticks and buttons on the glass, the menus as a page,
// controllers in the menus. The game's half is src/touch.rs: it sends what is
// on its screen (`plat_screen`) and gets taps back, most of them as the keys
// that do the same on a desktop. Comes after platform.js in the same script.

// ---- pure functions, tested by web/touch.test.js ----

/** What the two sticks do in the modes of radios. x is right, y is down. */
const STICK_MODES = {
    1: [["yaw", "pitch"], ["roll", "throttle"]],
    2: [["yaw", "throttle"], ["roll", "pitch"]],
    3: [["roll", "pitch"], ["yaw", "throttle"]],
    4: [["roll", "throttle"], ["yaw", "pitch"]],
};
/** Two sticks [[x, y], [x, y]] as the axes yaw, throttle, roll, pitch. */
function stick_axes(mode, sticks) {
    const v = {};
    STICK_MODES[mode].forEach((names, side) => names.forEach((n, i) => v[n] = sticks[side][i]));
    return [v.yaw, v.throttle, v.roll, v.pitch];
}
const throttle_side = mode => STICK_MODES[mode].findIndex(s => s[1] === "throttle");

/** Where a stick is when the finger has moved by dx, dy since it came down.
 * It moves with the finger instead of jumping to it. */
function stick_move(from, dx, dy, travel) {
    const k = v => Math.max(-1, Math.min(1, v));
    return [k(from[0] + dx / travel), k(from[1] + dy / travel)];
}

/** Side of a stick in CSS pixels for a page w x h. */
function stick_size(w, h, size) {
    const k = [.8, 1, 1.2][size] ?? 1;
    return Math.round(Math.min(h * .42, w * .3, 230) * k);
}

/** Canvas pixels per CSS pixel. */
const sharpness = (ratio, limit) => Math.min(ratio || 1, limit);

/** Is this a phone or tablet, or a browser that plays one? `force` is "1" or
 * "0" when somebody chose, w and h are the sides of the screen (not of the
 * window: a small window on a big screen is a desktop). Browsers that simulate
 * a phone also change the size of the screen, with or without touch. */
function phone_like({ force, coarse, agent, points, w, h }) {
    if (force) return force === "1";
    return coarse || /Mobi|Android|iPhone|iPad|iPod/.test(agent) || Math.min(w, h) <= (points ? 600 : 500);
}

/** Is this the name of an FPV radio? See src/pads.rs. */
// a line about the aircraft; its weight tag stands out
const info_look = t => t === "UNDER 250 g" ? "p.good" : t === "250 g OR MORE" ? "p.warn" : "p.dim";
// the tag stands beside the buttons, where it is seen without scrolling
const info_split = (info, tag) => info.filter(t => tag === null || (info_look(t) !== "p.dim") === tag);
const info_lines = (info, tag) => info_split(info, tag).map(t => h(info_look(t), null, t));
/** The rows of a page with the headings between them: [heading, null] or [row, its number]. */
const with_heads = rows => rows.flatMap((r, i) => r.head ? [[r.head, null], [r, i]] : [[r, i]]);
const page_font = percent => percent && percent !== 100 ? Math.round(Math.min(160, Math.max(70, percent)) * 1.6) / 10 + "px" : "";
const is_radio = id => /radiomaster|jumper|edgetx|opentx|expresslrs|elrs|frsky|taranis|horus|flysky|betafpv|literadio|iflight|commando|tbs|tango|mambo|tx1[256]|boxer|zorro|t-lite|t-pro/i.test(id);

/** What a controller wants in a menu: a set of up, down, left, right, ok,
 * back, prev, next. */
function menu_keys(g) {
    const b = i => !!(g.buttons[i] && g.buttons[i].pressed), a = i => g.axes[i] || 0, out = new Set();
    if (g.mapping !== "standard" && is_radio(g.id)) {
        // its buttons may be switches that stay on: only the sticks count
        if (a(1) > .6) out.add("up");
        if (a(1) < -.6) out.add("down");
        if (a(0) > .6) out.add("right");
        if (a(0) < -.6) out.add("left");
        if (!/expresslrs/i.test(g.id)) {
            if (a(3) > .8) out.add("ok");
            if (a(3) < -.8) out.add("back");
        }
        return out;
    }
    const keys = ["ok", "back", , , "prev", "next", , , , "menu", , , "up", "down", "left", "right"];
    keys.forEach((k, i) => b(i) && out.add(k));
    if (a(1) < -.6) out.add("up");
    if (a(1) > .6) out.add("down");
    if (a(0) < -.6) out.add("left");
    if (a(0) > .6) out.add("right");
    return out;
}

// ---- what is in use ----

const TOUCH_SAVE = "bosco-touch";
const touch_opts = { size: 1, opacity: 1, mode: 2, sharp: 2, phone: "" };
try { Object.assign(touch_opts, JSON.parse(localStorage.getItem(TOUCH_SAVE) || "{}")); } catch (e) { /* the defaults do */ }
if (!STICK_MODES[touch_opts.mode]) touch_opts.mode = 2;

const coarse = matchMedia("(pointer: coarse)");
// ?phone=1 and ?phone=0 count for this tab, before PHONE CONTROLS in OPTIONS
const TAB_PHONE = "bosco-phone";
let tab_phone = "";
try {
    if (page.has("phone")) sessionStorage.setItem(TAB_PHONE, page.get("phone"));
    tab_phone = sessionStorage.getItem(TAB_PHONE);
} catch (e) { tab_phone = page.get("phone"); }
const forced = () => [tab_phone, touch_opts.phone].find(v => v === "1" || v === "0") || "";
const phone_now = () => phone_like({ force: forced(), coarse: coarse.matches, agent: navigator.userAgent, points: navigator.maxTouchPoints, w: window.screen.width, h: window.screen.height });
let phone = phone_now();
const is_device = () => phone;
/** "touch", "pad" or "keys": who was used last. */
let using = phone ? "touch" : "keys";
/** The last thing pressed was a key: show the chosen row of a menu. */
let keyed = false;
/** The page draws the menus. */
const touch_on = () => phone || using === "touch";
const show_kind = () => { const c = document.documentElement.classList; c.toggle("as_phone", phone); c.toggle("as_desk", !phone); };
show_kind();
/** Browsers can become a phone and back while the game runs. */
function check_phone() {
    const now = phone_now();
    if (now === phone) return;
    phone = now;
    show_kind();
    release_all();
    if (using !== "pad") using = phone ? "touch" : "keys";
    resized();
    if (!open_dialog()) canvas.focus();
}
let screen_text = "", scr = { s: "" };
const APPLE = /iPhone|iPad|iPod/.test(navigator.userAgent) || navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1;
const installed = () => navigator.standalone || matchMedia("(display-mode: standalone), (display-mode: fullscreen)").matches;

function use(what) {
    if (using === what) return;
    using = what;
    if (what !== "touch") release_all();
    show_layers();
}
window.addEventListener("pointerdown", e => {
    keyed = false;
    if (e.pointerType === "mouse" && !phone) use("keys");
    // with a controller in the hands a tap on a button of a menu is only that
    else if (forced() !== "0" && (using !== "pad" || scr.s === "fly")) use("touch");
}, true);
window.addEventListener("pointermove", e => { if (e.pointerType === "mouse" && !is_device() && using === "touch") use("keys"); }, true);
window.addEventListener("keydown", e => {
    if (!e.isTrusted || e.target instanceof HTMLInputElement || using !== "touch" || !e.code || /^(Audio|Browser|Meta|OS)/.test(e.code) || e.ctrlKey || e.metaKey) return;
    keyed = true;
    // a tablet with a keyboard loses the sticks until the next touch. Keys and
    // sticks work together while one is held, and where a mouse plays the finger
    if (sticks.some(s => s.id !== null) || phone && !coarse.matches || forced() === "1") return;
    use("keys");
}, true);

// ---- taps on their way to the game ----

// One per frame, together with its key, so that none is lost in a slow one.
const taps = [];
let now_act = "", held_key = null;
const tap = (act, key) => taps.push([act, key]);
// The game cannot take a key while it draws, when it tells its page: those wait
// for the next frame.
let drawing = false;
const late = [];
function key_event(type, code) {
    if (drawing) late.push([type, code]);
    else canvas.dispatchEvent(new KeyboardEvent(type, { code, key: code, bubbles: false }));
}
const keys_down = new Set();
function hold(code, on) {
    if (on === keys_down.has(code)) return;
    on ? keys_down.add(code) : keys_down.delete(code);
    key_event(on ? "keydown" : "keyup", code);
}
function before_frame() {
    late.splice(0).forEach(k => key_event(...k));
    if (held_key) { key_event("keyup", held_key); held_key = null; }
    pad_frame();
    if (scr.s === "photo") photo_keys();
    const t = taps.shift();
    if (!t) return;
    now_act = t[0] || "";
    if (t[1]) key_event("keydown", held_key = t[1]);
}

// ---- elements ----

/** h("button.big", {onclick}, "text", child, ...) */
function h(what, props, ...kids) {
    const [tag, ...cls] = what.split("."), e = document.createElement(tag);
    if (cls.length) e.className = cls.join(" ");
    for (const [k, v] of Object.entries(props || {})) if (k in e) e[k] = v; else e.setAttribute(k, v);
    e.append(...kids.flat().filter(k => k != null && k !== false));
    return e;
}
const btn = (text, on, cls = "") => h("button" + cls, { type: "button", onclick: on }, text);
const key_btn = (text, key, cls) => btn(text, () => tap("", key), cls);

// ---- sticks ----

const box = $("touch");
const sticks = [...box.querySelectorAll(".stick")].map((el, side) => {
    const knob = el.querySelector("i"), s = { el, id: null, at: [0, side ? 0 : 1], raw: [0, 0] };
    let from, start;
    const throttle = () => side === throttle_side(touch_opts.mode);
    s.put = () => { knob.style.transform = `translate(${s.at[0] * 100}%, ${s.at[1] * 100}%)`; };
    s.let_go = () => {
        s.id = null;
        s.raw = [0, 0];
        // like on a radio the throttle stays where the thumb left it
        s.at = [0, throttle() ? s.at[1] : 0];
        el.classList.remove("held");
        s.put();
    };
    /** The throttle moved by something else, down is positive. */
    s.nudge = d => {
        const y = Math.max(-1, Math.min(1, s.at[1] + d));
        if (from) from[1] += y - s.at[1];
        s.at[1] = y;
        s.put();
    };
    s.rest = () => { if (s.id === null) { s.at = [0, throttle() ? 1 : 0]; s.put(); } };
    el.onpointerdown = e => {
        if (s.id !== null || e.button > 0) return;
        e.preventDefault();
        s.id = e.pointerId;
        el.setPointerCapture(s.id);
        from = [0, throttle() ? s.at[1] : 0];
        start = [e.clientX, e.clientY];
        el.classList.add("held");
    };
    el.onpointermove = e => {
        if (e.pointerId !== s.id) return;
        // a mouse let go outside of the window
        if (e.pointerType === "mouse" && !e.buttons) return s.let_go();
        // the knob is a third of the field, so it follows the finger exactly
        const travel = el.offsetWidth / 3, d = [e.clientX - start[0], e.clientY - start[1]];
        s.at = stick_move(from, ...d, travel);
        s.raw = stick_move([0, 0], ...d, travel);
        s.put();
    };
    el.onpointerup = el.onpointercancel = el.onlostpointercapture = e => { if (e.pointerId === s.id) s.let_go(); };
    s.put();
    return s;
});
const rest_sticks = () => sticks.forEach(s => s.rest());
// a mouse on the sticks must not take the keyboard from the game
for (const id of ["touch", "more"]) $(id).addEventListener("mousedown", e => e.preventDefault());
let fire_id = null;
function release_all() {
    sticks.forEach(s => s.let_go());
    fire_id = null;
    [...keys_down].forEach(k => hold(k, false));
}
const PHOTO_KEYS = [["KeyA", "KeyD", "KeyW", "KeyS"], ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]];
function photo_keys() {
    sticks.forEach((s, i) => [[0, -1], [0, 1], [1, -1], [1, 1]].forEach(([a, d], k) => hold(PHOTO_KEYS[i][k], s.raw[a] * d > .35)));
}

const fire = $("fire");
fire.onpointerdown = e => {
    e.preventDefault();
    fire_id = e.pointerId;
    fire.setPointerCapture(fire_id);
    fire.classList.add("held");
    if (scr.boom) tap("do boom");
};
fire.onpointerup = fire.onpointercancel = fire.onlostpointercapture = e => { if (e.pointerId === fire_id) { fire_id = null; fire.classList.remove("held"); } };

// ---- flight buttons ----

let more_open = false;
function flight_buttons() {
    const f = scr;
    // pressed at once, not after the finger has left: they are used in flight
    const b = (text, act, key, cls = "") => {
        const e = h("button" + cls, { type: "button" }, text);
        e.onpointerdown = ev => { ev.preventDefault(); typeof act === "function" ? act() : tap(act, key); };
        return e;
    };
    const mp = f.mp, list = () => { more_open = false; hold("Tab", !keys_down.has("Tab")); };
    $("left_keys").replaceChildren(
        b("Pause", "", "Escape"),
        mp ? b("List", list) : b("Restart", "", "KeyR"),
        b("More", () => { more_open = !more_open; more(); }));
    $("right_keys").replaceChildren(...[
        f.fix && b("Repair", "", "KeyF", ".hot"),
        f.skip && b("Skip step", "", "KeyK", ".hot"),
        f.blast && b("Respawn", "", "Space", ".hot"),
        b("Camera", "", "KeyC"),
        b(f.acro ? "Acro" : "Angle", "", "KeyV"),
        b(f.armed ? "Disarm" : "Arm", "do arm", null, f.armed ? "" : ".hot"),
    ].filter(Boolean));
    fire.hidden = !(f.guns || f.boom || f.back);
    fire.textContent = f.boom ? "Blast" : f.guns ? "Fire" : "Start";
    more();
    show_votes($("votes"), !f.list && f.vote);
}
function more() {
    const m = $("more"), open = more_open && scr.s === "fly";
    m.hidden = !open;
    const key = JSON.stringify([open, scr.rth, scr.rec, scr.replay]);
    if (!open || m.dataset.key === key) { m.dataset.key = key; return; }
    m.dataset.key = key;
    const b = (text, key, cls) => btn(text, () => { more_open = false; tap("", key); more(); }, cls);
    m.replaceChildren(
        b(scr.rth ? "Stop flying home" : "Fly home", "KeyH"),
        b("Repair", "KeyF"),
        b("Photo mode", "F2"),
        b("Screenshot", "F12"),
        b(scr.rec ? "Stop video" : "Record video", "F9"),
        scr.replay ? b("Save clip", "F10") : "",
        btn("Touch sticks", () => { more_open = false; more(); touch_settings(); }));
}

// ---- menus ----

const ui = $("ui");
let page_key = "", scroll_of = {};
const picture = map => { const f = assets.files[`assets/previews/${map}.jpg`]; return f ? f[0] : null; };
const map_img = (map, cls = "") => { const src = map && picture(map); return src ? h("img" + cls, { src, alt: "", draggable: false, loading: "lazy" }) : h("span.nopic" + cls, null, "No picture yet"); };

/** The maps to vote for in `e`. The buttons stay while the numbers change: one
 * that is replaced under a finger loses the tap. */
function show_votes(e, v) {
    const maps = v ? v.maps : [], key = JSON.stringify(maps.map(m => [m.map, m.t]));
    if (e.dataset.key !== key) {
        e.dataset.key = key;
        e.replaceChildren(...maps.map((m, i) => {
            const b = btn(null, () => tap("", "Digit" + (i + 1)), ".vote");
            b.append(map_img(m.map), h("b", null, m.t), h("small"));
            return b;
        }));
    }
    maps.forEach((m, i) => {
        const b = e.children[i], t = v.needed ? `${m.n} of ${v.needed} votes` : `${m.n} votes`;
        b.classList.toggle("mine", !!m.mine);
        if (b.lastChild.textContent !== t) b.lastChild.textContent = t;
    });
}

/** A row of the list: opens, starts, turns a value or takes a text. */
function menu_row(r, i) {
    const value = h("span.v", null, r.v || "");
    // (.t is the name alone: it may change while the row stays)
    const name = () => r.help ? h("span.what", null, h("span.t", null, r.t), h("small", null, r.help)) : h("span.t", null, r.t);
    const press = () => r.k === "text" ? ask_text(r, i) : tap("row " + i, "Enter");
    let e;
    if (r.k === "set") {
        const turn = key => () => tap("row " + i, key);
        e = h("div.row.set", { role: "group" },
            scr.sub === 5 ? btn(r.t, () => tap("row " + i), ".t") : name(),
            h("button.step.less", { type: "button", onclick: turn("ArrowLeft"), "aria-label": r.t + ": previous" }, "\u2212"), value,
            h("button.step.more", { type: "button", onclick: turn("ArrowRight"), "aria-label": r.t + ": next" }, "+"));
        e.tabIndex = -1;
    } else if (r.k === "map") {
        e = h("button.row.map", { type: "button", onclick: press }, map_img(r.map), h("span.t", null, r.t));
    } else {
        e = h("button.row", { type: "button", onclick: press }, name(), value);
    }
    return e;
}

/** The game's own texts are in capitals; what needs a finger is said here. */
const HINTS = {
    2: "FREESTYLE is free flight, everything else a race against the clock.",
    4: "Fly against one of your best runs.",
    5: "Tap a gate to choose it, \u2212 and + change its shape.",
    6: "For a keyboard. Tap a row, then press the new key.",
    13: "Tap a row, then press the button on your controller.",
};

const list_rows = list => [...list.querySelectorAll(".row")];
function draw_menu() {
    const m = scr, key = ["menu", m.id, m.rows.length, m.rows.map(r => r.k + (r.head || "")).join(), m.cap, !!m.mp, m.live, m.paused].join("|");
    const old = page_key === key && ui.querySelector(".rows");
    if (old) {
        m.rows.forEach((r, i) => {
            const e = list_rows(old)[i + old.dataset.extra * 1], v = e.querySelector(".v"), t = e.querySelector(".t");
            if (v && v.textContent !== (r.v || "")) v.textContent = r.v || "";
            if (t.textContent !== r.t) t.textContent = r.t;
        });
    } else {
        const was = ui.querySelector(".body");
        if (was && page_key.startsWith("menu|")) scroll_of[page_key.split("|")[1]] = was.scrollTop;
        page_key = key;
        const extra = m.sub === 9 ? [btn("TOUCH STICKS", touch_settings, ".row"), btn("BLUETOOTH CONTROLLER", pad_help, ".row")] : [];
        const rows = h("div.rows" + (m.sub === 1 ? ".maps" : ""), null, extra, with_heads(m.rows).map(([r, i]) => i === null ? h("h2.head", null, r) : menu_row(r, i)));
        rows.dataset.extra = extra.length;
        const back = m.sub > 0 ? btn("\u2039 Back", () => tap("", "Escape"), ".back")
            : m.live ? btn(m.paused ? "\u2039 Pause" : "\u2039 Flight", () => tap("", "Escape"), ".back") : h("b.brand", null, "BOSCO ", h("span", null, "TECH"), " FPV");
        const tools = h("div.tools", null, can_fullscreen() && btn(document.fullscreenElement ? "Exit fullscreen" : "Fullscreen", go_fullscreen, ".fs"), btn("Help", show_help));
        const news = m.news && h("div.news", null, h("p.dim", null, "This version: " + m.own),
            m.news.length ? m.news.map(([d, t]) => h("p", null, h("small", null, d), t)) : h("p", null, "This build was made without its list of changes. It is on github.com/23wert234-cell/bosco-tech-fpv"));
        ui.replaceChildren(
            h("header", null, back, m.tabs ? "" : h("h1", null, m.title), tools),
            m.tabs ? h("nav", { role: "tablist" }, m.tabs.map((t, i) => {
                const e = btn(t, () => tap("tab " + i));
                e.setAttribute("role", "tab");
                e.setAttribute("aria-selected", i === m.tab);
                return e;
            })) : "",
            h("div.body", null, h("div.list", null, HINTS[m.sub] && h("p.dim", null, HINTS[m.sub]), news || rows,
                m.sub === 5 && h("div.bar", null, key_btn("Insert gate", "Enter"), key_btn("Delete gate", "Backspace"), btn("Target time", () => tap("", "KeyT"), ".target"), key_btn("Test fly", "KeyR", ".main"))),
            h("aside")));
        if (m.cap) ui.append(h("div.over", null, h("div.card", null,
            h("h2", null, m.cap === "pad" ? "Press the button on your controller" : "Press the new key"),
            h("div.bar", null, m.cap === "pad" && key_btn("No button", "Backspace"), key_btn("Cancel", "Escape")))));
        ui.querySelector(".body").scrollTop = scroll_of[m.id] || 0;
        const tab = ui.querySelector('[aria-selected="true"]');
        if (tab) tab.scrollIntoView({ block: "nearest", inline: "center" });
        ui.dataset.side = "";
    }
    if (m.sub === 5) ui.querySelector(".target").textContent = "Target: " + (m.target ? m.target + " s" : "off");
    const list = ui.querySelector(".rows");
    if (list) list_rows(list).forEach((e, i) => {
        const sel = (m.sub === 5 || keyed) && i - list.dataset.extra === m.sel;
        if (sel && keyed && !e.classList.contains("sel")) e.scrollIntoView({ block: "nearest" });
        e.classList.toggle("sel", sel);
    });
    // beside the list, or over it on an upright phone
    const side = JSON.stringify([m.hole, m.info, m.spin, m.map, m.mp]);
    if (ui.dataset.side !== side) {
        ui.dataset.side = side;
        const aside = ui.querySelector("aside"), hole = aside.querySelector(".hole");
        const parts = [];
        if (m.hole) {
            // the same element as before: a finger may be on it
            const e = hole || forward_mouse(h("div.hole"));
            e.style.aspectRatio = m.hole;
            parts.push(e);
            if (m.info) parts.push(h("div.bar", null, m.sub === 16 + 1 && key_btn("Hear the gun", "KeyG"), key_btn(m.spin ? "Stop props" : "Spin props", "KeyP"), key_btn("Reset view", "KeyR"), ...info_lines(m.info, true)));
        }
        if (m.map) parts.push(map_img(m.map, ".big"));
        if (m.info) parts.push(...info_lines(m.info, !m.hole && null));
        if (m.mp) parts.push(server_card(m.mp));
        if (hole && m.hole) { [...aside.children].forEach(c => c !== hole && c.remove()); aside.append(...parts.slice(1)); }
        else aside.replaceChildren(...parts);
        aside.hidden = !parts.length;
    }
}
const server_card = s => h("div.card.server", null, h("h2", null, s.title), s.host && h("p.dim", null, s.host), h("p" + (s.ok ? ".good" : ".warn"), null, s.state),
    h("table", null, s.rows.map(r => h("tr", null, r.filter((c, i) => i === 0 || c).map(c => h("td", null, c))))));

/** Fingers on `e` as a mouse for the game. */
function forward_mouse(e) {
    const send = (type, ev) => canvas.dispatchEvent(new MouseEvent(type, { clientX: ev.clientX, clientY: ev.clientY, button: 0 }));
    e.onpointerdown = ev => { if (!ev.isPrimary) return; ev.preventDefault(); e.setPointerCapture(ev.pointerId); send("mousemove", ev); send("mousedown", ev); };
    e.onpointermove = ev => ev.isPrimary && send("mousemove", ev);
    e.onpointerup = e.onpointercancel = ev => ev.isPrimary && send("mouseup", ev);
    return e;
}

/** A text for a row. The input gets the focus while the tap is still being
 * handled: iPhones open the keyboard only then. */
function ask_text(r, i) {
    const d = $("ask"), input = $("ask_text");
    $("ask_title").textContent = r.t;
    input.maxLength = r.max;
    input.value = r.v || "";
    d.returnValue = "";
    d.showModal();
    input.focus();
    input.select();
    d.onclose = () => { if (d.returnValue === "ok") tap(`text ${i} ${input.value.trim()}`); };
}

const AXIS_STEPS = [["left stick", "up"], ["left stick", "to the right"], ["right stick", "up"], ["right stick", "to the right"]];
function draw_cal() {
    const c = scr, key = "cal" + c.phase + c.devices.length;
    if (page_key !== key) {
        page_key = key;
        const head = (title, ...rest) => h("div.sheet.cal", null, h("h1", null, title), ...rest);
        const cancel = btn("Cancel", () => tap("do cancel"));
        ui.replaceChildren(c.phase === 1 ? head("Calibrate a controller",
            c.devices.length ? h("div.rows", null, c.devices.map((d, i) => btn(d, () => tap("tab " + i), ".row.dev"))) : h("p.warn", null, "No controller found. Connect it and press one of its buttons."),
            h("div.bar", null, btn("Game controller", () => tap("row 0", "Enter"), ".main"), btn("FPV radio", () => tap("row 1", "Enter"), ".main"), cancel),
            btn("How to connect one by Bluetooth", pad_help)) :
            head(c.phase === 2 ? "Which stick is which?" : "Move both sticks into all corners", h("p.say"),
                h("div.pads", null, [0, 1].map(() => h("div.pad", null, h("i")))),
                c.phase === 3 && h("div.fulls", null, ["Pitch", "Roll", "Yaw", "Throttle"].map(n => h("label", null, n, h("progress", { max: 100 })))),
                h("div.bar", null, cancel, key_btn("\u2039 Back", "Backspace"), c.phase === 3 && key_btn("Limit", "KeyL", ".limit"), key_btn(c.phase === 2 ? "Skip" : "Save", "Enter", ".main"))));
    }
    if (c.phase === 1) return ui.querySelectorAll(".dev").forEach((e, i) => e.classList.toggle("sel", i === c.dev));
    const [stick, way] = AXIS_STEPS[c.step], hand = c.radio ? ["throttle", "yaw stick", "pitch stick", "roll stick"][c.step] : stick;
    ui.querySelector(".say").textContent = c.phase === 2 ? c.gone ? "The controller is gone. Connect it again, and it goes on from here." : c.stuck ? (c.radio ? "Nothing moves. On the radio, set the USB joystick of the model to Classic, then connect it again." : "Nothing moves. Go back and choose another controller.") : c.radio && c.step === 0 ? "Throttle all the way down first. Then push it up." : `Push the ${hand} ${way}, then let go.` : "All four bars should be full.";
    const [pitch, roll, yaw, thr] = c.at;
    ui.querySelectorAll(".pad i").forEach((e, i) => { const [x, y] = i ? [roll, pitch] : [yaw, thr]; e.style.transform = `translate(${x * 1.4}%, ${-y * 1.4}%)`; });
    ui.querySelectorAll("progress").forEach((e, i) => e.value = c.full[i]);
    const limit = ui.querySelector(".limit");
    if (limit) limit.textContent = c.limit ? "Throttle: upper half" : "Throttle: whole travel";
}

/** Screens with a few buttons over the picture. */
const SHEETS = {
    pause: p => {
        const votes = p.vote && h("div.votes");
        if (votes) show_votes(votes, p.vote);
        return h("div.sheet", null, h("h1", null, p.live ? "Pause" : "Paused"), p.live && h("p.goes_on", null, "THE GAME GOES ON"),
            key_btn("Resume", "Escape", ".main"), !p.mp && key_btn("Restart", "KeyR"), p.start && key_btn("Place to start", "KeyP"), key_btn("Options", "KeyO"),
            btn("Touch sticks", touch_settings), btn("Bluetooth controller", pad_help), key_btn(p.live ? "Leave" : "Quit to menu", "KeyQ"),
            votes && h("h2", null, p.vote.title || "Vote for the next map"), votes);
    },
    done: p => h("div.strip", null, p.go && key_btn(p.mp ? "Back to the servers" : "Fly again", "Enter", ".main"), p.ghost && key_btn("Watch the best run", "KeyS"), key_btn("Menu", "KeyQ")),
    spec: () => {
        const turn = (t, k) => { const e = h("button", { type: "button" }, t); e.onpointerdown = ev => { e.setPointerCapture(ev.pointerId); hold(k, true); }; e.onpointerup = e.onpointercancel = () => hold(k, false); return e; };
        return h("div.strip", null, turn("\u25c0", "ArrowLeft"), turn("\u25b6", "ArrowRight"), turn("\u25b2", "ArrowUp"), turn("\u25bc", "ArrowDown"), key_btn("Camera", "KeyC"), key_btn("Menu", "Escape"));
    },
    photo: () => {
        const move = (t, k) => { const e = h("button", { type: "button" }, t); e.onpointerdown = ev => { e.setPointerCapture(ev.pointerId); hold(k, true); }; e.onpointerup = e.onpointercancel = () => hold(k, false); return e; };
        return h("div.strip", null, key_btn("Take picture", "Enter", ".main"), move("Up", "KeyE"), move("Down", "KeyQ"), key_btn("Done", "Escape"));
    },
    osd: p => h("div", null, forward_mouse(h("div.drag")), h("div.sheet.osd", null, h("p", null, "Drag a display to its place."), h("div.bar", null, key_btn(`${p.on ? "Hide" : "Show"} ${p.name}`, "Space"), key_btn("Reset all", "KeyR"), key_btn("Done", "Escape", ".main")))),
};
function draw_sheet() {
    const list = scr.s === "fly" && scr.list, key = list ? "list" + JSON.stringify([list.solo, list.chat, !!scr.vote, scr.vote && scr.vote.title]) : JSON.stringify(scr, (k, v) => scr.s === "pause" && (k === "n" || k === "mine" || k === "needed") ? undefined : v);
    if (page_key === key) {
        if (scr.s === "pause" && scr.vote) show_votes(ui.querySelector(".votes"), scr.vote);
        // the pings change all the time
        if (list) {
            ui.querySelector(".server").replaceWith(server_card(list));
            if (scr.vote) show_votes(ui.querySelector(".votes"), scr.vote);
        }
        return;
    }
    const drag = page_key.includes('"osd"') && scr.s === "osd" && ui.querySelector(".osd");
    page_key = key;
    if (drag) return drag.replaceWith(SHEETS.osd(scr).querySelector(".osd")); // a finger may be dragging
    if (!list) return ui.replaceChildren(...(SHEETS[scr.s] ? [SHEETS[scr.s](scr)] : []));
    const close = () => hold("Tab", false), top = ui.querySelector(".sheet.wide")?.scrollTop, votes = h("div.votes");
    show_votes(votes, scr.vote);
    ui.replaceChildren(h("div.sheet.wide", null, server_card(scr.list),
        scr.vote && h("h2", null, scr.vote.title || "Vote for the next map"), scr.vote && votes,
        !scr.list.solo && h("h2", null, "Say"), !scr.list.solo && h("div.bar", null, scr.list.chat.map((t, i) => key_btn(t, "Digit" + (i + (scr.vote && scr.vote.title ? 6 : 4)) % 10))),
        btn("Close", close, ".main")));
    if (top) ui.querySelector(".sheet.wide").scrollTop = top;
}

// ---- what is on the screen ----

function show_layers() {
    const on = touch_on() && document.documentElement.dataset.game === "ready", s = on ? scr.s : "", fly = s === "fly";
    const glass = (fly || s === "photo") && using === "touch";
    document.documentElement.classList.toggle("touching", on);
    box.hidden = !(glass || s === "osd");
    box.dataset.s = s;
    // the editor is the game's own drawing: nothing may lie over it
    ui.hidden = !on || s === "edit" || fly && !scr.list;
    ui.dataset.s = s;
    // UI SIZE: everything here is in rem
    document.documentElement.style.fontSize = page_font(scr.size);
    if (!ui.hidden) s === "menu" ? draw_menu() : s === "cal" ? draw_cal() : draw_sheet();
    else page_key = "";
    if (fly) flight_buttons(); else { more_open = false; $("more").hidden = true; show_votes($("votes")); hold("Tab", false); }
    turn_hint();
    place_layers();
}
/** Sizes and places for the game's own drawing, in its units. */
const places = { free: [0, 0, 0], hole: null };
function place_layers() {
    const st = document.documentElement.style, w = innerWidth, hh = innerHeight;
    st.setProperty("--stick", stick_size(w, hh, touch_opts.size) + "px");
    st.setProperty("--see", [.55, .8, 1][touch_opts.opacity]);
    const k = pixel_ratio() / dpi_scale();
    if (!box.hidden) {
        const l = Math.max(sticks[0].el.getBoundingClientRect().right, fire.hidden ? 0 : fire.getBoundingClientRect().right);
        const r = sticks[1].el.getBoundingClientRect();
        places.free = [l * k, r.left * k, r.bottom * k];
    }
    hole_place();
}
function hole_place() {
    const e = !ui.hidden && ui.querySelector(".hole"), k = pixel_ratio() / dpi_scale();
    if (!e) { places.hole = null; return; }
    const r = e.getBoundingClientRect();
    places.hole = [r.left * k, r.top * k, r.width * k, r.height * k];
}

Object.assign(importObject.env, {
    plat_awake(on) { want_awake = !!on; stay_awake(); },
    plat_touch(out) {
        if (places.hole) hole_place(); // it scrolls
        getArray(out, Float32Array, 7).set([...places.free, ...(places.hole || [0, 0, 0, 0])]);
        const bits = [touch_on(), is_device(), !box.hidden && scr.s !== "photo" || scr.s === "pause" && using === "touch" && places.free[1] > 0, places.hole, fire_id !== null && scr.guns, using === "touch", fire_id !== null && scr.back];
        return bits.reduce((a, b, i) => b ? a | 1 << i : a, 0);
    },
    plat_act() { const a = now_act; now_act = ""; return a ? give(a) : -1; },
    plat_sticks(axes) { getArray(axes, Float32Array, 4).set(scr.s === "photo" ? [0, 1, 0, 0] : stick_axes(touch_opts.mode, sticks.map(s => s.at))); },
    plat_rest: rest_sticks,
    plat_throttle(v, set) {
        const s = sticks[throttle_side(touch_opts.mode)];
        s.nudge(set ? 1 - 2 * v - s.at[1] : -2 * v);
    },
    /** PHONE CONTROLS in OPTIONS: 0 auto, 1 on, 2 off. */
    plat_phone(turn) {
        const all = ["", "1", "0"];
        if (turn) {
            touch_opts.phone = all[(all.indexOf(forced()) + turn + 3) % 3];
            tab_phone = "";
            try { sessionStorage.removeItem(TAB_PHONE); } catch (e) { /* not there then */ }
            save_touch();
            setTimeout(check_phone); // after this frame
        }
        return all.indexOf(forced());
    },
    plat_screen(p, n) {
        const t = text(p, n);
        if (t === screen_text) return;
        screen_text = t;
        const old = scr;
        scr = JSON.parse(t);
        drawing = true;
        try { new_screen(old); } finally { drawing = false; }
    },
});
// the throttle before the stick moved the camera of the photo mode
let photo_throttle = null;
function new_screen(old) {
    // taps that were meant for another page
    if (old.s !== scr.s || old.id !== scr.id) taps.length = 0;
    if (old.s !== scr.s && scr.s !== "photo" && (scr.s !== "fly" || old.s === "photo")) release_all();
    const t = sticks[throttle_side(touch_opts.mode)];
    if (scr.s === "photo" && old.s !== "photo") photo_throttle = t.at[1];
    if (old.s === "photo" && scr.s !== "photo" && photo_throttle !== null) { t.nudge(photo_throttle - t.at[1]); photo_throttle = null; }
    show_layers();
    if (old.s !== scr.s || old.id !== scr.id) focus_first();
    // LEAVE goes to its row far down the page
    if (old.s === "pause" && scr.s === "menu" && scr.sel) ui.querySelectorAll(".row")[scr.sel]?.scrollIntoView({ block: "center" });
}

// ---- controllers in the menus ----

let pad_was = new Set(), pad_repeat = 0, pad_base = new Map();
const open_dialog = () => document.querySelector("dialog[open]");
function pad_items() {
    const root = open_dialog() || (!$("turn").hidden ? $("turn") : !$("more").hidden ? $("more") : ui.querySelector(".over") || ui);
    return [...root.querySelectorAll("button:not(.step), .row.set, input, select")].filter(e => e.offsetParent && !e.disabled);
}
function focus_first() {
    if (using !== "pad" || ui.hidden) return;
    const all = pad_items();
    (all.find(e => e.classList.contains("row")) || all.find(e => e.classList.contains("main")) || all[0])?.focus();
}
function pad_go(k) {
    const all = pad_items(), at = all.indexOf(document.activeElement), e = all[at];
    if (k === "up" || k === "down") {
        const n = all[at < 0 ? 0 : (at + (k === "up" ? all.length - 1 : 1)) % all.length];
        n?.focus();
        n?.scrollIntoView({ block: "nearest" });
    } else if (k === "left" || k === "right") {
        const step = e?.querySelector?.(k === "left" ? ".less" : ".more");
        if (step) step.click(); else pad_go(k === "left" ? "up" : "down");
    } else if (k === "ok") {
        (e?.classList.contains("set") ? e.querySelector(".more") : e)?.click();
    } else if (k === "back") {
        if (open_dialog()) open_dialog().close(); else if (scr.s === "menu" && (scr.sub || scr.live) || scr.s === "osd" || scr.s === "spec") tap("", "Escape"); else if (scr.s === "cal") tap("do cancel");
    } else if ((k === "prev" || k === "next") && scr.tabs) {
        const n = scr.tabs.length;
        tap("tab " + (scr.tab + (k === "prev" ? n - 1 : 1)) % n);
    } else if (k === "menu" && scr.s === "menu" && (scr.sub || scr.live)) {
        tap("", "Escape");
    }
}
/** Once per frame: has one been used, and what for? */
function pad_frame() {
    if (!is_device()) return;
    pads = all_pads();
    const there = pads.filter(g => g && g.connected);
    let used = false;
    for (const g of there) {
        const now = { axes: [...g.axes], n: g.buttons.filter(b => b.pressed).length }, base = pad_base.get(g.index);
        // compared with how it lay when it came or the glass took over
        if (!base || using === "pad") { pad_base.set(g.index, now); if (!base) pad_news(); continue; }
        if (now.n > base.n || now.axes.some((v, i) => Math.abs(v - base.axes[i]) > .3)) used = true;
        base.n = Math.min(base.n, now.n);
    }
    for (const i of [...pad_base.keys()]) if (!there.some(g => g.index === i)) { pad_base.delete(i); pad_news(); }
    if (used) { use("pad"); focus_first(); }
    if (!there.length && using === "pad") use("touch");
    const quiet = scr.s === "fly" && $("more").hidden && $("turn").hidden && !scr.list && !open_dialog() || scr.cap || scr.s === "cal" && scr.phase > 1 || scr.s === "photo";
    const all = new Set(there.flatMap(g => [...menu_keys(g)]));
    // the press that takes over from the glass chooses nothing yet, and a
    // button held from the flight into a menu is no press there
    if (quiet || used) { pad_was = all; return; }
    const keys = using === "pad" ? all : new Set();
    const t = performance.now();
    for (const k of keys) {
        const fresh = !pad_was.has(k), repeats = /up|down|left|right/.test(k) && t > pad_repeat;
        if (!fresh && !repeats) continue;
        pad_repeat = t + (fresh ? 450 : 130);
        pad_go(k);
    }
    pad_was = keys;
}

// ---- dialogs ----

const choice = (title, names, get, set) => h("fieldset", null, h("legend", null, title), names.map((n, i) => {
    const e = btn(n, () => { set(i); e.parentElement.querySelectorAll("button").forEach(b => b.setAttribute("aria-pressed", b === e)); });
    e.setAttribute("aria-pressed", get() === i);
    return e;
}));
function dialog(...kids) {
    const d = $("sheet");
    d.replaceChildren(...kids.flat().filter(Boolean), h("form", { method: "dialog" }, h("button.main", null, "Close")));
    if (!d.open) d.showModal();
    // not on the first button: its frame looks like the choice made
    if (using !== "pad") d.focus();
    d.scrollTop = 0;
}
function save_touch() {
    try { localStorage.setItem(TOUCH_SAVE, JSON.stringify(touch_opts)); } catch (e) { /* for this visit then */ }
}
function touch_settings() {
    const save = () => { save_touch(); sticks.forEach(s => { s.let_go(); s.rest(); }); place_layers(); };
    const opt = (title, key, names, values) => choice(title, names, () => values.indexOf(touch_opts[key]), i => { touch_opts[key] = values[i]; save(); if (key === "sharp") resize(canvas, wasm_exports.resize); say_mode(); });
    const what = h("p.dim");
    const say_mode = () => { const [l, r] = STICK_MODES[touch_opts.mode]; what.textContent = `Left stick: ${l[1]} and ${l[0]}. Right stick: ${r[1]} and ${r[0]}. The throttle stays where you leave it.`; };
    say_mode();
    dialog(h("h2", null, "Touch sticks"),
        opt("Stick mode", "mode", ["1", "2", "3", "4"], [1, 2, 3, 4]), what,
        opt("Size", "size", ["Small", "Medium", "Large"], [0, 1, 2]),
        opt("Visibility", "opacity", ["Faint", "Medium", "Strong"], [0, 1, 2]),
        opt("Sharpness of the picture", "sharp", ["Fast", "Medium", "Sharp", "Full"], [1, 1.5, 2, 4]),
        h("p.dim", null, "Lower it if the game stutters. More picture quality is in OPTIONS > PICTURE."));
}
const PAD_STATE = h("p.say");
function pad_news() {
    const names = all_pads().filter(g => g && g.connected).map(g => g.id.replace(/\s*\(.*$/, "") || "Controller");
    PAD_STATE.textContent = names.length ? "Connected: " + names.join(", ") : "No controller yet.";
    PAD_STATE.className = "say " + (names.length ? "good" : "warn");
}
function pad_help() {
    pad_news();
    dialog(h("h2", null, "Bluetooth controller"), PAD_STATE,
        h("ol", null, h("li", null, "Pair it in the Bluetooth settings of your phone or tablet."), h("li", null, "Come back to this page."), h("li", null, "Press any button on it. The sticks on the screen disappear, a touch brings them back.")),
        h("p", null, "Xbox, PlayStation and Switch Pro controllers work at once: A arms, B starts over, X changes between angle and acro, Y is the camera, Menu pauses."),
        h("p", null, "FPV radio: choose the Bluetooth joystick (gamepad) mode on the radio, then pair it. The page expects the channel order AETR. If a stick does the wrong thing, use OPTIONS > CONTROLS > RECALIBRATE; each controller keeps its own calibration."),
        !window.isSecureContext && h("p.warn", null, "This page came over plain http. If your controller does not show up, open the game over https. The screen also stays on in flight only over https."),
        !navigator.getGamepads && h("p.warn", null, "This browser passes no controllers on to pages."));
}
let install = null;
window.addEventListener("beforeinstallprompt", e => { e.preventDefault(); install = e; });
function show_help() {
    dialog(h("h2", null, "How to fly"),
        h("p", null, "Push the throttle stick up until the drone lifts off. The throttle stays where you leave it, the other stick springs back to the middle. Angle levels the drone by itself, Acro does not."),
        h("p", null, "MORE in flight has the way home, repair, photos and video. All settings are in OPTIONS."),
        h("div.bar", null, btn("Touch sticks", touch_settings), btn("Bluetooth controller", pad_help)),
        !installed() && h("h2", null, "Whole screen"),
        !installed() && (install ? btn("Add to the home screen", () => { install.prompt(); install = null; }, ".main") :
            h("p", null, APPLE ? "Tap Share, then Add to Home Screen: started from there the game has the whole screen." : "In the browser's menu choose Add to Home screen: started from there the game has the whole screen.")),
        h("p.dim", null, "Settings, records and ghosts stay in this browser."));
}

// ---- the phone itself ----

const can_fullscreen = () => !installed() && !!document.documentElement.requestFullscreen;
async function go_fullscreen() {
    if (document.fullscreenElement) return document.exitFullscreen();
    try {
        await document.documentElement.requestFullscreen({ navigationUI: "hide" });
        await lock_sideways();
    } catch (e) { /* it stays as it is */ }
}
/** Android only turns the page by itself while it is in fullscreen. */
async function lock_sideways() {
    if (is_device() && document.fullscreenElement && window.screen.orientation?.lock) await window.screen.orientation.lock("landscape").catch(() => { });
}
document.addEventListener("fullscreenchange", () => {
    const b = ui.querySelector(".fs");
    if (b) b.textContent = document.fullscreenElement ? "Exit fullscreen" : "Fullscreen";
});

let upright_ok = false, turn_paused = false;
/** Upright phone in flight: ask to turn it, and hold a flight that can wait. */
function turn_hint() {
    const upright = innerHeight > innerWidth && Math.min(innerWidth, innerHeight) < 600;
    if (!upright) upright_ok = false;
    const flying = scr.s === "fly" || turn_paused && scr.s === "pause";
    const want = touch_on() && using === "touch" && upright && flying && !upright_ok;
    if (want && scr.s === "fly" && scr.solo && !turn_paused) { turn_paused = true; tap("", "Escape"); }
    if (!want && turn_paused) { if (scr.s === "pause") tap("", "Escape"); turn_paused = false; }
    $("turn").hidden = !want;
}
$("turn_ok").onclick = () => { upright_ok = true; turn_hint(); };
$("turn_full").hidden = !can_fullscreen() || !window.screen.orientation?.lock;
$("turn_full").onclick = go_fullscreen;

// The game says when the screen has to stay on (src/awake.rs). The browser takes
// the lock away with a hidden page, or as it likes.
let awake = null, want_awake = false, asking = false;
async function stay_awake() {
    if (!want_awake) { awake?.release().catch(() => { }); awake = null; return; }
    if (awake || asking || document.hidden) return;
    asking = true;
    try {
        const lock = await navigator.wakeLock?.request("screen");
        awake = lock || null;
        lock?.addEventListener("release", () => { if (awake === lock) awake = null; });
    } catch (e) { /* low battery, or no https */ }
    asking = false;
    if (!want_awake) stay_awake();
}
document.addEventListener("visibilitychange", () => {
    if (document.hidden) { release_all(); return; }
    stay_awake();
});

// no zoom by pinching or tapping twice, no menu or selection by a long press
for (const e of ["gesturestart", "dblclick"]) document.addEventListener(e, ev => { if (touch_on()) ev.preventDefault(); }, { passive: false });
document.addEventListener("contextmenu", e => { if (touch_on() && !(e.target instanceof HTMLInputElement)) e.preventDefault(); });
// buttons of the page must not keep a keyboard from the game
document.addEventListener("click", e => { if (touch_on() && using !== "pad" && !open_dialog() && e.target.closest("#ui, #touch, #more, #turn")) canvas.focus({ preventScroll: true }); });

$("sheet").addEventListener("close", () => { if (using !== "pad") canvas.focus({ preventScroll: true }); });
$("ask").addEventListener("close", () => { if (using !== "pad") canvas.focus({ preventScroll: true }); });

coarse.addEventListener("change", check_phone);
window.addEventListener("resize", check_phone);
// a new user agent or number of touch points tells nobody
setInterval(check_phone, 1000);
function resized() {
    if (!wasm_exports) return;
    // the address bar comes and goes without a resize of the window
    resize(canvas, wasm_exports.resize);
    show_layers();
}
new ResizeObserver(() => { if (touch_on()) resized(); }).observe(canvas);
window.addEventListener("resize", () => { if (touch_on()) resized(); });

start();
