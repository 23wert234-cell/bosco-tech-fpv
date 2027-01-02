// The parts of touch.js that need no page: node --test web/
const test = require("node:test"), assert = require("node:assert"), fs = require("node:fs"), vm = require("node:vm");
const src = fs.readFileSync(__dirname + "/touch.js", "utf8").split("// ---- what is in use ----")[0];
const t = vm.runInNewContext(src + "; ({ stick_axes, throttle_side, stick_move, stick_size, sharpness, is_radio, page_font, info_look, info_split, menu_keys, phone_like, with_heads, STICK_MODES })");
const list = a => Array.from(a);

test("stick modes 1 to 4", () => {
    const s = [[.1, .2], [.3, .4]]; // left x y, right x y
    // yaw, throttle, roll, pitch
    assert.deepEqual(list(t.stick_axes(1, s)), [.1, .4, .3, .2]);
    assert.deepEqual(list(t.stick_axes(2, s)), [.1, .2, .3, .4]);
    assert.deepEqual(list(t.stick_axes(3, s)), [.3, .4, .1, .2]);
    assert.deepEqual(list(t.stick_axes(4, s)), [.3, .2, .1, .4]);
    assert.deepEqual([1, 2, 3, 4].map(t.throttle_side), [1, 0, 1, 0]);
});

test("a stick follows the finger from where it was and stops at the edge", () => {
    assert.deepEqual(list(t.stick_move([0, 1], 0, 0, 50)), [0, 1], "touching it moves nothing");
    assert.deepEqual(list(t.stick_move([0, 1], 25, -50, 50)), [.5, 0]);
    assert.deepEqual(list(t.stick_move([0, 0], 500, -500, 50)), [1, -1]);
});

test("the sticks fit beside each other, with room between them", () => {
    for (const [w, h] of [[844, 390], [640, 360], [568, 320], [1180, 820], [820, 1180], [390, 844], [360, 640]]) for (const size of [0, 1, 2]) {
        const s = t.stick_size(w, h, size);
        assert.ok(s >= 80 && w - 2 * s >= w * .25, `${w}x${h}: ${s}`);
        // and leave the upper part of a phone held sideways free
        if (size < 2 && w > h) assert.ok(s + 54 < h * .62, `${w}x${h}: ${s}`);
    }
    assert.equal(t.stick_size(844, 390, undefined), t.stick_size(844, 390, 1));
});

test("sharpness is limited", () => {
    assert.equal(t.sharpness(3, 2), 2);
    assert.equal(t.sharpness(1, 2), 1);
    assert.equal(t.sharpness(undefined, 2), 1);
});

test("phones and browsers that play one, but no small windows", () => {
    const is = o => t.phone_like({ force: "", coarse: false, agent: "Mozilla/5.0 (X11; Linux x86_64; rv:162.0) Gecko/20100101 Firefox/162.0", points: 0, w: 1920, h: 1080, ...o });
    assert.ok(!is({}));
    assert.ok(!is({ points: 10, w: 1366, h: 768 }), "a laptop with a touch screen");
    assert.ok(!is({ w: 1024, h: 600 }), "a small laptop");
    assert.ok(is({ coarse: true }));
    assert.ok(is({ agent: "Mozilla/5.0 (Android 14; Mobile; rv:162.0) Gecko/162.0 Firefox/162.0" }));
    assert.ok(is({ agent: "Mozilla/5.0 (iPad; CPU OS 17_5 like Mac OS X)", w: 1024, h: 1366 }));
    for (const [w, h] of [[390, 844], [844, 390], [360, 640], [430, 932]]) assert.ok(is({ w, h }), "only the size of a phone");
    assert.ok(is({ force: "1" }) && !is({ force: "0", coarse: true, w: 390, h: 844 }), "a choice counts more");
});

const pad = (id, mapping, axes, ...on) => ({ id, mapping, axes, buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: on.includes(i) })) });
const keys = g => [...t.menu_keys(g)].sort();

test("a controller in the menus", () => {
    assert.deepEqual(keys(pad("Xbox", "standard", [0, 0, 0, 0])), []);
    assert.deepEqual(keys(pad("Xbox", "standard", [0, 0, 0, 0], 0, 12)), ["ok", "up"]);
    assert.deepEqual(keys(pad("Xbox", "standard", [.9, -.9, 0, 0], 1, 4, 5, 9)), ["back", "menu", "next", "prev", "right", "up"]);
});

