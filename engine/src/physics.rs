//! The physics workspace's solver (mechanics). A topic and what was typed for its quantities,
//! in; every quantity (given, found or unknown) with its formula and working, and the motion
//! over time (the trajectory the World animates and the motion graphs plot), out.
//!
//! Values may carry units (`20\,\mathrm{km}/\mathrm{h}`); a plain number is read in SI.
//! Answers are in SI, angles in degrees. Motion with air drag has no closed form and is
//! stepped forward with RK4.
//!
//! Topics:
//! - `suvat`: constant acceleration in a straight line. Any three of s, u, v, a and t give the
//!   other two; a fourth or fifth is checked against them.
//! - `projectile`: launch speed and angle (and optionally height, g, and air drag) give the
//!   time of flight, range, maximum height and how it lands.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::sym::Builder;
use crate::{AngleMode, Settings, Step};

#[derive(Debug, Clone, Deserialize)]
pub struct PhysicsInput {
    /// "suvat" or "projectile".
    pub topic: String,
    /// What was typed for each quantity, by id (`u`, `theta`, …). Blank means unknown.
    #[serde(default)]
    pub givens: BTreeMap<String, String>,
}

/// A quantity of the topic and what is known about it.
#[derive(Debug, Clone, Serialize)]
pub struct PhysQuantity {
    pub id: &'static str,
    pub name: &'static str,
    /// The symbol, in LaTeX.
    pub symbol: &'static str,
    /// "given"; "assumed" (a default, such as g = 9.80665 m/s²); "found"; "unknown"; or
    /// "optional" (an input that may be left out, such as air drag).
    pub status: &'static str,
    /// In SI units; angles in degrees.
    pub value: Option<f64>,
    pub unit_latex: String,
    pub unit_text: String,
    /// The value with its unit.
    pub latex: Option<String>,
    pub text: Option<String>,
    /// The formula it was found with, in LaTeX.
    pub formula: Option<String>,
    pub steps: Vec<Step>,
}

/// Samples of the motion, evenly spaced in time from 0 to the end, in SI units. Straight-line
/// motion is along x.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Trajectory {
    pub t: Vec<f64>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub vx: Vec<f64>,
    pub vy: Vec<f64>,
    pub ax: Vec<f64>,
    pub ay: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhysicsResult {
    /// "solved", "missing" (not enough given), "conflict" (the values don't fit) or "error".
    pub status: &'static str,
    pub message: String,
    pub quantities: Vec<PhysQuantity>,
    pub trajectory: Option<Trajectory>,
}

/// Samples in a trajectory.
pub const SAMPLES: usize = 201;

/// Standard gravity, the default g.
const G_N: f64 = 9.80665;
/// Air at sea level and 15 °C, the default ρ.
const RHO_AIR: f64 = 1.225;

// ---------- Quantities ----------

struct Def {
    id: &'static str,
    name: &'static str,
    symbol: &'static str,
    /// Exponents of m, kg, s, A, K, mol, cd.
    dims: [i8; 7],
    unit: &'static [(&'static str, i64)],
    angle: bool,
}

