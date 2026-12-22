"use strict";
// quad-snd for the browser, changed for this game:
//  - sounds never hold up the start. A sound counts as loaded at once and is
//    decoded in the background; loops started before that join in when ready.
//    `audio_add_buffer` also takes "@url <address>" instead of audio data.
//  - set_pitch works (the motor loops need it)
//  - everything goes through one gain node, `audio_out`, that a video
//    recording can listen to
//  - sound starts with the first click or key, as browsers demand, and
//    pauses while the page is hidden

let audio_context = null;
let audio_out = null;
const audio_sounds = new Map(); // key -> {buffer, volume, pitch}
const audio_playbacks = new Map(); // key -> {sound, gain, source, loop}
let audio_next_key = 1;
const AUDIO_GESTURES = ["pointerdown", "pointerup", "touchend", "keydown"];

function audio_wake() {
    if (audio_context && audio_context.state !== "running" && !document.hidden) {
        audio_context.resume().catch(() => { });
    }
}

function audio_init() {
    if (audio_context) return;
    audio_context = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: "interactive" });
    audio_out = audio_context.createGain();
    audio_out.connect(audio_context.destination);
    // stays registered: some browsers suspend the context again later
    for (const e of AUDIO_GESTURES) window.addEventListener(e, audio_wake, { capture: true, passive: true });
    document.addEventListener("visibilitychange", () => {
        if (document.hidden) audio_context.suspend().catch(() => { });
        else audio_wake();
    });
}

// at most a few downloads at a time, after whatever the page waits for
const audio_queue = [];
let audio_busy = 0;
let audio_may_load = () => Promise.resolve();
function audio_pump() {
    while (audio_busy < 4 && audio_queue.length) {
        const job = audio_queue.shift();
        audio_busy++;
        job().catch(e => console.warn("sound not loaded:", e)).finally(() => { audio_busy--; audio_pump(); });
    }
}

function audio_add_buffer(ptr, len) {
    const bytes = new Uint8Array(wasm_memory.buffer, ptr, len).slice();
    const key = audio_next_key++;
    const sound = { buffer: null, volume: 1, pitch: 1 };
    audio_sounds.set(key, sound);
    audio_queue.push(async () => {
        let data = bytes.buffer;
        if (bytes[0] === 0x40) {
            await audio_may_load();
            const url = new TextDecoder().decode(bytes).slice(5);
            const r = await fetch(url, { priority: "low" });
            if (!r.ok) throw new Error(url + ": " + r.status);
            data = await r.arrayBuffer();
        }
        // the callback form: older Safari has no promise here
        sound.buffer = await new Promise((ok, no) => audio_context.decodeAudioData(data, ok, no));
        for (const p of audio_playbacks.values()) if (p.sound === key && !p.source) audio_start(p);
    });
    audio_pump();
    return key;
}

function audio_source_is_loaded(key) {
    return audio_sounds.has(key);
}

function audio_start(p) {
    const s = audio_sounds.get(p.sound);
    const src = audio_context.createBufferSource();
    src.buffer = s.buffer;
    src.loop = p.loop;
    src.playbackRate.value = s.pitch;
    src.connect(p.gain);
    src.onended = () => audio_playback_stop(p.key);
    src.start();
    p.source = src;
}

function audio_play_buffer(key, volume, repeat) {
    const s = audio_sounds.get(key);
    // a one-shot that cannot be heard now must not be heard later either
    if (!s || (!repeat && (!s.buffer || audio_context.state !== "running"))) return 0;
    const p = { key: audio_next_key++, sound: key, gain: audio_context.createGain(), source: null, loop: !!repeat, volume };
    p.gain.gain.value = volume;
    p.gain.connect(audio_out);
    audio_playbacks.set(p.key, p);
    if (s.buffer) audio_start(p);
    return p.key;
}

function audio_glide(param, v) {
    // short glide instead of a step: steps click, and this runs every frame
    param.setTargetAtTime(v, audio_context.currentTime, 0.012);
}

function audio_volume(p, v) {
    if (p.volume === v || !isFinite(v)) return;
    p.volume = v;
    audio_glide(p.gain.gain, v);
}

function audio_source_set_volume(key, v) {
    for (const p of audio_playbacks.values()) if (p.sound === key) audio_volume(p, v);
}

function audio_source_set_pitch(key, v) {
    const s = audio_sounds.get(key);
    if (!s || !isFinite(v) || v <= 0 || Math.abs(s.pitch - v) < 1e-4) return;
    s.pitch = v;
    for (const p of audio_playbacks.values()) if (p.sound === key && p.source) audio_glide(p.source.playbackRate, v);
}

function audio_playback_stop(key) {
    const p = audio_playbacks.get(key);
    if (!p) return;
    audio_playbacks.delete(key);
    if (p.source) {
        p.source.onended = null;
        try { p.source.stop(); } catch (e) { }
        p.source.disconnect();
    }
    p.gain.disconnect();
}

function audio_source_stop(key) {
    for (const p of [...audio_playbacks.values()]) if (p.sound === key) audio_playback_stop(p.key);
}

function audio_source_delete(key) {
    audio_source_stop(key);
    audio_sounds.delete(key);
}

function audio_playback_set_volume(key, v) {
    const p = audio_playbacks.get(key);
    if (p) audio_volume(p, v);
}

miniquad_add_plugin({
    name: "macroquad_audio",
    version: 1,
    register_plugin(importObject) {
        Object.assign(importObject.env, {
            audio_init, audio_add_buffer, audio_play_buffer, audio_source_is_loaded,
            audio_source_set_volume, audio_source_set_pitch, audio_source_stop, audio_source_delete,
            audio_playback_stop, audio_playback_set_volume,
        });
    },
});
