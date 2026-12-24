use procalc_engine::{Answer, Curve, EngineError, FigureInput, FigureResult, PhysicsInput, PhysicsResult, Settings, View};

/// Evaluates one expression (MathLive LaTeX or plain text) with the given settings,
/// after the earlier definition lines in `defs` (oldest first).
#[tauri::command]
fn evaluate(input: &str, defs: Vec<String>, settings: Settings) -> Result<Answer, EngineError> {
    procalc_engine::evaluate_with(input, &defs, &settings)
}

/// Evaluates every line of the Paper in order; definitions carry down the sheet.
#[tauri::command]
fn evaluate_sheet(lines: Vec<String>, settings: Settings) -> Vec<Result<Answer, EngineError>> {
    procalc_engine::evaluate_sheet(&lines, &settings)
}

/// Evaluates the Paper split into blocks: `starts[i]` is true when line `i` begins one.
/// A block's equations are solved together and its other lines use the values found.
#[tauri::command]
fn evaluate_blocks(lines: Vec<String>, starts: Vec<bool>, settings: Settings) -> Vec<Result<Answer, EngineError>> {
    procalc_engine::evaluate_blocks(&lines, &starts, &settings)
}

/// Samples every plottable line of the Paper over the graph's view.
#[tauri::command]
fn plot_sheet(lines: Vec<String>, settings: Settings, view: View) -> Vec<Option<Curve>> {
    procalc_engine::plot_sheet(&lines, &settings, view)
}

/// Solves the geometry workspace's figure: to scale, every part, and its quantities.
#[tauri::command]
fn solve_figure(figure: FigureInput, settings: Settings) -> FigureResult {
    procalc_engine::solve_figure(&figure, &settings)
}

/// Solves a physics topic: every quantity with its working, and the motion over time.
#[tauri::command]
fn solve_physics(problem: PhysicsInput, settings: Settings) -> PhysicsResult {
    procalc_engine::solve_physics(&problem, &settings)
}

/// Reads a project file (.pcmath, …) chosen in the Open dialog.
#[tauri::command]
fn read_project(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Couldn't open {path}: {e}"))
}

/// Writes a project file, through a temporary file so a failed save can't leave half a file.
#[tauri::command]
fn write_project(path: String, contents: String) -> Result<(), String> {
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, contents).map_err(|e| format!("Couldn't save {path}: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Couldn't save {path}: {e}"))
}

/// True for the portable zips, which ship a `portable` file next to the program. They can't
/// update themselves (an installer would put a second copy elsewhere), so the app offers a
/// download instead.
#[tauri::command]
fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("portable").exists()))
        .unwrap_or(false)
}

/// Whether this build can install its own updates: the desktop builds can; on Android and iOS
/// updates come from the store or a new download.
#[tauri::command]
fn can_self_update() -> bool {
    cfg!(desktop)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());
    // The updater exists only on desktop.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .invoke_handler(tauri::generate_handler![
            can_self_update,
            evaluate,
            evaluate_sheet,
            evaluate_blocks,
            plot_sheet,
            solve_figure,
            solve_physics,
            read_project,
            write_project,
            is_portable
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