const fn def(id: &'static str, name: &'static str, symbol: &'static str, dims: [i8; 7], unit: &'static [(&'static str, i64)]) -> Def {
    Def { id, name, symbol, dims, unit, angle: false }
}

const LENGTH: [i8; 7] = [1, 0, 0, 0, 0, 0, 0];
const SPEED: [i8; 7] = [1, 0, -1, 0, 0, 0, 0];
const ACCEL: [i8; 7] = [1, 0, -2, 0, 0, 0, 0];
const TIME: [i8; 7] = [0, 0, 1, 0, 0, 0, 0];
const MASS: [i8; 7] = [0, 1, 0, 0, 0, 0, 0];
const AREA: [i8; 7] = [2, 0, 0, 0, 0, 0, 0];
const DENSITY: [i8; 7] = [-3, 1, 0, 0, 0, 0, 0];
const PER_LENGTH: [i8; 7] = [-1, 1, 0, 0, 0, 0, 0];
const NUMBER: [i8; 7] = [0; 7];

const M: &[(&str, i64)] = &[("m", 1)];
const MPS: &[(&str, i64)] = &[("m", 1), ("s", -1)];
const MPS2: &[(&str, i64)] = &[("m", 1), ("s", -2)];
const SEC: &[(&str, i64)] = &[("s", 1)];
const KG: &[(&str, i64)] = &[("kg", 1)];
const M2: &[(&str, i64)] = &[("m", 2)];
const KGPM3: &[(&str, i64)] = &[("kg", 1), ("m", -3)];
const KGPM: &[(&str, i64)] = &[("kg", 1), ("m", -1)];
const NONE: &[(&str, i64)] = &[];

const ANGLE: Def = Def { id: "theta", name: "Launch angle", symbol: "\\theta", dims: NUMBER, unit: NONE, angle: true };

const SUVAT: [Def; 5] = [
    def("s", "Displacement", "s", LENGTH, M),
    def("u", "Initial velocity", "u", SPEED, MPS),
    def("v", "Final velocity", "v", SPEED, MPS),
    def("a", "Acceleration", "a", ACCEL, MPS2),
    def("t", "Time", "t", TIME, SEC),
];
const S: usize = 0;
const U: usize = 1;
const V: usize = 2;
const A: usize = 3;
const T: usize = 4;

/// The projectile's inputs, in the order shown.
const PROJ_IN: [Def; 9] = [
    def("u", "Launch speed", "u", SPEED, MPS),
    ANGLE,
    def("h", "Launch height", "h", LENGTH, M),
    def("g", "Gravity", "g", ACCEL, MPS2),
    def("m", "Mass", "m", MASS, KG),
    def("k", "Drag constant", "k", PER_LENGTH, KGPM),
    def("Cd", "Drag coefficient", "C_d", NUMBER, NONE),
    def("A", "Frontal area", "A", AREA, M2),
    def("rho", "Air density", "\\rho", DENSITY, KGPM3),
];
const P_U: usize = 0;
const P_THETA: usize = 1;
const P_H: usize = 2;
const P_G: usize = 3;
const P_M: usize = 4;
const P_K: usize = 5;
const P_CD: usize = 6;
const P_A: usize = 7;
const P_RHO: usize = 8;

/// What a projectile's launch gives.
const PROJ_OUT: [Def; 8] = [
    def("ux", "Horizontal velocity", "u_x", SPEED, MPS),
    def("uy", "Vertical velocity", "u_y", SPEED, MPS),
    def("t_top", "Time to the top", "t_{\\text{top}}", TIME, SEC),
    def("H", "Maximum height", "H", LENGTH, M),
    def("T", "Time of flight", "T", TIME, SEC),
    def("R", "Range", "R", LENGTH, M),
    def("v_land", "Landing speed", "v", SPEED, MPS),
    Def { id: "angle_land", name: "Landing angle", symbol: "\\varphi", dims: NUMBER, unit: NONE, angle: true },
];
const O_UX: usize = 0;
const O_UY: usize = 1;
const O_TTOP: usize = 2;
const O_H: usize = 3;
const O_T: usize = 4;
const O_R: usize = 5;
const O_V: usize = 6;
const O_ANGLE: usize = 7;

type R<T> = Result<T, String>;

/// Why a set of values gives no answer.
enum Fail {
    Missing(String),
    Conflict(String),
}

fn step(latex: impl Into<String>, note: impl Into<String>) -> Step {
    Step { latex: latex.into(), note: note.into() }
}

/// A number to `sig` significant digits as (LaTeX, text): `1\,250`, `0.25`, `3.2\times10^{-7}`.
fn fmt_num(v: f64, sig: usize) -> (String, String) {
    if v == 0.0 || !v.is_finite() {
        return ("0".into(), "0".into());
    }
    let e = v.abs().log10().floor() as i32;
    if (-4..9).contains(&e) {
        let decimals = (sig as i32 - 1 - e).clamp(0, 15) as usize;
        let mut s = format!("{v:.decimals$}");
        if s.contains('.') {
            s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        if s == "-0" {
            s = "0".into();
        }
        (group(&s), s)
    } else {
        let s = format!("{:.*e}", sig.saturating_sub(1), v);
        let (m, ex) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        (format!("{m}\\times10^{{{ex}}}"), format!("{m}e{ex}"))
    }
}

/// Thin spaces between thousands in the whole part, as the engine shows them.
fn group(s: &str) -> String {
    let (sign, rest) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (whole, frac) = rest.split_once('.').map_or((rest, None), |(w, f)| (w, Some(f)));
    if whole.len() <= 3 {
        return s.to_string();
    }
    let mut out = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push_str("\\,");
        }
        out.push(ch);
    }
    match frac {
        Some(f) => format!("{sign}{out}.{f}"),
        None => format!("{sign}{out}"),
    }
}

struct Ctx<'a> {
    b: Builder<'a>,
    sig: usize,
}

impl Ctx<'_> {
    /// What was typed for a quantity, in SI (an angle in degrees), or None if blank.
    fn read(&mut self, d: &Def, givens: &BTreeMap<String, String>) -> R<Option<f64>> {
        let Some(typed) = givens.get(d.id).map(|s| s.trim()).filter(|s| !s.is_empty()) else { return Ok(None) };
        let what = d.name;
        let e = crate::parser::parse(typed).map_err(|e| format!("{what}: {}", e.message))?;
        let v = if d.angle { self.b.angle_value(&e) } else { self.b.build(&e) }.map_err(|e| format!("{what}: {}", e.message))?;
        if v.has_vars() {
            return Err(format!("{what} needs a number"));
        }
        let v = if d.angle {
            v
        } else {
            crate::units::in_si(&v, d.dims).map_err(|had| {
                if d.unit.is_empty() { format!("{what} is a plain number, not {had}") } else { format!("{what} is measured in {}, not {had}", crate::units::display_of(d.unit).1) }
            })?
        };
        let value = self.b.numeric(&v).map_err(|e| format!("{what}: {}", e.message))?;
        let f = crate::number::format_value(&value, &mut self.b.ev.prec)
            .and_then(|d| d.text.parse::<f64>().ok())
            .filter(|f| f.is_finite())
            .ok_or_else(|| format!("{what} needs a real number"))?;
        Ok(Some(f))
    }

    fn num(&self, v: f64) -> String {
        fmt_num(v, self.sig).0
    }

    /// A number to put into a formula, bracketed when negative.
    fn p(&self, v: f64) -> String {
        let l = self.num(v);
        if l.starts_with('-') { format!("\\left({l}\\right)") } else { l }
    }

    /// The value with its unit, as (LaTeX, text).
    fn with_unit(&self, v: f64, d: &Def) -> (String, String) {
        let (l, t) = fmt_num(v, self.sig);
        if d.angle {
            return (format!("{l}^{{\\circ}}"), format!("{t}°"));
        }
        if d.unit.is_empty() {
            return (l, t);
        }
        let (ul, ut) = crate::units::display_of(d.unit);
        (format!("{l}\\,{ul}"), format!("{t} {ut}"))
    }

    fn quantity(&self, d: &Def, status: &'static str, value: Option<f64>, formula: Option<String>, steps: Vec<Step>) -> PhysQuantity {
        let (unit_latex, unit_text) = if d.angle { ("^{\\circ}".into(), "°".into()) } else { crate::units::display_of(d.unit) };
        let (latex, text) = match value {
            Some(v) => {
                let (l, t) = self.with_unit(v, d);
                (Some(l), Some(t))
            }
            None => (None, None),
        };
        PhysQuantity { id: d.id, name: d.name, symbol: d.symbol, status, value, unit_latex, unit_text, latex, text, formula, steps }
    }

    /// The working for a value found by putting numbers into a formula: the formula, the
    /// numbers in it, the answer.
    fn worked(&self, d: &Def, value: f64, formula: &str, note: &str, numbers: String) -> (Option<String>, Vec<Step>) {
        let lhs = d.symbol;
        let steps = vec![
            step(formula, note),
            step(format!("{lhs}={numbers}"), "Put in the values"),
            step(format!("{lhs}={}", self.with_unit(value, d).0), ""),
        ];
        (Some(formula.to_string()), steps)
    }
}

