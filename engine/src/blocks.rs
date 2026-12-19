//! Paper blocks: runs of lines solved together.
//!
//! The Paper is split into blocks (double Enter starts one). Inside a block, equation lines
//! that share an unknown are solved as one system (x = 1 + y and y = 5 give x = 6, y = 5),
//! and the block's other lines use the values found. Those values stay in their block;
//! `:=` definitions carry down the whole sheet, as they do without blocks.

use std::collections::{BTreeMap, BTreeSet};

use crate::calculus::free_vars;
use crate::defs::Env;
use crate::eval::Evaluator;
use crate::solve::{Outcome, Root, Solution, SymChain};
use crate::sym::{self, Builder, Sym};
use crate::{Answer, EngineError, Settings, ast, latex, ode, parser, solve};

type Res = Result<Answer, EngineError>;

/// Evaluates a sheet split into blocks: `starts[i]` is true when line `i` begins a new block
/// (line 0 always does; missing entries mean "same block").
pub fn evaluate_blocks(lines: &[String], starts: &[bool], settings: &Settings) -> Vec<Res> {
    let mut ev = crate::evaluator(settings);
    let mut env = Env::default();
    let mut out: Vec<Option<Res>> = (0..lines.len()).map(|_| None).collect();
    let mut k = 0;
    while k < lines.len() {
        let mut end = k + 1;
        while end < lines.len() && !starts.get(end).copied().unwrap_or(false) {
            end += 1;
        }
        block(&lines[k..end], &mut env, &mut ev, settings, &mut out[k..end]);
        k = end;
    }
    out.into_iter().map(|r| r.expect("every line gets an answer")).collect()
}

/// An equation line with at least one unknown, built at its place in the block.
struct EqLine {
    idx: usize,
    sides: Vec<(Sym, Sym)>,
    conds: Vec<SymChain>,
    vars: BTreeSet<String>,
    /// Working gathered while building its sides (substitutions into definitions).
    work: Vec<crate::Method>,
    env: Env,
}

fn block(lines: &[String], env: &mut Env, ev: &mut Evaluator, settings: &Settings, out: &mut [Option<Res>]) {
    let mut eqs: Vec<EqLine> = Vec::new();
    // Lines answered after the equations are solved, with the definitions in force there.
    let mut deferred: Vec<(usize, Env)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        match parser::parse_statement(line, &env.func_names()) {
            // Definitions go straight into the sheet's definitions, in order.
            Ok(ast::Stmt::Define { .. }) => out[i] = Some(crate::evaluate_in(env, line, ev, settings)),
            Ok(ast::Stmt::Equations(sides, conds))
                if !sides.iter().any(|(l, r)| ode::mentions_ode(l) || ode::mentions_ode(r)) =>
            {
                match build_equation(env, &sides, &conds, ev) {
                    Ok((sides, conds, vars)) if !vars.is_empty() => {
                        let work = std::mem::take(&mut ev.work);
                        eqs.push(EqLine { idx: i, sides, conds, vars, work, env: env.clone() });
                    }
                    // No unknowns (2 + 2 = 4): an ordinary line.
                    Ok(_) => deferred.push((i, env.clone())),
                    Err(e) => out[i] = Some(Err(e)),
                }
            }
            // Expressions, ODEs, inequalities and lines that don't parse (the error shows).
            _ => deferred.push((i, env.clone())),
        }
    }

    // The values found, for the block's other lines.
    let mut found: BTreeMap<String, Sym> = BTreeMap::new();
    for group in components(&eqs) {
        if let [one] = group.as_slice() {
            let e = &eqs[*one];
            let mut b = Builder { ev: &mut *ev, env: &e.env };
            b.ev.calls = 0;
            out[e.idx] = Some(solve::solve(&mut b, e.sides.clone(), clone_chains(&e.conds)).and_then(|sol| {
                collect_values(&sol, &mut found);
                let mut answer = crate::solution_answer(sol, settings, ev)?;
                if answer.methods.is_empty() {
                    answer.methods = e.work.clone();
                }
                Ok(answer)
            }));
            continue;
        }
        let mut sides = Vec::new();
        let mut conds = Vec::new();
        for &g in &group {
            sides.extend(eqs[g].sides.iter().cloned());
            conds.extend(clone_chains(&eqs[g].conds));
        }
        let last = &eqs[*group.last().expect("groups aren't empty")];
        let mut b = Builder { ev: &mut *ev, env: &last.env };
        b.ev.calls = 0;
        match solve::solve(&mut b, sides, conds) {
            Ok(sol) => {
                collect_values(&sol, &mut found);
                for &g in &group {
                    let shown = project(&sol, &eqs[g].vars);
                    out[eqs[g].idx] = Some(crate::solution_answer(shown, settings, ev));
                }
            }
            // The system is beyond the solver: each line on its own, as without blocks.
            Err(_) => {
                for &g in &group {
                    let e = &eqs[g];
                    let mut b = Builder { ev: &mut *ev, env: &e.env };
                    b.ev.calls = 0;
                    out[e.idx] = Some(
                        solve::solve(&mut b, e.sides.clone(), clone_chains(&e.conds))
                            .and_then(|sol| crate::solution_answer(sol, settings, ev)),
                    );
                }
            }
        }
    }

    for (i, mut scope) in deferred {
        with_values(&mut scope, &found, ev);
        out[i] = Some(crate::evaluate_in(&mut scope, &lines[i], ev, settings));
    }
}

