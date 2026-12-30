//! All cores for the heavy work. NVIDIA's driver ties the thread that opens
//! the window to two cores, and every thread begun later inherits that:
//! a map was then made on two cores, however many there are.
#[cfg(target_os = "linux")]
mod own {
    use std::sync::OnceLock;

    type Set = [u64; 16];
    /// what the program was given at its start
    static ALL: OnceLock<Set> = OnceLock::new();

    unsafe extern "C" {
        fn sched_getaffinity(pid: i32, size: usize, set: *mut u64) -> i32;
        fn sched_setaffinity(pid: i32, size: usize, set: *const u64) -> i32;
    }

    pub fn note() {
        let mut s: Set = [0; 16];
        if unsafe { sched_getaffinity(0, size_of::<Set>(), s.as_mut_ptr()) } == 0 {
            let _ = ALL.set(s);
        }
    }

    pub fn all() {
        if let Some(s) = ALL.get() {
            // (on Linux it counts for the thread; if it fails the work takes longer)
            unsafe { sched_setaffinity(0, size_of::<Set>(), s.as_ptr()) };
        }
    }
}

/// Before there is a window: remember what the program may use.
pub fn note() {
    #[cfg(target_os = "linux")]
    own::note();
    count();
}

/// This thread, and those it starts, may use all of it again.
#[cfg(not(target_arch = "wasm32"))]
pub fn all() {
    #[cfg(target_os = "linux")]
    own::all();
}

/// How many there were at the start.
pub fn count() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if cfg!(target_arch = "wasm32") { 1 } else { *N.get_or_init(|| std::thread::available_parallelism().map_or(4, |n| n.get())) }
}