/// Solves a physics problem. Errors in the typed values come back as an "error" result.
pub fn solve_physics(input: &PhysicsInput, settings: &Settings) -> PhysicsResult {
    let mut st = settings.clone();
    // Angles are typed in degrees, as in the geometry workspace.
    st.angle = AngleMode::Degrees;
    st.digits = settings.digits.clamp(6, 32);
    let mut ev = crate::evaluator(&st);
    let env = crate::defs::Env::default();
    let mut c = Ctx { b: Builder { ev: &mut ev, env: &env }, sig: settings.digits.clamp(3, 10) };
    let result = match input.topic.as_str() {
        "suvat" => suvat(&mut c, &input.givens),
        "projectile" => projectile(&mut c, &input.givens),
        other => Err(format!("Unknown topic: {other}")),
    };
    result.unwrap_or_else(|message| PhysicsResult { status: "error", message, quantities: Vec::new(), trajectory: None })
}

fn check_known(givens: &BTreeMap<String, String>, defs: &[&Def]) -> R<()> {
    for (id, typed) in givens {
        if !typed.trim().is_empty() && !defs.iter().any(|d| d.id == id) {
            return Err(format!("This topic has no quantity called {id}"));
        }
    }
    Ok(())
}

/// Samples f at SAMPLES evenly spaced times from 0 to end.
fn sample(end: f64, f: impl Fn(f64) -> [f64; 6]) -> Trajectory {
    let mut tr = Trajectory::default();
    for i in 0..SAMPLES {
        let t = end * i as f64 / (SAMPLES - 1) as f64;
        let [x, y, vx, vy, ax, ay] = f(t);
        tr.t.push(t);
        tr.x.push(x);
        tr.y.push(y);
        tr.vx.push(vx);
        tr.vy.push(vy);
        tr.ax.push(ax);
        tr.ay.push(ay);
    }
    tr
}

// ---------- suvat ----------

/// Two found values (index, value, formula, working) from exactly three known ones.
type Found = Vec<(usize, f64, Option<String>, Vec<Step>)>;

/// Tolerance for "the same value" when checking extra givens.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

const EPS_T: f64 = 1e-12;

fn suvat(c: &mut Ctx, givens: &BTreeMap<String, String>) -> R<PhysicsResult> {
    check_known(givens, &SUVAT.iter().collect::<Vec<_>>())?;
    let mut k: [Option<f64>; 5] = [None; 5];
    for (i, d) in SUVAT.iter().enumerate() {
        k[i] = c.read(d, givens)?;
    }
    if k[T].is_some_and(|t| t <= 0.0) {
        return Err("Time must be positive".into());
    }
    let given: Vec<usize> = (0..5).filter(|&i| k[i].is_some()).collect();
    let unknown_parts = |c: &Ctx| -> Vec<PhysQuantity> {
        SUVAT.iter().enumerate().map(|(i, d)| c.quantity(d, if k[i].is_some() { "given" } else { "unknown" }, k[i], None, Vec::new())).collect()
    };
    if given.len() < 3 {
        let more = 3 - given.len();
        let message = format!("Give {more} more of s, u, v, a and t");
        return Ok(PhysicsResult { status: "missing", message, quantities: unknown_parts(c), trajectory: None });
    }
    // With more than three, solve from three and check the rest; try each three in turn.
    let mut first_fail: Option<Fail> = None;
    let mut solved: Option<([f64; 5], Found)> = None;
    'triples: for x in 0..given.len() {
        for y in x + 1..given.len() {
            for z in y + 1..given.len() {
                let mut three = [None; 5];
                for i in [given[x], given[y], given[z]] {
                    three[i] = k[i];
                }
                match suvat3(c, three) {
                    Ok(found) => {
                        let mut all = three.map(|v| v.unwrap_or(f64::NAN));
                        for (i, v, _, _) in &found {
                            all[*i] = *v;
                        }
                        solved = Some((all, found));
                        break 'triples;
                    }
                    Err(f) => {
                        first_fail.get_or_insert(f);
                    }
                }
            }
        }
    }
    let Some((all, found)) = solved else {
        let (status, message) = match first_fail {
            Some(Fail::Missing(m)) => ("missing", m),
            Some(Fail::Conflict(m)) => ("conflict", m),
            None => ("error", "No answer".into()),
        };
        return Ok(PhysicsResult { status, message, quantities: unknown_parts(c), trajectory: None });
    };
    // Extra givens must agree with what the other three give.
    for &i in &given {
        if !same(k[i].unwrap_or(f64::NAN), all[i]) {
            let d = &SUVAT[i];
            let message = format!("{} doesn't fit: the other values give {}={}", d.name, d.symbol, c.with_unit(all[i], d).1);
            return Ok(PhysicsResult { status: "conflict", message, quantities: unknown_parts(c), trajectory: None });
        }
    }
    let mut quantities = Vec::new();
    for (i, d) in SUVAT.iter().enumerate() {
        quantities.push(match found.iter().find(|f| f.0 == i && k[i].is_none()) {
            Some((_, v, formula, steps)) => c.quantity(d, "found", Some(*v), formula.clone(), steps.clone()),
            None => c.quantity(d, "given", k[i], None, Vec::new()),
        });
    }
    let (u, a, end) = (all[U], all[A], all[T]);
    let trajectory = sample(end, |t| [u * t + 0.5 * a * t * t, 0.0, u + a * t, 0.0, a, 0.0]);
    Ok(PhysicsResult { status: "solved", message: String::new(), quantities, trajectory: Some(trajectory) })
}

