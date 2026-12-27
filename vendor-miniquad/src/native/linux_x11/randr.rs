//! The rate of the screen a window is on, from libXrandr if it is there.
#![allow(non_snake_case, dead_code)]
use super::libx11::{Display, Window};
use crate::native::module::Module;
use libc::{c_char, c_int, c_uint, c_ulong, c_ushort};

#[repr(C)]
struct Mode {
    id: c_ulong,
    width: c_uint,
    height: c_uint,
    dotClock: c_ulong,
    hSyncStart: c_uint,
    hSyncEnd: c_uint,
    hTotal: c_uint,
    hSkew: c_uint,
    vSyncStart: c_uint,
    vSyncEnd: c_uint,
    vTotal: c_uint,
    name: *mut c_char,
    nameLength: c_uint,
    modeFlags: c_ulong,
}

#[repr(C)]
struct Resources {
    timestamp: c_ulong,
    configTimestamp: c_ulong,
    ncrtc: c_int,
    crtcs: *mut c_ulong,
    noutput: c_int,
    outputs: *mut c_ulong,
    nmode: c_int,
    modes: *mut Mode,
}

#[repr(C)]
struct Crtc {
    timestamp: c_ulong,
    x: c_int,
    y: c_int,
    width: c_uint,
    height: c_uint,
    mode: c_ulong,
    rotation: c_ushort,
    noutput: c_int,
    outputs: *mut c_ulong,
    rotations: c_ushort,
    npossible: c_int,
    possible: *mut c_ulong,
}

/// The first fields of XRROutputInfo.
#[repr(C)]
struct Output {
    timestamp: c_ulong,
    crtc: c_ulong,
    name: *mut c_char,
    nameLen: c_int,
    mm_width: c_ulong,
    mm_height: c_ulong,
}

fn rate(m: &Mode) -> Option<f32> {
    let lines = m.vTotal as f64 * if m.modeFlags & 0x20 != 0 { 2.0 } else { 1.0 };
    let dots = m.hTotal as f64 * lines;
    // an interlaced picture comes in two halves
    let k = if m.modeFlags & 0x10 != 0 { 2.0 } else { 1.0 };
    (dots > 0.0 && m.dotClock > 0).then(|| (k * m.dotClock as f64 / dots) as f32)
}

/// Shared dots of two boxes (x, y, w, h).
fn shared(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> i64 {
    let side = |p: i64, l: i64, q: i64, m: i64| ((p + l).min(q + m) - p.max(q)).max(0);
    side(a.0, a.2, b.0, b.2) * side(a.1, a.3, b.1, b.3)
}

pub struct Randr {
    _lib: Module,
    resources: unsafe extern "C" fn(*mut Display, Window) -> *mut Resources,
    crtc: unsafe extern "C" fn(*mut Display, *mut Resources, c_ulong) -> *mut Crtc,
    free_resources: unsafe extern "C" fn(*mut Resources),
    free_crtc: unsafe extern "C" fn(*mut Crtc),
    output: unsafe extern "C" fn(*mut Display, *mut Resources, c_ulong) -> *mut Output,
    free_output: unsafe extern "C" fn(*mut Output),
}

impl Randr {
    pub fn load(dpy: *mut Display) -> Option<Randr> {
        let lib = Module::load("libXrandr.so.2").or_else(|_| Module::load("libXrandr.so")).ok()?;
        let query: unsafe extern "C" fn(*mut Display, *mut c_int, *mut c_int) -> c_int = lib.get_symbol("XRRQueryExtension").ok()?;
        let version: unsafe extern "C" fn(*mut Display, *mut c_int, *mut c_int) -> c_int = lib.get_symbol("XRRQueryVersion").ok()?;
        let (mut a, mut b) = (0, 0);
        // the current state without asking the screens anew came with 1.3
        if unsafe { query(dpy, &mut a, &mut b) == 0 || version(dpy, &mut a, &mut b) == 0 } || (a, b) < (1, 3) {
            return None;
        }
        Some(Randr {
            resources: lib.get_symbol("XRRGetScreenResourcesCurrent").ok()?,
            crtc: lib.get_symbol("XRRGetCrtcInfo").ok()?,
            free_resources: lib.get_symbol("XRRFreeScreenResources").ok()?,
            free_crtc: lib.get_symbol("XRRFreeCrtcInfo").ok()?,
            output: lib.get_symbol("XRRGetOutputInfo").ok()?,
            free_output: lib.get_symbol("XRRFreeOutputInfo").ok()?,
            _lib: lib,
        })
    }

    /// `at`: the window's x, y, width and height on the desktop.
    pub fn hz(&self, dpy: *mut Display, root: Window, at: (i64, i64, i64, i64)) -> Option<f32> {
        self.under(dpy, root, at, |r, c| {
            let modes = if r.modes.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(r.modes, r.nmode.max(0) as usize) } };
            modes.iter().find(|m| m.id == c.mode).and_then(rate)
        })
    }

    /// Name and size of the screen the window is on.
    pub fn monitor(&self, dpy: *mut Display, root: Window, at: (i64, i64, i64, i64)) -> Option<crate::pace::Monitor> {
        self.under(dpy, root, at, |r, c| unsafe {
            if c.mode == 0 || c.noutput < 1 || c.outputs.is_null() {
                return None;
            }
            let o = (self.output)(dpy, r as *const Resources as *mut Resources, *c.outputs);
            if o.is_null() {
                return None;
            }
            let name = if (*o).name.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*o).name).to_string_lossy().into_owned() };
            let m = crate::pace::Monitor { name, size: (c.width, c.height), mm: ((*o).mm_width as u32, (*o).mm_height as u32) };
            (self.free_output)(o);
            Some(m)
        })
    }

    /// What `of` says about the screen most of the window is on, of those it
    /// says something about.
    fn under<T>(&self, dpy: *mut Display, root: Window, at: (i64, i64, i64, i64), of: impl Fn(&Resources, &Crtc) -> Option<T>) -> Option<T> {
        unsafe {
            let r = (self.resources)(dpy, root);
            if r.is_null() {
                return None;
            }
            let list = if (*r).crtcs.is_null() { &[][..] } else { std::slice::from_raw_parts((*r).crtcs, (*r).ncrtc.max(0) as usize) };
            let mut best: Option<(i64, T)> = None;
            for &id in list {
                let c = (self.crtc)(dpy, r, id);
                if c.is_null() {
                    continue;
                }
                let on = shared(at, ((*c).x as i64, (*c).y as i64, (*c).width as i64, (*c).height as i64));
                if let Some(t) = of(&*r, &*c) {
                    if best.as_ref().map_or(true, |b| on > b.0) {
                        best = Some((on, t));
                    }
                }
                (self.free_crtc)(c);
            }
            (self.free_resources)(r);
            best.map(|b| b.1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_counts_for_the_screen_most_of_it_is_on() {
        let w = (1800, 100, 1280, 720);
        assert_eq!(shared(w, (0, 0, 1920, 1080)), 120 * 720);
        assert_eq!(shared(w, (1920, 0, 2560, 1440)), 1160 * 720);
        assert_eq!(shared(w, (0, 2000, 1920, 1080)), 0);
    }
}