test("a radio in the menus: sticks only, up is up", () => {
    const r = (axes, ...on) => keys(pad("EdgeTX Radiomaster Boxer Joystick", "", axes, ...on));
    assert.deepEqual(r([0, 0, -1, 0, 1, 1], 0, 1, 5), [], "its switches and the throttle do nothing");
    assert.deepEqual(r([0, 1, -1, 0]), ["up"]);
    assert.deepEqual(r([-1, 0, -1, 0]), ["left"]);
    assert.deepEqual(r([0, 0, -1, 1]), ["ok"]);
    assert.deepEqual(r([0, 0, -1, -1]), ["back"]);
});

test("the page and the game know the same radios", () => {
    const rust = fs.readFileSync(__dirname + "/../src/pads.rs", "utf8").split("const RADIOS")[1].split("];")[0];
    const names = [...rust.matchAll(/"([^"]+)"/g)].map(m => m[1]);
    assert.ok(names.length > 20);
    for (const n of names) assert.ok(t.is_radio(n), n);
    for (const n of ["Xbox Wireless Controller", "Pro Controller", "DualSense Wireless Controller"]) assert.ok(!t.is_radio(n), n);
});

test("the weight tag of a drone stands out", () => {
    assert.deepEqual(["UNDER 250 g", "250 g OR MORE", "MASS 249g   THRUST 14.0N"].map(t.info_look), ["p.good", "p.warn", "p.dim"]);
    const info = ["MASS 249g", "FREESTYLE X", "UNDER 250 g"];
    assert.deepEqual([true, false, null].map(tag => list(t.info_split(info, tag))), [["UNDER 250 g"], ["MASS 249g", "FREESTYLE X"], info]);
});

test("UI SIZE is the size of the page's letters", () => {
    assert.deepEqual([undefined, 100, 140, 70, 200].map(t.page_font), ["", "", "22.4px", "11.2px", "25.6px"]);
});

test("the pause screen offers PLACE TO START where a flight may start anywhere", () => {
    const all = fs.readFileSync(__dirname + "/touch.js", "utf8");
    const pause = "({ " + all.slice(all.indexOf("    pause: p => {"), all.indexOf("    done: p =>")) + "}).pause";
    const flat = e => Array.isArray(e) ? e.flatMap(flat) : [e];
    const none = () => {};
    const page = p => flat(vm.runInNewContext(pause, { h: (what, props, ...kids) => kids, key_btn: (t, key) => key, btn: none, touch_settings: none, pad_help: none, show_votes: none })(p));
    assert.ok(page({ start: true }).includes("KeyP"));
    assert.ok(page({ start: true, mp: true, live: true }).includes("KeyP"), "on a freestyle server too");
    assert.ok(!page({ start: false }).includes("KeyP"));
});

test("headings stand above their rows and take no number", () => {
    const rows = [{ head: "LOOKS", t: "GRAPHICS PRESET" }, { head: "", t: "LIGHTING" }, { head: "SPEED", t: "MAX FPS" }, { t: "VSYNC" }];
    const all = t.with_heads(rows);
    assert.deepEqual(list(all).map(([r, i]) => i === null ? r : i), ["LOOKS", 0, 1, "SPEED", 2, 3]);
    assert.ok(all.every(([r, i]) => i === null || r === rows[i]));
});

test("texts send nobody to a page that is not there", () => {
    const read = f => fs.readFileSync(__dirname + "/../" + f, "utf8");
    const rust = read("src/pages.rs"), page = read("web/touch.js");
    let n = 0;
    for (const f of ["web/touch.js", "web/README.md", "README.md", "docs/PLAYING.md", "docs/INSTALL.md", "docs/MULTIPLAYER.md", "docs/SERVER.md", "docs/UI_SIZE.md", "docs/CUSTOM_MAPS.md", "src/main.rs", "src/pause.rs", "src/down.rs", "src/alarms.rs"]) {
        for (const [all, tab, name, row] of read(f).matchAll(/\b(SOLO|MULTIPLAYER|DRONE|CREATE|CREATION|OPTIONS)\s>\s([A-Z][A-Z& ]*[A-Z])(?:\s>\s([A-Z][A-Z\s]*[A-Z])\b)?/g)) {
            n++;
            assert.ok(rust.includes(`"${tab}"`) && rust.includes(`entry("${name}"`), `${f}: ${all}`);
            // (NEW MAP is a row of the maps)
            const r = row && row.replace(/\s+/g, " ");
            if (r && r !== "NEW MAP") assert.ok(rust.includes(`"${r}", "`) || page.includes(`"${r}"`), `${f}: ${all}`);
        }
    }
    assert.ok(n > 20, `${n}`);
});
