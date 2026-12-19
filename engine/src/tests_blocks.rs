//! Tests for Paper blocks: a block's equations solved as one system, its other lines using
//! the values found. Test names are referenced from FEATURES.md.

use crate::{Settings, evaluate_blocks, evaluate_sheet};

/// Lines with "" marking a block break (the empty string itself isn't a line).
fn run(spec: &[&str]) -> Vec<Result<String, String>> {
    let mut lines = Vec::new();
    let mut starts = Vec::new();
    let mut new_block = true;
    for s in spec {
        if s.is_empty() {
            new_block = true;
            continue;
        }
        lines.push(s.to_string());
        starts.push(new_block);
        new_block = false;
    }
    evaluate_blocks(&lines, &starts, &Settings::default())
        .into_iter()
        .map(|r| r.map(|a| a.exact_latex.unwrap_or_default()).map_err(|e| e.message))
        .collect()
}

fn ok(spec: &[&str]) -> Vec<String> {
    run(spec).into_iter().enumerate().map(|(k, r)| r.unwrap_or_else(|e| panic!("{spec:?} line {k}: {e}"))).collect()
}

#[test]
fn block_equations_solve_as_one_system() {
    let out = ok(&["x=1+y", "y=5", "x+y"]);
    assert_eq!(out, ["x=6,\\quad y=5", "y=5", "11"]);
}

#[test]
fn block_values_reach_lines_above_the_equations() {
    assert_eq!(ok(&["2x", "x=1+y", "y=5"])[0], "12");
}

#[test]
fn block_values_stay_in_their_block() {
    let out = ok(&["y=5", "y+1", "", "y+1"]);
    assert_eq!(out[1], "6");
    assert_eq!(out[2], "y+1");
}

#[test]
fn definitions_carry_across_blocks() {
    let out = ok(&["a:=3", "f(t):=t^{2}", "", "a+f(2)", "x=a+1", "x"]);
    assert_eq!(out[2], "7");
    assert_eq!(out[3], "x=4");
    assert_eq!(out[4], "4");
}

#[test]
fn block_definition_beats_a_found_value() {
    // x := 9 is defined before x + 1, so it wins over x = 2 found by the equation.
    assert_eq!(ok(&["x=2", "x:=9", "x+1"])[2], "10");
}

#[test]
fn block_definitions_use_found_values_when_read() {
    // a is stored as x + 1 (x unknown when defined); lines in the block read it as 3.
    let out = ok(&["a:=x+1", "x=2", "a"]);
    assert_eq!(out[2], "3");
}

#[test]
fn contradictory_block_has_no_solution() {
    let out = ok(&["x=2", "x=3"]);
    assert_eq!(out, ["\\text{no solution}", "\\text{no solution}"]);
}

#[test]
fn block_lines_show_only_their_letters() {
    let out = ok(&["x^{2}=4", "y=x+1"]);
    // Just x = ±2, without y's values.
    assert_eq!(out[0], "x=-2\\quad\\text{or}\\quad x=2");
    assert!(out[1].contains('x') && out[1].contains('y'), "{}", out[1]);
}

#[test]
fn unrelated_equations_in_a_block_stay_separate() {
    // No shared letter: each line answers exactly as it would alone.
    let out = ok(&["2x+3=7", "t^{2}=9"]);
    assert_eq!(out[0], "x=2");
    let alone = evaluate_sheet(&["t^{2}=9".to_string()], &Settings::default());
    assert_eq!(out[1], alone[0].as_ref().unwrap().exact_latex.clone().unwrap());
}

#[test]
fn one_line_blocks_match_the_old_sheet() {
    // Old sheets open with every line its own block: answers, decimals and working must not change.
    let lines = [
        "x^{2}-5x+6=0",
        "2x+3=7",
        "\\sin x=\\frac{1}{2}",
        "x+y=3",
        "x^{2}=4,x>0",
        "x+y=1,x>0",
        "a:=2",
        "ax=6",
        "f(t):=t^{2}",
        "f(x)=9",
        "\\frac{d}{dx}x^{3}=12",
        "2+2=4",
        "x:=4",
        "x^{2}",
    ];
    let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    let starts = vec![true; lines.len()];
    let a = evaluate_blocks(&lines, &starts, &Settings::default());
    let b = evaluate_sheet(&lines, &Settings::default());
    let shape = |r: &Result<crate::Answer, crate::EngineError>| {
        r.as_ref()
            .map(|x| {
                let methods: Vec<(String, usize)> = x.methods.iter().map(|m| (m.name.clone(), m.steps.len())).collect();
                (x.exact_latex.clone(), x.decimal.as_ref().map(|d| d.text.clone()), x.symbolic, methods)
            })
            .map_err(|e| e.message.clone())
    };
    for (k, (a, b)) in a.iter().zip(&b).enumerate() {
        assert_eq!(shape(a), shape(b), "line {k}: {}", lines[k]);
    }
}

#[test]
fn odes_and_errors_inside_a_block() {
    let out = run(&["y'=2y", "x=1+", "x=3", "x"]);
    assert!(out[0].is_ok(), "{:?}", out[0]);
    assert!(out[1].is_err());
    assert_eq!(out[2].as_deref(), Ok("x=3"));
    assert_eq!(out[3].as_deref(), Ok("3"));
}