/// Solves suvat from exactly three known values.
fn suvat3(c: &Ctx, k: [Option<f64>; 5]) -> Result<Found, Fail> {
    let g = |i: usize| k[i].unwrap_or(f64::NAN);
    let (s, u, v, a, t) = (g(S), g(U), g(V), g(A), g(T));
    let unknown: Vec<usize> = (0..5).filter(|&i| k[i].is_none()).collect();
    let p = |x: f64| c.p(x);
    let mut out: Found = Vec::new();
    let mut put = |i: usize, value: f64, formula: &str, note: &str, numbers: String| {
        let (f, steps) = c.worked(&SUVAT[i], value, formula, note, numbers);
        out.push((i, value, f, steps));
    };
    let negative_time = || Fail::Conflict("These values would need a negative time".into());
    match (unknown[0], unknown[1]) {
        (S, V) => {
            let v = u + a * t;
            put(V, v, "v=u+at", "The formula without s", format!("{}+{}\\cdot {}", p(u), p(a), p(t)));
            let s = u * t + 0.5 * a * t * t;
            put(S, s, "s=ut+\\tfrac{1}{2}at^2", "The formula without v", format!("{}\\cdot {}+\\tfrac{{1}}{{2}}\\cdot {}\\cdot {}^2", p(u), p(t), p(a), p(t)));
        }
        (S, U) => {
            let u = v - a * t;
            put(U, u, "u=v-at", "From v = u + at", format!("{}-{}\\cdot {}", p(v), p(a), p(t)));
            let s = v * t - 0.5 * a * t * t;
            put(S, s, "s=vt-\\tfrac{1}{2}at^2", "The formula without u", format!("{}\\cdot {}-\\tfrac{{1}}{{2}}\\cdot {}\\cdot {}^2", p(v), p(t), p(a), p(t)));
        }
        (S, A) => {
            let a = (v - u) / t;
            put(A, a, "a=\\frac{v-u}{t}", "From v = u + at", format!("\\frac{{{}-{}}}{{{}}}", p(v), p(u), p(t)));
            let s = 0.5 * (u + v) * t;
            put(S, s, "s=\\tfrac{1}{2}(u+v)t", "The formula without a", format!("\\tfrac{{1}}{{2}}\\left({}+{}\\right)\\cdot {}", p(u), p(v), p(t)));
        }
        (S, T) => {
            if a == 0.0 {
                return Err(if u == v {
                    Fail::Missing("With a = 0 and u = v, any time fits: give s or t".into())
                } else {
                    Fail::Conflict("With no acceleration the velocity can't change from u to v".into())
                });
            }
            let t = (v - u) / a;
            if t <= EPS_T {
                return Err(negative_time());
            }
            put(T, t, "t=\\frac{v-u}{a}", "From v = u + at", format!("\\frac{{{}-{}}}{{{}}}", p(v), p(u), p(a)));
            let s = 0.5 * (u + v) * t;
            put(S, s, "s=\\tfrac{1}{2}(u+v)t", "With the time just found", format!("\\tfrac{{1}}{{2}}\\left({}+{}\\right)\\cdot {}", p(u), p(v), p(t)));
        }
        (U, V) => {
            let u = s / t - 0.5 * a * t;
            put(U, u, "u=\\frac{s}{t}-\\tfrac{1}{2}at", "From s = ut + ½at²", format!("\\frac{{{}}}{{{}}}-\\tfrac{{1}}{{2}}\\cdot {}\\cdot {}", p(s), p(t), p(a), p(t)));
            let v = s / t + 0.5 * a * t;
            put(V, v, "v=\\frac{s}{t}+\\tfrac{1}{2}at", "From s = vt − ½at²", format!("\\frac{{{}}}{{{}}}+\\tfrac{{1}}{{2}}\\cdot {}\\cdot {}", p(s), p(t), p(a), p(t)));
        }
        (U, A) => {
            let u = 2.0 * s / t - v;
            put(U, u, "u=\\frac{2s}{t}-v", "From s = ½(u + v)t", format!("\\frac{{2\\cdot {}}}{{{}}}-{}", p(s), p(t), p(v)));
            let a = 2.0 * (v * t - s) / (t * t);
            put(A, a, "a=\\frac{2(vt-s)}{t^2}", "From s = vt − ½at²", format!("\\frac{{2\\left({}\\cdot {}-{}\\right)}}{{{}^2}}", p(v), p(t), p(s), p(t)));
        }
        (U, T) => {
            if a == 0.0 {
                if v == 0.0 {
                    return Err(if s == 0.0 { Fail::Missing("Standing still, any time fits: give t".into()) } else { Fail::Conflict("Standing still, it can't cover any distance".into()) });
                }
                let t = s / v;
                if t <= EPS_T {
                    return Err(negative_time());
                }
                put(U, v, "u=v", "No acceleration, so the velocity doesn't change", p(v));
                put(T, t, "t=\\frac{s}{v}", "Distance over speed", format!("\\frac{{{}}}{{{}}}", p(s), p(v)));
                return Ok(out);
            }
            let d = v * v - 2.0 * a * s;
            if d < 0.0 {
                return Err(Fail::Conflict("No starting velocity reaches v over s with this acceleration (v² − 2as < 0)".into()));
            }
            // u = ±√d; keep the one reached soonest.
            let mut best: Option<(f64, f64)> = None;
            let mut other: Option<(f64, f64)> = None;
            for u in [d.sqrt(), -d.sqrt()] {
                let t = (v - u) / a;
                if t > EPS_T {
                    match best {
                        Some((_, bt)) if bt <= t => other = other.or(Some((u, t))),
                        Some(b) => {
                            other = Some(b);
                            best = Some((u, t));
                        }
                        None => best = Some((u, t)),
                    }
                }
            }
            let Some((u, t)) = best else { return Err(negative_time()) };
            let note = match other.filter(|(ou, _)| !same(*ou, u)) {
                Some((ou, ot)) => format!("u = ±√(v² − 2as); u = {} also fits, taking t = {} s", fmt_num(ou, c.sig).1, fmt_num(ot, c.sig).1),
                None => "u = ±√(v² − 2as): the sign that gives a positive time".into(),
            };
            let sign = if u < 0.0 { "-" } else { "" };
            put(U, u, "u^2=v^2-2as", &note, format!("{sign}\\sqrt{{{}^2-2\\cdot {}\\cdot {}}}", p(v), p(a), p(s)));
            put(T, t, "t=\\frac{v-u}{a}", "From v = u + at", format!("\\frac{{{}-{}}}{{{}}}", p(v), p(u), p(a)));
        }
        (V, A) => {
            let a = 2.0 * (s - u * t) / (t * t);
            put(A, a, "a=\\frac{2(s-ut)}{t^2}", "From s = ut + ½at²", format!("\\frac{{2\\left({}-{}\\cdot {}\\right)}}{{{}^2}}", p(s), p(u), p(t), p(t)));
            let v = 2.0 * s / t - u;
            put(V, v, "v=\\frac{2s}{t}-u", "From s = ½(u + v)t", format!("\\frac{{2\\cdot {}}}{{{}}}-{}", p(s), p(t), p(u)));
        }
        (V, T) => {
            if a == 0.0 {
                if u == 0.0 {
                    return Err(if s == 0.0 { Fail::Missing("Standing still, any time fits: give t".into()) } else { Fail::Conflict("Standing still, it can't cover any distance".into()) });
                }
                let t = s / u;
                if t <= EPS_T {
                    return Err(negative_time());
                }
                put(T, t, "t=\\frac{s}{u}", "No acceleration: distance over speed", format!("\\frac{{{}}}{{{}}}", p(s), p(u)));
                put(V, u, "v=u", "No acceleration, so the velocity doesn't change", p(u));
                return Ok(out);
            }
            let d = u * u + 2.0 * a * s;
            if d < 0.0 {
                return Err(Fail::Conflict("It turns back before covering s (u² + 2as < 0)".into()));
            }
            let mut roots: Vec<f64> = [(-u + d.sqrt()) / a, (-u - d.sqrt()) / a].into_iter().filter(|t| *t > EPS_T).collect();
            roots.sort_by(f64::total_cmp);
            let Some(&t) = roots.first() else { return Err(negative_time()) };
            let note = match roots.get(1).filter(|t2| !same(**t2, t)) {
                Some(t2) => format!("Solving ½at² + ut − s = 0: the first time it gets there (it's back at s at t = {} s)", fmt_num(*t2, c.sig).1),
                None => "Solving ½at² + ut − s = 0 for the positive time".into(),
            };
            let pm = if (-u + d.sqrt()) / a == t { "+" } else { "-" };
            put(T, t, "t=\\frac{-u\\pm\\sqrt{u^2+2as}}{a}", &note, format!("\\frac{{-{}{pm}\\sqrt{{{}^2+2\\cdot {}\\cdot {}}}}}{{{}}}", p(u), p(u), p(a), p(s), p(a)));
            let v = u + a * t;
            put(V, v, "v=u+at", "With the time just found", format!("{}+{}\\cdot {}", p(u), p(a), p(t)));
        }
        (A, T) => {
            if u + v == 0.0 {
                return Err(if s == 0.0 {
                    Fail::Missing("With v = −u it ends where it started at any time: give a or t".into())
                } else {
                    Fail::Conflict("With v = −u it ends where it started, so s must be 0".into())
                });
            }
            let t = 2.0 * s / (u + v);
            if t <= EPS_T {
                return Err(negative_time());
            }
            put(T, t, "t=\\frac{2s}{u+v}", "From s = ½(u + v)t", format!("\\frac{{2\\cdot {}}}{{{}+{}}}", p(s), p(u), p(v)));
            let a = (v * v - u * u) / (2.0 * s);
            put(A, a, "a=\\frac{v^2-u^2}{2s}", "From v² = u² + 2as", format!("\\frac{{{}^2-{}^2}}{{2\\cdot {}}}", p(v), p(u), p(s)));
        }
        _ => unreachable!("two distinct unknowns in order"),
    }
    Ok(out)
}