type Built = (Vec<(Sym, Sym)>, Vec<SymChain>, BTreeSet<String>);

fn build_equation(env: &Env, sides: &[(ast::Expr, ast::Expr)], conds: &[ast::Chain], ev: &mut Evaluator) -> Result<Built, EngineError> {
    ev.calls = 0;
    ev.work.clear();
    let mut b = Builder { ev, env };
    let mut built = Vec::new();
    let mut vars = BTreeSet::new();
    for (l, r) in sides {
        let l = sym::normalize_complex(b.build(l)?);
        let r = sym::normalize_complex(b.build(r)?);
        free_vars(&l, &mut vars);
        free_vars(&r, &mut vars);
        built.push((l, r));
    }
    let conds = crate::build_chains(&mut b, conds)?;
    Ok((built, conds, vars))
}

fn clone_chains(c: &[SymChain]) -> Vec<SymChain> {
    c.iter().map(|c| SymChain { parts: c.parts.clone(), rels: c.rels.clone() }).collect()
}

/// Equation lines grouped by shared unknowns, each group in sheet order.
fn components(eqs: &[EqLine]) -> Vec<Vec<usize>> {
    let mut group: Vec<usize> = (0..eqs.len()).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    for a in 0..eqs.len() {
        for b in a + 1..eqs.len() {
            if !eqs[a].vars.is_disjoint(&eqs[b].vars) {
                let (ra, rb) = (root(&mut group, a), root(&mut group, b));
                group[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..eqs.len() {
        let r = root(&mut group, i);
        out.entry(r).or_default().push(i);
    }
    out.into_values().collect()
}

/// A single solution with exact, fully numeric values: those values, by name.
/// Several solutions (x² = 4) or numeric roots leave the other lines symbolic.
fn collect_values(sol: &Solution, found: &mut BTreeMap<String, Sym>) {
    let Outcome::Sets(sets) = &sol.outcome else { return };
    let [set] = sets.as_slice() else { return };
    for (v, root) in sol.vars.iter().zip(set) {
        if let Root::Exact(s) = root {
            if !s.has_vars() {
                found.entry(v.clone()).or_insert_with(|| s.clone());
            }
        }
    }
}

/// The system's solution cut down to the letters one line mentions, without repeats.
fn project(sol: &Solution, vars: &BTreeSet<String>) -> Solution {
    let keep: Vec<usize> = (0..sol.vars.len()).filter(|&k| vars.contains(&sol.vars[k])).collect();
    let Outcome::Sets(sets) = &sol.outcome else { return sol.clone() };
    if keep.is_empty() || keep.len() == sol.vars.len() {
        return sol.clone();
    }
    let key = |r: &Root| match r {
        Root::Exact(s) => latex::latex(s),
        Root::Approx(v) => format!("{v:?}"),
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for set in sets {
        let part: Vec<Root> = keep.iter().map(|&k| set[k].clone()).collect();
        if seen.insert(part.iter().map(key).collect::<Vec<_>>()) {
            out.push(part);
        }
    }
    Solution {
        vars: keep.iter().map(|&k| sol.vars[k].clone()).collect(),
        outcome: Outcome::Sets(out),
        note: sol.note.clone(),
        methods: sol.methods.clone(),
    }
}

/// Adds the block's values to a line's definitions. A definition made in the block
/// (`x := 9`) wins; definitions written in terms of a found letter get its value.
fn with_values(scope: &mut Env, found: &BTreeMap<String, Sym>, ev: &mut Evaluator) {
    if found.is_empty() {
        return;
    }
    let names: Vec<String> = scope.vars.keys().cloned().collect();
    for name in names {
        let mut value = scope.vars[&name].clone();
        for (v, x) in found {
            if !scope.vars.contains_key(v) && value.has_vars() {
                let snapshot = scope.clone();
                if let Ok(s) = (Builder { ev: &mut *ev, env: &snapshot }).subst(&value, v, x) {
                    value = s;
                }
            }
        }
        scope.vars.insert(name, value);
    }
    for (v, x) in found {
        scope.vars.entry(v.clone()).or_insert_with(|| x.clone());
    }
}
