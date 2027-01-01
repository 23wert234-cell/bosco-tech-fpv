//! What stands between the stick of a quad and its thrust: motors, propellers
//! and battery. All sizes share these formulas. The measurements behind them
//! are in docs/DRONES.md; planes have a curve and a battery of their own.
use super::*;

/// How soon the voltage follows the load. Most of a sag is there at once; with
/// more than this a small quad would start every punch with the thrust of a
/// pack that carries nothing.
pub const SAG_TAU: f32 = 0.1;

const AUTO_V: f32 = 24.3;

const IDLE: f32 = RPM_IDLE / RPM_FULL;

/// Motor speed (0 idle, 1 full) for a stick. Propellers load a motor with the
/// square of their speed, so at the top more stick makes less and less of it.
fn speed(stick: f32) -> f32 {
    let s = stick.clamp(0.0, 1.0);
    s * (1.06 + s * (0.53 - 0.59 * s))
}

/// The stick for a motor speed (0 idle, 1 full).
pub fn stick(want: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    if want >= 1.0 {
        return 1.0;
    }
    for _ in 0..20 {
        let m = (lo + hi) * 0.5;
        if speed(m) > want { hi = m } else { lo = m }
    }
    lo
}

/// `ceil`: what a tired pack leaves of the travel (issue #89).
pub fn rpm_target(thr: f32, ceil: f32) -> f32 {
    RPM_IDLE + (RPM_FULL - RPM_IDLE) * speed(thr) * ceil
}

/// From a share of `RPM_FULL` to 0 idle, 1 full.
pub fn above_idle(rpm: f32) -> f32 {
    (rpm - IDLE) / (1.0 - IDLE)
}

/// The stick that carries the weight at a pack voltage.
pub fn hover_stick(spec: &DroneSpec, volts: f32) -> f32 {
    stick(above_idle((spec.mass * G / spec.max_thrust).sqrt() * spec.rated_v / volts))
}

/// Autopilots think in motor speed (0 idle, 1 full) of a pack at `AUTO_V` with
/// motors rated for `NOMINAL_V`, and allow for the voltage there is, as real
/// flight controllers do: the same number is the same thrust in every size
/// and with every pack, until it has no more.
pub fn autopilot_stick(d: &Drone, want: f32) -> f32 {
    let rated = if d.steady { NOMINAL_V } else { DRONE_SPECS[d.class].rated_v };
    let fit = AUTO_V / NOMINAL_V * rated / d.pack_v.max(15.0);
    // all they ask for is all there is
    let most = ((want - 0.6) / 0.4).clamp(0.0, 1.0);
    stick(above_idle((IDLE + (1.0 - IDLE) * want) * (fit + (1.0 - fit).max(0.0) * most)))
}

/// Current of the whole pack. `load`: mean cube of the motor speeds times the
/// square of the voltage over `rated_v`; that is the power for the propellers
/// over the voltage. On top the electronics, and what flying fast costs.
/// Every size counts as if on six cells, as the OSD shows it.
pub fn amps(spec: &DroneSpec, load: f32, speed: f32) -> f32 {
    (118.0 * load + 1.0 + 0.25 * speed) * (spec.max_thrust / MAX_THRUST).clamp(0.18, 2.5)
}

/// Resistance of pack, leads and plug: 3.6 mΩ a cell for 1300 mAh, half for
/// twice the size, more for the thin leads and tiny plugs of small quads.
pub fn ohms(spec: &DroneSpec) -> f32 {
    28.0 / spec.batt_mah * (0.92 / spec.vis_scale).sqrt()
}

/// Voltage of six cells at rest: quickly down from full, long nearly level,
/// and a cliff at the end.
pub fn rest_v(soc: f32) -> f32 {
    const CELL: [(f32, f32); 12] = [(0.0, 3.30), (0.05, 3.60), (0.1, 3.68), (0.2, 3.73), (0.3, 3.77), (0.4, 3.79), (0.5, 3.82), (0.6, 3.87), (0.7, 3.92), (0.8, 3.98), (0.9, 4.07), (1.0, 4.20)];
    let s = soc.clamp(0.0, 1.0);
    let i = CELL.iter().rposition(|c| c.0 <= s).unwrap_or(0).min(CELL.len() - 2);
    let (a, b) = (CELL[i], CELL[i + 1]);
    6.0 * (a.1 + (b.1 - a.1) * (s - a.0) / (b.0 - a.0))
}

#[cfg(test)]
mod tests;