// ---------- Projectiles ----------

/// Position and velocity: x, y, vx, vy.
type State = [f64; 4];

fn rk4_step(s: &State, dt: f64, f: &impl Fn(&State) -> State) -> State {
    let add = |a: &State, b: &State, h: f64| -> State { std::array::from_fn(|i| a[i] + h * b[i]) };
    let k1 = f(s);
    let k2 = f(&add(s, &k1, dt / 2.0));
    let k3 = f(&add(s, &k2, dt / 2.0));
    let k4 = f(&add(s, &k3, dt));
    std::array::from_fn(|i| s[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
}

/// The time τ in [0, dt] after `from` where `which` (a function of the state) crosses zero,
/// found by bisection with one RK4 step from `from` each time.
fn crossing(from: &State, dt: f64, f: &impl Fn(&State) -> State, which: impl Fn(&State) -> f64) -> (f64, State) {
    let (mut lo, mut hi) = (0.0, dt);
    let start = which(from);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if which(&rk4_step(from, mid, f)).signum() == start.signum() { lo = mid } else { hi = mid }
    }
    let tau = 0.5 * (lo + hi);
    (tau, rk4_step(from, tau, f))
}

/// Steps per (drag-free) flight time; RK4's error falls as the fourth power of the step.
const RK4_STEPS: f64 = 20_000.0;

fn projectile(c: &mut Ctx, givens: &BTreeMap<String, String>) -> R<PhysicsResult> {
    check_known(givens, &PROJ_IN.iter().chain(PROJ_OUT.iter()).collect::<Vec<_>>())?;
    for d in &PROJ_OUT {
        if givens.get(d.id).is_some_and(|s| !s.trim().is_empty()) {
            return Err(format!("{} is worked out from the launch: give the launch speed and angle instead", d.name));
        }
    }
    let mut k: [Option<f64>; 9] = [None; 9];
    for (i, d) in PROJ_IN.iter().enumerate() {
        k[i] = c.read(d, givens)?;
    }
    let positive = |i: usize| -> R<()> {
        match k[i] {
            Some(v) if v <= 0.0 => Err(format!("{} must be positive", PROJ_IN[i].name)),
            _ => Ok(()),
        }
    };
    if k[P_U].is_some_and(|u| u < 0.0) {
        return Err("Launch speed can't be negative: give a negative angle to launch downward".into());
    }
    if k[P_THETA].is_some_and(|th| !(-90.0..=90.0).contains(&th)) {
        return Err("Launch angle is from −90° (straight down) to 90° (straight up)".into());
    }
    if k[P_H].is_some_and(|h| h < 0.0) {
        return Err("Launch height is above the ground, so it can't be negative".into());
    }
    for i in [P_G, P_M, P_CD, P_A, P_RHO] {
        positive(i)?;
    }
    if k[P_K].is_some_and(|v| v < 0.0) {
        return Err("Drag constant can't be negative".into());
    }
    // Defaults are shown as assumed.
    let mut status: [&'static str; 9] = std::array::from_fn(|i| if k[i].is_some() { "given" } else { "unknown" });
    for i in [P_M, P_K, P_CD, P_A, P_RHO] {
        if k[i].is_none() {
            status[i] = "optional";
        }
    }
    let mut values = k;
    if values[P_H].is_none() {
        values[P_H] = Some(0.0);
        status[P_H] = "assumed";
    }
    if values[P_G].is_none() {
        values[P_G] = Some(G_N);
        status[P_G] = "assumed";
    }
    let drag_by_shape = k[P_CD].is_some() || k[P_A].is_some();
    let mut k_found: Option<(f64, Option<String>, Vec<Step>)> = None;
    let mut missing: Option<String> = None;
    if k[P_U].is_none() || k[P_THETA].is_none() {
        missing = Some("Give the launch speed u and the angle θ".into());
    } else if k[P_K].is_some() && drag_by_shape {
        return Err("Give the drag constant k, or the drag coefficient and frontal area, not both".into());
    } else if drag_by_shape && (k[P_CD].is_none() || k[P_A].is_none()) {
        missing = Some(if k[P_CD].is_none() { "Give the drag coefficient C_d with the frontal area".into() } else { "Give the frontal area A with the drag coefficient".into() });
    } else if (k[P_K].is_some() || drag_by_shape) && k[P_M].is_none() {
        missing = Some("Give the mass m: air drag slows a light object more".into());
    }
    if drag_by_shape && missing.is_none() {
        if values[P_RHO].is_none() {
            values[P_RHO] = Some(RHO_AIR);
            status[P_RHO] = "assumed";
        }
        let (rho, cd, area) = (values[P_RHO].unwrap_or(RHO_AIR), values[P_CD].unwrap_or(0.0), values[P_A].unwrap_or(0.0));
        let kv = 0.5 * rho * cd * area;
        let (f, steps) = c.worked(&PROJ_IN[P_K], kv, "k=\\tfrac{1}{2}\\rho C_dA", "Drag force kv², with k from the shape", format!("\\tfrac{{1}}{{2}}\\cdot {}\\cdot {}\\cdot {}", c.p(rho), c.p(cd), c.p(area)));
        k_found = Some((kv, f, steps));
        values[P_K] = Some(kv);
    }
    let inputs = |c: &Ctx, values: &[Option<f64>; 9], status: &[&'static str; 9], k_found: &Option<(f64, Option<String>, Vec<Step>)>| -> Vec<PhysQuantity> {
        PROJ_IN
            .iter()
            .enumerate()
            .map(|(i, d)| match (i, k_found) {
                (P_K, Some((v, f, steps))) => c.quantity(d, "found", Some(*v), f.clone(), steps.clone()),
                _ => c.quantity(d, status[i], values[i], None, Vec::new()),
            })
            .collect()
    };
    if let Some(message) = missing {
        let mut quantities = inputs(c, &values, &status, &k_found);
        quantities.extend(PROJ_OUT.iter().map(|d| c.quantity(d, "unknown", None, None, Vec::new())));
        return Ok(PhysicsResult { status: "missing", message, quantities, trajectory: None });
    }
    let v = |i: usize| values[i].unwrap_or(0.0);
    let (u, theta, h, g) = (v(P_U), v(P_THETA), v(P_H), v(P_G));
    let th = theta.to_radians();
    // cos 90° is not quite 0 in floating point.
    let (ux, uy) = if theta.abs() == 90.0 { (0.0, u * theta.signum()) } else { (u * th.cos(), u * th.sin()) };
    let vacuum_t = (uy + (uy * uy + 2.0 * g * h).sqrt()) / g;
    if vacuum_t <= EPS_T {
        return Ok(PhysicsResult {
            status: "conflict",
            message: "It lands at once: launch upward, or from above the ground".into(),
            quantities: inputs(c, &values, &status, &k_found),
            trajectory: None,
        });
    }
    let mut out: Vec<PhysQuantity> = Vec::new();
    let pth = c.p(theta);
    let (f, s) = c.worked(&PROJ_OUT[O_UX], ux, "u_x=u\\cos\\theta", "The horizontal part of the launch velocity", format!("{}\\cos {pth}^{{\\circ}}", c.p(u)));
    out.push(c.quantity(&PROJ_OUT[O_UX], "found", Some(ux), f, s));
    let (f, s) = c.worked(&PROJ_OUT[O_UY], uy, "u_y=u\\sin\\theta", "The vertical part", format!("{}\\sin {pth}^{{\\circ}}", c.p(u)));
    out.push(c.quantity(&PROJ_OUT[O_UY], "found", Some(uy), f, s));

    let drag = values[P_K].filter(|kk| *kk > 0.0).map(|kk| kk / v(P_M));
    let trajectory = match drag {
        None => {
            let (t_top, top_steps) = if uy > 0.0 {
                c.worked(&PROJ_OUT[O_TTOP], uy / g, "t_{\\text{top}}=\\frac{u_y}{g}", "At the top the vertical velocity is 0", format!("\\frac{{{}}}{{{}}}", c.p(uy), c.p(g)))
            } else {
                (Some("t_{\\text{top}}=0".into()), vec![step("t_{\\text{top}}=0", "Launched level or downward, so the start is the highest point")])
            };
            let tt = if uy > 0.0 { uy / g } else { 0.0 };
            out.push(c.quantity(&PROJ_OUT[O_TTOP], "found", Some(tt), t_top, top_steps));
            let hmax = if uy > 0.0 { h + uy * uy / (2.0 * g) } else { h };
            let (f, s) = c.worked(&PROJ_OUT[O_H], hmax, "H=h+\\frac{u_y^2}{2g}", if uy > 0.0 { "The launch height plus the rise" } else { "Launched level or downward: no rise" }, if uy > 0.0 { format!("{}+\\frac{{{}^2}}{{2\\cdot {}}}", c.p(h), c.p(uy), c.p(g)) } else { c.p(h) });
            out.push(c.quantity(&PROJ_OUT[O_H], "found", Some(hmax), f, s));
            let tf = vacuum_t;
            let (f, s) = c.worked(&PROJ_OUT[O_T], tf, "T=\\frac{u_y+\\sqrt{u_y^2+2gh}}{g}", "When the height h + u_y t − ½gt² comes down to 0", format!("\\frac{{{}+\\sqrt{{{}^2+2\\cdot {}\\cdot {}}}}}{{{}}}", c.p(uy), c.p(uy), c.p(g), c.p(h), c.p(g)));
            out.push(c.quantity(&PROJ_OUT[O_T], "found", Some(tf), f, s));
            let range = ux * tf;
            let (f, s) = c.worked(&PROJ_OUT[O_R], range, "R=u_xT", "No horizontal force, so u_x stays the same", format!("{}\\cdot {}", c.p(ux), c.p(tf)));
            out.push(c.quantity(&PROJ_OUT[O_R], "found", Some(range), f, s));
            let vy = uy - g * tf;
            landing(c, &mut out, ux, vy, &format!("\\sqrt{{{}^2+\\left({}-{}\\cdot {}\\right)^2}}", c.p(ux), c.p(uy), c.p(g), c.p(tf)), "v=\\sqrt{u_x^2+(u_y-gT)^2}");
            sample(tf, |t| [ux * t, h + uy * t - 0.5 * g * t * t, ux, uy - g * t, 0.0, -g])
        }
        Some(b) => {
            let f = move |s: &State| -> State {
                let speed = (s[2] * s[2] + s[3] * s[3]).sqrt();
                [s[2], s[3], -b * speed * s[2], -g - b * speed * s[3]]
            };
            let dt = vacuum_t / RK4_STEPS;
            let mut path: Vec<(f64, State)> = vec![(0.0, [0.0, h, ux, uy])];
            let mut top: Option<(f64, State)> = if uy <= 0.0 { Some((0.0, [0.0, h, ux, uy])) } else { None };
            let land: (f64, State);
            loop {
                let (t, s) = *path.last().expect("the path starts with the launch");
                let next = rk4_step(&s, dt, &f);
                if top.is_none() && next[3] <= 0.0 {
                    let (tau, at) = crossing(&s, dt, &f, |s| s[3]);
                    top = Some((t + tau, at));
                }
                if next[1] < 0.0 {
                    let (tau, at) = crossing(&s, dt, &f, |s| s[1]);
                    land = (t + tau, at);
                    path.push(land);
                    break;
                }
                path.push((t + dt, next));
                if path.len() > 4_000_000 {
                    return Err("The flight takes too long to work out".into());
                }
            }
            let (tt, top_s) = top.unwrap_or(land);
            let (tf, land_s) = land;
            let dts = fmt_num(dt, 3).0;
            let eq = "\\ddot{\\vec r}=\\vec g-\\frac{k}{m}\\lvert\\dot{\\vec r}\\rvert\\,\\dot{\\vec r}";
            let numeric = |c: &Ctx, d: &Def, value: f64, when: &str| -> PhysQuantity {
                let steps = vec![
                    step(eq, "Gravity, and air drag kv² against the motion"),
                    step(format!("\\frac{{k}}{{m}}={}\\,\\mathrm{{m}}^{{-1}}", c.num(b)), "Drag per kilogram"),
                    step(format!("\\Delta t={dts}\\,\\mathrm{{s}}"), format!("No formula with drag: stepped forward with RK4 {when}")),
                    step(format!("{}={}", d.symbol, c.with_unit(value, d).0), ""),
                ];
                c.quantity(d, "found", Some(value), Some(eq.into()), steps)
            };
            out.push(numeric(c, &PROJ_OUT[O_TTOP], tt, "until the vertical velocity is 0"));
            out.push(numeric(c, &PROJ_OUT[O_H], top_s[1].max(h), "until the vertical velocity is 0"));
            out.push(numeric(c, &PROJ_OUT[O_T], tf, "until the height is 0"));
            out.push(numeric(c, &PROJ_OUT[O_R], land_s[0], "until the height is 0"));
            let speed = (land_s[2] * land_s[2] + land_s[3] * land_s[3]).sqrt();
            out.push(numeric(c, &PROJ_OUT[O_V], speed, "until the height is 0"));
            let angle = landing_angle(land_s[2], land_s[3]);
            out.push(numeric(c, &PROJ_OUT[O_ANGLE], angle, "until the height is 0"));
            sample(tf, |t| {
                // Linear between the stored steps, which are far closer than the samples.
                let i = path.partition_point(|(pt, _)| *pt <= t).clamp(1, path.len() - 1);
                let ((t0, s0), (t1, s1)) = (path[i - 1], path[i]);
                let w = if t1 > t0 { ((t - t0) / (t1 - t0)).clamp(0.0, 1.0) } else { 0.0 };
                let s: State = std::array::from_fn(|j| s0[j] + w * (s1[j] - s0[j]));
                let d = f(&s);
                [s[0], s[1], s[2], s[3], d[2], d[3]]
            })
        }
    };
    let mut quantities = inputs(c, &values, &status, &k_found);
    quantities.extend(out);
    Ok(PhysicsResult { status: "solved", message: String::new(), quantities, trajectory: Some(trajectory) })
}

/// Degrees below the horizontal it comes in at.
fn landing_angle(vx: f64, vy: f64) -> f64 {
    if vx == 0.0 { 90.0 } else { (-vy).atan2(vx).to_degrees() }
}

fn landing(c: &Ctx, out: &mut Vec<PhysQuantity>, ux: f64, vy: f64, numbers: &str, formula: &str) {
    let speed = (ux * ux + vy * vy).sqrt();
    let (f, s) = c.worked(&PROJ_OUT[O_V], speed, formula, "Both parts of the velocity when it lands", numbers.to_string());
    out.push(c.quantity(&PROJ_OUT[O_V], "found", Some(speed), f, s));
    let angle = landing_angle(ux, vy);
    let d = &PROJ_OUT[O_ANGLE];
    let formula = "\\varphi=\\arctan\\frac{-v_y}{u_x}";
    let steps = if ux == 0.0 {
        vec![step("\\varphi=90^{\\circ}", "Straight up and down: it comes straight down")]
    } else {
        vec![
            step(formula, "Below the horizontal, from the velocity it lands with"),
            step(format!("\\varphi=\\arctan\\frac{{{}}}{{{}}}", c.p(-vy), c.p(ux)), "Put in the values"),
            step(format!("\\varphi={}", c.with_unit(angle, d).0), ""),
        ]
    };
    out.push(c.quantity(d, "found", Some(angle), Some(formula.into()), steps));
}
