//! The choice of the graphics card on made-up computers.
use super::choice::*;
use super::short;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const V: &str = "580.196.11";
const INTEL: (&str, &str, &str) = ("0000:00:02.0", "0x8086", "i915");
const APU: (&str, &str, &str) = ("0000:05:00.0", "0x1002", "amdgpu");
const NV: (&str, &str, &str) = ("0000:01:00.0", "0x10de", "nvidia");

struct Fake(PathBuf);

impl Fake {
    /// The files under /sys of a computer: `chassis` 10 is a laptop, 3 a
    /// desktop; the cards with the status of their connectors.
    fn new(name: &str, chassis: &str, cards: &[((&str, &str, &str), &[&str])]) -> Fake {
        let d = std::env::temp_dir().join(format!("bosco-gpu-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = Fake(d);
        f.put("sys/class/dmi/id/chassis_type", chassis);
        // a sound device, to be passed over
        f.put("sys/bus/pci/devices/0000:00:1f.3/class", "0x040300");
        f.put("sys/bus/pci/devices/0000:00:1f.3/vendor", "0x8086");
        for (n, ((slot, vendor, driver), screens)) in cards.iter().enumerate() {
            let p = format!("sys/bus/pci/devices/{slot}");
            f.put(&format!("{p}/class"), if *driver == "nvidia" { "0x030200" } else { "0x030000" });
            f.put(&format!("{p}/vendor"), vendor);
            std::os::unix::fs::symlink(format!("../../../bus/pci/drivers/{driver}"), f.0.join(&p).join("driver")).unwrap();
            for (i, s) in screens.iter().enumerate() {
                f.put(&format!("{p}/drm/card{n}/card{n}-DP-{i}/status"), s);
            }
        }
        f
    }

    fn put(&self, p: &str, text: &str) {
        let p = self.0.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, format!("{text}\n")).unwrap();
    }

    fn driver(self, kernel: &str, library: &str) -> Fake {
        self.put("sys/module/nvidia/version", kernel);
        self.put(&format!("lib/libGLX_nvidia.so.{library}"), "");
        self
    }

    fn read(&self) -> Machine {
        Machine::read(&self.0, &[Path::new("/nonexistent").into(), self.0.join("lib")], false)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn never() -> Tried {
    panic!("nothing to try here")
}

#[test]
fn only_an_idle_nvidia_card_of_a_hybrid_computer_is_asked_for() {
    let (on, off): (&[&str], &[&str]) = (&["disconnected", "connected"], &["disconnected"]);
    let yes = |f: Fake| assert_eq!(f.read().nvidia_idle(), Ok(V));
    let no = |f: Fake| {
        let m = f.read();
        assert!(m.nvidia_idle().is_err(), "{m:?}");
        // and nothing is tried or kept
        assert_eq!(decide(&m, Saved::default(), never).1, Saved::default());
    };
    yes(Fake::new("optimus", "10", &[(INTEL, on), (NV, &[])]).driver(V, V));
    yes(Fake::new("amd-laptop", "10", &[(APU, on), (NV, off)]).driver(V, V));
    yes(Fake::new("second-screen", "10", &[(INTEL, on), (NV, on)]).driver(V, V));
    yes(Fake::new("screen-on-the-board", "3", &[(INTEL, on), (NV, off)]).driver(V, V));

    no(Fake::new("nvidia-desktop", "3", &[(NV, on)]).driver(V, V));
    no(Fake::new("nvidia-draws", "3", &[(INTEL, off), (NV, on)]).driver(V, V));
    no(Fake::new("laptop-on-nvidia", "10", &[(INTEL, off), (NV, on)]).driver(V, V));
    no(Fake::new("amd-and-nvidia-cards", "3", &[(APU, on), (NV, off)]).driver(V, V));
    no(Fake::new("arc-and-nvidia-cards", "3", &[(("0000:03:00.0", "0x8086", "xe"), on), (NV, off)]).driver(V, V));
    no(Fake::new("intel", "10", &[(INTEL, on)]));
    no(Fake::new("amd", "3", &[(APU, on)]));
    no(Fake::new("nouveau", "10", &[(INTEL, on), (("0000:01:00.0", "0x10de", "nouveau"), off)]));
    // installed, but the card belongs to a virtual machine
    no(Fake::new("vfio", "10", &[(INTEL, on), (("0000:01:00.0", "0x10de", "vfio-pci"), off)]).driver(V, V));
    no(Fake::new("in-a-vm", "1", &[(("0000:00:01.0", "0x1af4", "virtio-pci"), on), (NV, off)]).driver(V, V));
    no(Fake::new("updated-not-rebooted", "10", &[(INTEL, on), (NV, off)]).driver(V, "590.10"));
    no(Fake::new("strange-version", "10", &[(INTEL, on), (NV, off)]).driver("../x", "../x"));
    no(Fake(PathBuf::from("/nonexistent/bosco")));

    let told = Machine { told: true, ..Fake::new("told", "10", &[(INTEL, on), (NV, off)]).driver(V, V).read() };
    assert_eq!(told.nvidia_idle(), Err("chosen by the environment"));
}

#[test]
fn a_card_that_does_not_start_is_left_alone_until_something_changes() {
    let m = Fake::new("fails", "10", &[(INTEL, &["connected"]), (NV, &[])]).driver(V, V).read();
    let works = || Tried::Works("NVIDIA GeForce GTX 1050/PCIe/SSE2".into());
    let kept = |js: &str| serde_json::from_str::<Saved>(js).unwrap();
    // it works: noted until the window is there
    let (r, trying) = decide(&m, Saved::default(), works);
    assert!(r.is_ok());
    assert_eq!(trying, kept(r#"{"trying":"580.196.11"}"#));
    // there never was a window: not again, start after start
    let (r, failed) = decide(&m, trying, never);
    assert!(r.is_err());
    assert_eq!(failed, kept(r#"{"failed":"580.196.11"}"#));
    assert_eq!(decide(&m, failed.clone(), never), (r, failed.clone()));
    // the try itself fails: the same
    assert_eq!(decide(&m, Saved::default(), || Tried::Fails).1, failed);
    // no display at all says nothing about the card
    assert_eq!(decide(&m, Saved::default(), || Tried::NoDisplay).1, Saved::default());
    // a new driver
    let new = Machine { driver: Some("590.1".into()), ..m.clone() };
    assert_eq!(decide(&new, failed, works), (Ok("NVIDIA GeForce GTX 1050/PCIe/SSE2".into()), kept(r#"{"trying":"590.1"}"#)));
    // POWER SAVING tries nothing
    let saving = kept(r#"{"saving":true}"#);
    assert_eq!(decide(&m, saving.clone(), never), (Err("POWER SAVING"), saving));
}

#[test]
fn every_end_of_the_try_is_understood() {
    let run = |script: &str| run_probe(Command::new("sh").args(["-c", script]), Duration::from_millis(1500));
    assert_eq!(run("echo display; echo NVIDIA Corporation; echo Some Card"), Tried::Works("Some Card".into()));
    // the software driver answered instead
    assert_eq!(run("echo display; echo Mesa; echo llvmpipe"), Tried::Fails);
    assert_eq!(run("echo display; kill -SEGV $$"), Tried::Fails);
    assert_eq!(run("echo display; echo NVIDIA Corporation; echo Some Card; exit 1"), Tried::Fails);
    assert_eq!(run("exit 101"), Tried::NoDisplay);
    let t = Instant::now();
    assert_eq!(run("echo display; exec sleep 600"), Tried::Fails);
    assert!(t.elapsed() < Duration::from_secs(10));
}

#[test]
fn card_names_are_short() {
    assert_eq!(short("NVIDIA GeForce GTX 1050/PCIe/SSE2"), "NVIDIA GeForce GTX 1050");
    assert_eq!(short("Mesa Intel(R) UHD Graphics 620 (KBL GT2)"), "Intel(R) UHD Graphics 620 (KBL GT2)");
}
