//! Tests for the physics workspace's solver. Test names are referenced from FEATURES.md.

use crate::Settings;
use crate::physics::{PhysQuantity, PhysicsInput, PhysicsResult, SAMPLES, solve_physics};

fn solve(topic: &str, givens: &[(&str, &str)]) -> PhysicsResult {
    let input = PhysicsInput { topic: topic.into(), givens: givens.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
    solve_physics(&input, &Settings::default())
}

fn q<'a>(r: &'a PhysicsResult, id: &str) -> &'a PhysQuantity {
    r.quantities.iter().find(|q| q.id == id).unwrap_or_else(|| panic!("no {id} in {:?}", r.quantities.iter().map(|q| q.id).collect::<Vec<_>>()))
}

fn val(r: &PhysicsResult, id: &str) -> f64 {
    q(r, id).value.unwrap_or_else(|| panic!("{id} has no value: {}", r.message))
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1.0)
}

const G: f64 = 9.80665;

#[test]
fn suvat_any_three_give_the_other_two() {
    // u = 3, a = 2, t = 4 → v = 11, s = 28. Every choice of three gives back the rest.
    let truth = [("s", 28.0), ("u", 3.0), ("v", 11.0), ("a", 2.0), ("t", 4.0)];
    for x in 0..5 {
        for y in x + 1..5 {
            for z in y + 1..5 {
                let texts: Vec<(&str, String)> = [x, y, z].iter().map(|&i| (truth[i].0, truth[i].1.to_string())).collect();
                let givens: Vec<(&str, &str)> = texts.iter().map(|(k, v)| (*k, v.as_str())).collect();
                let r = solve("suvat", &givens);
                assert_eq!(r.status, "solved", "{givens:?}: {}", r.message);
                for (id, want) in truth {
                    assert!(close(val(&r, id), want, 1e-12), "{givens:?}: {id} = {} not {want}", val(&r, id));
                    let status = q(&r, id).status;
                    assert_eq!(status, if givens.iter().any(|g| g.0 == id) { "given" } else { "found" });
                }
                let found = r.quantities.iter().find(|q| q.status == "found").expect("two are found");
                assert!(found.formula.is_some() && found.steps.len() == 3, "{givens:?}");
            }
        }
    }
    // Units are converted to SI, and answers carry SI units.
    let r = solve("suvat", &[("u", "36\\,\\mathrm{km/h}"), ("a", "2"), ("t", "1\\,\\mathrm{min}")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert!(close(val(&r, "u"), 10.0, 1e-12));
    assert_eq!(q(&r, "v").text.as_deref(), Some("130 m/s"));
    assert_eq!(q(&r, "s").latex.as_deref(), Some("4\\,200\\,\\mathrm{m}"));
    assert_eq!(q(&r, "v").formula.as_deref(), Some("v=u+at"));
    assert_eq!(q(&r, "v").steps[1].latex, "v=10+2\\cdot 60");
    // Braking: the first time it reaches s, and the motion along x.
    let r = solve("suvat", &[("s", "16"), ("u", "10"), ("a", "-2")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert!(close(val(&r, "t"), 2.0, 1e-12));
    assert!(close(val(&r, "v"), 6.0, 1e-12));
    let tr = r.trajectory.as_ref().expect("a trajectory");
    assert_eq!(tr.t.len(), SAMPLES);
    assert!(close(*tr.x.last().unwrap(), 16.0, 1e-12) && close(*tr.vx.last().unwrap(), 6.0, 1e-12));
}

#[test]
fn suvat_missing_extra_and_conflicts() {
    let r = solve("suvat", &[("u", "3"), ("a", "2")]);
    assert_eq!((r.status, r.message.as_str()), ("missing", "Give 1 more of s, u, v, a and t"));
    // A fourth value that fits, and one that doesn't.
    let r = solve("suvat", &[("u", "3"), ("a", "2"), ("t", "4"), ("v", "11")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert!(r.quantities.iter().filter(|q| q.status == "given").count() == 4);
    let r = solve("suvat", &[("u", "3"), ("a", "2"), ("t", "4"), ("v", "12")]);
    assert_eq!(r.status, "conflict");
    assert!(r.message.contains("doesn't fit"), "{}", r.message);
    // Not enough to pin it down, and impossible values.
    assert_eq!(solve("suvat", &[("u", "5"), ("v", "5"), ("a", "0")]).status, "missing");
    let r = solve("suvat", &[("u", "0"), ("v", "10"), ("a", "-2")]);
    assert_eq!((r.status, r.message.as_str()), ("conflict", "These values would need a negative time"));
    assert_eq!(solve("suvat", &[("s", "100"), ("u", "10"), ("a", "-2")]).status, "conflict");
    // Values that aren't right.
    let r = solve("suvat", &[("s", "5\\,\\mathrm{s}"), ("u", "1"), ("a", "1")]);
    assert_eq!((r.status, r.message.as_str()), ("error", "Displacement is measured in m, not s"));
    assert_eq!(solve("suvat", &[("t", "0"), ("u", "1"), ("a", "1")]).message, "Time must be positive");
    assert_eq!(solve("suvat", &[("x", "1")]).message, "This topic has no quantity called x");
    assert_eq!(solve("suvat", &[("u", "y"), ("a", "1"), ("t", "1")]).message, "Initial velocity needs a number");
}

#[test]
fn projectiles_without_drag() {
    let r = solve("projectile", &[("u", "20"), ("theta", "30")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert_eq!(q(&r, "g").status, "assumed");
    assert_eq!(q(&r, "h").status, "assumed");
    assert_eq!(q(&r, "k").status, "optional");
    assert!(close(val(&r, "ux"), 20.0 * 30f64.to_radians().cos(), 1e-12));
    assert!(close(val(&r, "uy"), 10.0, 1e-12));
    let tf = 20.0 / G;
    assert!(close(val(&r, "T"), tf, 1e-12));
    assert!(close(val(&r, "t_top"), tf / 2.0, 1e-12));
    assert!(close(val(&r, "H"), 100.0 / (2.0 * G), 1e-12));
    assert!(close(val(&r, "R"), 400.0 * 60f64.to_radians().sin() / G, 1e-12));
    assert!(close(val(&r, "v_land"), 20.0, 1e-12));
    assert!(close(val(&r, "angle_land"), 30.0, 1e-12));
    assert_eq!(q(&r, "angle_land").text.as_deref(), Some("30°"));
    let tr = r.trajectory.as_ref().expect("a trajectory");
    assert!(tr.y.last().unwrap().abs() < 1e-9 && close(*tr.x.last().unwrap(), val(&r, "R"), 1e-12));
    assert!(tr.ay.iter().all(|a| *a == -G));
    // Thrown level from a height, in other units, with another g.
    let r = solve("projectile", &[("u", "36\\,\\mathrm{km/h}"), ("theta", "0"), ("h", "20"), ("g", "10")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert!(close(val(&r, "T"), 2.0, 1e-12) && close(val(&r, "R"), 20.0, 1e-12));
    assert_eq!(val(&r, "H"), 20.0);
    assert!(close(val(&r, "angle_land"), 2f64.atan().to_degrees(), 1e-12));
    // Straight up, and what can't work.
    let r = solve("projectile", &[("u", "10"), ("theta", "90")]);
    assert_eq!(val(&r, "R"), 0.0);
    assert_eq!(val(&r, "angle_land"), 90.0);
    assert_eq!(solve("projectile", &[("u", "10"), ("theta", "0")]).status, "conflict");
    assert_eq!(solve("projectile", &[("u", "10")]).message, "Give the launch speed u and the angle θ");
    assert_eq!(solve("projectile", &[("u", "10"), ("theta", "120")]).status, "error");
    assert_eq!(solve("projectile", &[("u", "10"), ("theta", "30"), ("R", "5")]).status, "error");
}

#[test]
fn projectiles_with_air_drag_by_rk4() {
    // Straight up with drag kv² has a closed form to compare with.
    let (u, m, k) = (30.0, 1.0, 0.01);
    let r = solve("projectile", &[("u", "30"), ("theta", "90"), ("m", "1"), ("k", "0.01")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    let top = m / (2.0 * k) * (1.0 + k * u * u / (m * G)).ln();
    let t_top = (m / (G * k)).sqrt() * (u * (k / (m * G)).sqrt()).atan();
    assert!(close(val(&r, "H"), top, 1e-9), "H = {} not {top}", val(&r, "H"));
    assert!(close(val(&r, "t_top"), t_top, 1e-9), "t_top = {} not {t_top}", val(&r, "t_top"));
    // It falls back slower than it went up, and lands slower than it left.
    assert!(val(&r, "T") > 2.0 * t_top && val(&r, "v_land") < u);
    assert!(q(&r, "T").steps.iter().any(|s| s.note.contains("RK4")));
    // Almost no drag: the same as without.
    let r = solve("projectile", &[("u", "20"), ("theta", "30"), ("m", "1"), ("k", "10^{-12}")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert!(close(val(&r, "R"), 400.0 * 60f64.to_radians().sin() / G, 1e-8), "R = {}", val(&r, "R"));
    // k from the shape: a ball of 0.01 m² frontal area, C_d = 0.47, in air.
    let r = solve("projectile", &[("u", "20"), ("theta", "30"), ("m", "0.5"), ("Cd", "0.47"), ("A", "0.01")]);
    assert_eq!(r.status, "solved", "{}", r.message);
    assert_eq!(q(&r, "k").status, "found");
    assert_eq!(q(&r, "rho").status, "assumed");
    assert!(close(val(&r, "k"), 0.5 * 1.225 * 0.47 * 0.01, 1e-12));
    assert!(val(&r, "R") < 400.0 * 60f64.to_radians().sin() / G);
    let tr = r.trajectory.as_ref().expect("a trajectory");
    assert!(tr.y.last().unwrap().abs() < 1e-9 && close(*tr.x.last().unwrap(), val(&r, "R"), 1e-9));
    // What's missing.
    assert_eq!(solve("projectile", &[("u", "20"), ("theta", "30"), ("k", "0.01")]).status, "missing");
    assert_eq!(solve("projectile", &[("u", "20"), ("theta", "30"), ("m", "1"), ("Cd", "0.47")]).status, "missing");
    assert_eq!(solve("projectile", &[("u", "20"), ("theta", "30"), ("m", "1"), ("k", "0.1"), ("Cd", "0.47"), ("A", "1")]).status, "error");
}
